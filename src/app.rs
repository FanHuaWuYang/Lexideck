//! 应用状态机：控制面板（主窗口）+ 多个悬浮窗（独立 viewport）。
//! 数据来自 exe 同目录的主库 `lexideck.json`（见 library 模块）；
//! 卡片内容由「词表里勾选 → 立即展示」决定（P2 起还会由展示时间自动驱动）。

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self,
    viewport::{ViewportCommand, ViewportId},
};

use crate::anim::Anim;
use crate::autostart;
use crate::card::{self, CardPlan};
use crate::config::{self, CloseAction, Config};
use crate::control::{
    self, CardRow, ConflictChoice, ImportCtx, PanelState, PlanRow, WordFilter, WordRow,
};
use crate::deck::{self, Deck, Entry};
use crate::float;
use crate::import;
use crate::library;
use crate::menu;
use crate::schedule;
use crate::single;
use crate::theme::{self, Theme, ThemeKind};
use crate::tray;
use crate::window;

/// 一个悬浮窗的运行时状态
pub struct FloatWin {
    pub id: usize,
    /// 这个窗显示哪个词条（小写 word）
    pub word: String,
    pub anim: Anim,
    /// 拖拽的跨帧状态（触摸拖拽走手动移动窗口，起点要存着）
    drag: float::DragState,
    /// 入场动画的预定开播时刻（批量操作时错峰延时；到点后在窗口自己的帧里启动）。
    /// 窗口从创建到真正出现有几百毫秒的延迟，如果在创建那一刻就计时，
    /// 等画面出来时动画已经跑掉一大截（闪烁几乎看不到）。
    anim_at: Option<Instant>,
    /// 计划是否需要在悬浮窗自己的绘制周期里重建。
    ///
    /// ⚠️ 踩过的坑：`card::plan` 必须**在悬浮窗自己的 pass 里**调用。
    /// 在主窗口那一 pass 里预先排好的 galley 拿到悬浮窗来画，字形 UV 会取错位置：
    /// **行位置是对的，但每个字都是错的形状**。所以计划改为惰性重建。
    plan_dirty: bool,
    pos: Option<egui::Pos2>,
    /// 当前排版计划（词条 / 缩放 / 主题 / 排期内隐藏变化时置脏重建）
    plan: Option<CardPlan>,
    /// 计划对应的键：(词条, 缩放 bits, 主题, 排期内额外隐藏)
    plan_key: Option<(String, u32, ThemeKind, Vec<String>)>,
    /// 这条排期内额外隐藏的区块（来自展示时间项的 `hide`；并进卡片的隐藏判断）
    pub hide_extra: Vec<String>,
    /// 当前目标窗口尺寸
    size: Option<egui::Vec2>,
}

impl FloatWin {
    fn invalidate_plan(&mut self) {
        self.plan = None;
        self.plan_dirty = true;
    }

    pub fn replay_anim(&mut self) {
        if self.anim.is_playing() {
            return;
        }
        self.anim_at = Some(Instant::now());
    }

    pub fn replay_anim_delayed(&mut self, ms: u64) {
        if self.anim.is_playing() {
            return;
        }
        self.anim_at = Some(Instant::now() + Duration::from_millis(ms));
    }

    fn start_anim_if_due(&mut self) {
        if let Some(t) = self.anim_at {
            if Instant::now() >= t {
                self.anim_at = None;
                self.anim.play();
            }
        }
    }
}

// 一次导入的过程状态（逻辑在 import 模块里，这里只持有）

/// 屏幕上卡片内容的来源（设计 §5.5）：启动时必须是 Auto。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// 自动：今天生效的展示排期（去掉被关闭的），按主库顺序
    Auto,
    /// 手动：面板里勾选后点「立即展示」的那几个词
    Manual,
}

pub struct LexideckApp {
    cfg: Config,
    // ── 数据 ──
    lib: Deck,
    lib_path: PathBuf,
    lib_mtime: Option<SystemTime>,
    warns: Vec<String>,
    // ── 词表 UI 状态 ──
    panel: PanelState,
    selected: HashSet<String>,
    expanded: HashSet<String>,
    /// 词表行的缓存（2026-10-11）：几千条时每帧重建（排序+过滤）是纯浪费，
    /// 指纹（词库版本/搜索/筛选/选择/展开）没变就直接复用。
    word_rows_cache: Option<(WordRowsFp, Vec<WordRow>)>,
    /// 词库内容的版本号：加载/重载/导入时 +1，用来给上面那个缓存做指纹
    lib_rev: u64,
    // ── 卡片 ──
    floats: Vec<FloatWin>,
    next_id: usize,
    /// 屏幕上真正放得下的张数
    shown_fit: usize,
    /// 「立即展示」后待报的勾选数：等 reconcile 算出真实上屏张数再写状态栏
    /// （以前直接报勾选数，和平铺截断后的实际张数对不上，见 ui() 的说明）
    pending_show: Option<usize>,
    /// 主库文件存在但读不懂：此时禁止任何写盘，免得把坏文件覆盖掉
    lib_corrupt: bool,
    /// 主库文件当前不在（被删/改名/原子保存间隙/被隔离）：也禁止写盘与状态清理，
    /// 保留内存里那份等着文件回来（见 poll_library / prune_state 的说明）
    lib_missing: bool,
    // ── 展示时间（P2）──
    /// 被永久关闭的展示排期（exe 同目录 `状态.json`）
    sc: schedule::State,
    sc_path: PathBuf,
    /// 状态文件是否可信（读不懂 = false；此时拒绝写盘，绝不覆盖坏文件）
    sc_ok: bool,
    /// 启动时定的"今天"；跨日时更新
    today: schedule::Date,
    /// 当前屏幕上的卡片来源（启动 = Auto）
    screen: Screen,
    /// 退出二次确认的武装时刻（5 秒后自动失效，免得"点过一次以后 × 就裸奔"）
    confirm_at: Option<Instant>,
    // ── 导入 ──
    import: Option<import::Session>,
    import_error: Option<(String, Vec<String>)>,
    status: Option<String>,
    // ── 其它 ──
    last_poll: Instant,
    last_persist: Instant,
    placed: bool,
    confirm_exit: bool,
    // ── 托盘（P3a；2026-12 重构见 tray.rs 文件头）──
    /// 托盘句柄（第一帧懒创建；建不起来时为 None，关闭行为按「退出」处理）
    tray: Option<tray::Tray>,
    /// 托盘创建尝试过几次（失败会重试，见 tray_tick；成功后清零）
    tray_attempts: u32,
    /// 下一次允许重试的时刻（None = 还没试过，立刻可试）
    tray_next_try: Option<Instant>,
    /// 托盘自检的下一次时刻（None = 当前没在自检）；见 tray_tick 的自检说明
    tray_check_at: Option<Instant>,
    /// 这轮自检已经查了几次（外壳确认之前最多查 TRAY_CHECK_MAX 次）
    tray_check_tries: u32,
    /// 托盘低频复检的下一次时刻（None = 没排期；每 TRAY_RECHECK_GAP 查一次，
    /// **与面板是否可见无关** —— 面板藏在托盘里时恰恰最需要复检，见 tray_tick）
    tray_recheck_at: Option<Instant>,
    /// 托盘图标当前是否确认可用（缓存值：自检/复检/关窗前的现查会更新它）。
    /// 设置页用它提示「托盘不可用时关闭=退出」，见 control::Ctx::tray_ready。
    tray_ready: bool,
    /// 首次收进托盘前的定位提示是否正在显示（关闭拦截置位；弹窗按钮或收进托盘后清掉）。
    tray_hint: bool,
    /// 仅验收：隐藏窗口真实帧导出；正常启动为 None。
    qa_shot: Option<crate::qa::QaShot>,
    qa_frame: u64,
    /// 托盘 tooltip 当前用的语言（语言切换后要重设 tooltip；创建时逻辑帧可能早于 ui）
    tray_lang: Option<crate::lang::Lang>,
    /// 面板窗口当前是否可见（每帧从「是否停靠 + 是否最小化」推导，见 logic）。
    /// **不要手工长期缓存**：最小化后从任务栏恢复时，只有按事实推导才能把状态纠回来。
    panel_visible: bool,
    /// 是否被「收进托盘」（窗口挪到屏幕外）。与最小化分开记：
    /// 最小化是用户操作、停靠是我们自己的状态，两者都可能让 panel_visible=false，
    /// 但只有它会阻止 `persist_geometry` 保存位置（停靠坐标不是用户摆的位置）。
    parked: bool,
    /// 收进托盘前的位置（窗口被挪到屏幕外；唤回时放回去）
    panel_home: Option<egui::Pos2>,
    /// 面板窗口的原生句柄（每帧从 `eframe::Frame` 取一次；0 = 还没拿到）。
    /// 收进托盘时要用它摘掉任务栏按钮（见 window::set_taskbar_visible）。
    /// 关闭钩子也挂在它上面（见 window::install_close_hook）。
    panel_hwnd: isize,
    /// 关闭钩子挂在哪一个句柄上（0 = 还没挂；幂等，句柄变化才重挂）
    close_hook_hwnd: isize,
    /// 明确退出（面板退出按钮 / 托盘菜单「退出」）：放行关闭，不再拦截
    exiting: bool,
    // ── 托盘右键菜单（P3a，自绘；见 menu.rs）──
    /// 菜单是否开着（右键图标打开；点条目 / ESC / 点了别处关闭）
    menu_open: bool,
    /// 打开时图标点击处的光标位置（物理像素），定位菜单用
    menu_pos: Option<(f32, f32)>,
    /// 还没给菜单请求过焦点：打开后第一帧请求一次（失焦即关，不能每帧都请求）
    menu_need_focus: bool,
    /// 菜单这一辈子拿到过焦点没有（拿到后失焦才判定为「点了别处」）
    menu_got_focus: bool,
    /// 下一次重试要焦点的时刻（时间基准；空闲时约 2s 一帧，按帧计数会变成几十秒一次）
    menu_refocus_at: Option<Instant>,
    // ── 单实例（P3c）──
    /// 唤回事件的等待线程（有人又启动了一次 → 把面板拿到前台）。字段只为「持有」而存在。
    #[allow(dead_code)]
    single_watch: single::Watcher,
}

/// 关闭拦截里「再点一次」提示的固定文案（和底栏确认文案同一件事，过期后要认得出来）
const EXIT_CONFIRM_HINT: &str = "再点一次 ✕ 就退出（5 秒内有效）";

/// 集合的指纹（顺序无关的哈希和）：判断选择/展开集合有没有变化
fn set_fingerprint(set: &std::collections::HashSet<String>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut acc: u64 = 0;
    for k in set {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        k.hash(&mut h);
        acc = acc.wrapping_add(h.finish());
    }
    acc
}

/// 词表行缓存的指纹：任一输入变化才重建（几千条的排序/过滤不能每帧跑）
#[derive(PartialEq)]
struct WordRowsFp {
    lib_rev: u64,
    search: String,
    filter: control::WordFilter,
    sel: u64,
    exp: u64,
}

impl LexideckApp {
    /// 「收进托盘」时面板挪去的屏幕外位置（在常规多屏布局之外；见 hide_panel）
    const PARK_POS: egui::Pos2 = egui::Pos2::new(-32000.0, -32000.0);

    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        control::sync_appearance(&cc.egui_ctx, ThemeKind::parse(&cfg.theme), cfg.corner_style);
        let path = library::lib_path();
        let loaded = library::load(&path);
        let (lib, warns, corrupt, missing) =
            (loaded.deck, loaded.warns, loaded.corrupt, loaded.missing);
        // 展示时间引擎：读关闭状态（读不懂 → sc_ok = false，之后拒绝写盘）、
        // 清掉主库里已经不存在的关闭项、定下"今天"
        let sc_path = schedule::state_path();
        let (sc, sc_ok) = schedule::load_state(&sc_path);
        let today = schedule::today();
        let qa_shot = crate::qa::shot_from_env();
        let qa_page = crate::qa::page_from_env();
        // 托盘事件处理器：进程内只能装一次（图标重建不换处理器）。
        // 作用：托盘事件一到就 request_repaint —— 点图标立刻出帧，不再等心跳。
        tray::install(&cc.egui_ctx);
        let mut app = Self {
            cfg,
            lib,
            lib_path: path,
            lib_mtime: None,
            lib_corrupt: corrupt,
            lib_missing: missing,
            sc,
            sc_path,
            sc_ok,
            today,
            screen: Screen::Auto, // 启动按今日展示上屏（不再直接用 cfg.shown）
            confirm_at: None,
            warns,
            panel: {
                let mut p = PanelState::default();
                if let Some(tab) = qa_page {
                    p.tab = tab;
                }
                p
            },
            selected: HashSet::new(),
            expanded: HashSet::new(),
            word_rows_cache: None,
            lib_rev: 0,
            floats: Vec::new(),
            next_id: 1,
            shown_fit: 0,
            pending_show: None,
            import: None,
            import_error: None,
            status: None,
            last_poll: Instant::now(),
            last_persist: Instant::now(),
            placed: false,
            confirm_exit: false,
            tray: None,
            tray_attempts: 0,
            tray_next_try: None,
            tray_check_at: None,
            tray_check_tries: 0,
            tray_recheck_at: None,
            tray_ready: false,
            tray_hint: false,
            qa_shot,
            qa_frame: 0,
            tray_lang: None,
            panel_visible: true,
            parked: false,
            panel_home: None,
            exiting: false,
            panel_hwnd: 0,
            close_hook_hwnd: 0,
            menu_open: false,
            menu_pos: None,
            menu_need_focus: false,
            menu_got_focus: false,
            menu_refocus_at: None,
            single_watch: single::watch(&cc.egui_ctx),
        };
        app.lib_mtime = library::mtime(&app.lib_path);
        app.prune_selection();
        app.prune_state();
        // 验收预置只在显式设置环境变量时生效：用于稳定复现任选/展开态的真实截图。
        let qa_select = crate::qa::select_first_from_env();
        if qa_select > 0 {
            for e in app.lib.words.iter().take(qa_select) {
                app.selected.insert(e.key());
            }
        }
        if let Some(key) = crate::qa::expand_key_from_env() {
            let key = if key.is_empty() {
                app.lib.words.first().map(|e| e.key()).unwrap_or_default()
            } else {
                key
            };
            if !key.is_empty() {
                app.expanded.insert(key);
            }
        }
        app
    }

    // ── 主库 ──

    fn reload_library(&mut self) {
        // 外部改动了主库：正在进行的导入会话是「基于旧库」算出来的，必须作废，
        // 否则会把过期选择写进新库（甚至写出重复词让整个库读不懂）。
        if self.import.is_some() {
            self.import = None;
            self.status = Some(crate::lang::l("导入已中止：主库被外部改动，本次选择未应用").into());
        }
        let loaded = library::load(&self.lib_path);
        self.lib = loaded.deck;
        self.lib_rev = self.lib_rev.wrapping_add(1);
        self.lib_corrupt = loaded.corrupt;
        self.lib_missing = loaded.missing;
        self.warns = loaded.warns;
        self.lib_mtime = library::mtime(&self.lib_path);
        self.prune_selection();
        self.prune_state();
        for f in &mut self.floats {
            f.invalidate_plan();
        }
    }

    /// 主库里已经不存在的关闭项清掉（启动 / 重载 / 导入后）。
    /// 主库读不懂**或不在**时都不动它：否则会拿空库把状态里的关闭项全删掉。
    fn prune_state(&mut self) {
        if self.lib_corrupt || self.lib_missing {
            return;
        }
        if self.sc.prune(&self.lib) && self.sc_ok {
            let _ = schedule::save_state(&self.sc_path, &self.sc);
        }
    }

    /// 勾选状态里已经不存在的词（导入/重载后）清掉
    fn prune_selection(&mut self) {
        if self.lib_missing {
            return; // 主库不在：别拿空库把勾选/展示清单清掉（等文件回来）
        }
        let keys: HashSet<String> = self.lib.words.iter().map(|w| w.key()).collect();
        self.selected.retain(|k| keys.contains(k));
        self.expanded.retain(|k| keys.contains(k));
        let shown: Vec<String> = self
            .cfg
            .shown
            .iter()
            .filter(|k| keys.contains(*k))
            .cloned()
            .collect();
        self.cfg.shown = shown;
    }

    fn save_library(&self) -> Result<(), String> {
        library::save(&self.lib_path, &self.lib)
    }

    /// 每 2 秒看看主库文件是否被外部改过（老师手改 JSON）
    fn poll_library(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(2000) {
            return;
        }
        self.last_poll = Instant::now();
        let m = library::mtime(&self.lib_path);
        if m == self.lib_mtime {
            return;
        }
        if m.is_none() {
            // 文件不见（被删/改名/编辑器「原子保存」的几毫秒间隙/被安全软件隔离）：
            // 保留内存里那份继续用，**绝不**换成空库去过 prune/写盘（那会把
            // 状态.json 里所有「已永久关闭」清掉）；记下当前状态，文件一回来
            // （m 变 Some）就走下面的重读分支。
            self.lib_mtime = None;
            self.lib_missing = true;
            self.status = Some(
                "主库文件暂时不见了（被删或改名）——继续用内存里那份，文件回来会自动重读".into(),
            );
            return;
        }
        self.reload_library();
        self.status = Some("主库文件被外部改动，已重新读取".into());
    }

    // ── 视图行 ──

    fn entry_by_key(&self, key: &str) -> Option<&Entry> {
        self.lib.words.iter().find(|w| w.key() == key)
    }

    /// 词条按首字母排序后的下标
    fn sorted_indices(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.lib.words.len()).collect();
        idx.sort_by(|a, b| {
            let (x, y) = (&self.lib.words[*a], &self.lib.words[*b]);
            x.key().cmp(&y.key())
        });
        idx
    }

    /// 词表行缓存的指纹：任一输入变化才重建（几千条的排序/过滤不能每帧跑）
    fn word_rows_fp(&self) -> WordRowsFp {
        WordRowsFp {
            lib_rev: self.lib_rev,
            search: self.panel.search.clone(),
            filter: self.panel.filter,
            sel: set_fingerprint(&self.selected),
            exp: set_fingerprint(&self.expanded),
        }
    }

    fn build_word_rows(&self) -> Vec<WordRow> {
        let q = self.panel.search.trim().to_lowercase();
        self.sorted_indices()
            .into_iter()
            .filter_map(|i| {
                let e = &self.lib.words[i];
                let key = e.key();
                let sel = self.selected.contains(&key);
                let expanded = self.expanded.contains(&key);
                match self.panel.filter {
                    WordFilter::Selected if !sel => return None,
                    WordFilter::Unselected if sel => return None,
                    _ => {}
                }
                if !q.is_empty() {
                    let hay = format!("{} {}", e.word, e.first_meaning()).to_lowercase();
                    if !hay.contains(&q) {
                        return None;
                    }
                }
                let mut details: Vec<(String, String)> = Vec::new();
                // 明细字符串只在展开行构建：6510 条的词库下，每帧给全部词条
                // join 这些字符串+建行结构是纯浪费（实测常态 CPU 42% 的大头）。
                if expanded {
                    if !e.senses.is_empty() {
                        details.push((
                            "词义".into(),
                            e.senses
                                .iter()
                                .map(|s| {
                                    let p = s.pos.trim();
                                    let m = s.meaning.trim();
                                    if p.is_empty() {
                                        m.to_string()
                                    } else {
                                        format!("{p} {m}")
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("　｜　"),
                        ));
                    }
                    if let Some(f) = e.forms_line() {
                        details.push(("变形".into(), f));
                    }
                    if !e.derivations.is_empty() {
                        details.push((
                            "同根词".into(),
                            e.derivations
                                .iter()
                                .map(|d| {
                                    let m = d
                                        .senses
                                        .iter()
                                        .map(|s| {
                                            let p = s.pos.trim();
                                            if p.is_empty() {
                                                s.meaning.trim().to_string()
                                            } else {
                                                format!("{p} {}", s.meaning.trim())
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                        .join("；");
                                    if m.is_empty() {
                                        d.word.clone()
                                    } else {
                                        format!("{} {}", d.word, m)
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("　｜　"),
                        ));
                    }
                    if !e.phrases.is_empty() {
                        details.push((
                            "短语".into(),
                            e.phrases
                                .iter()
                                .map(|p| {
                                    let m = p.meaning.trim();
                                    if m.is_empty() {
                                        p.text.clone()
                                    } else {
                                        format!("{} {}", p.text, m)
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("　｜　"),
                        ));
                    }
                    if !e.sentences.is_empty() {
                        details.push((
                            "例句".into(),
                            e.sentences
                                .iter()
                                .map(|s| {
                                    let z = s.zh.trim();
                                    if z.is_empty() {
                                        s.en.clone()
                                    } else {
                                        format!("{}（{z}）", s.en)
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("　｜　"),
                        ));
                    }
                    if !e.note.trim().is_empty() {
                        details.push(("备注".into(), e.note.clone()));
                    }
                }
                Some(WordRow {
                    key: key.clone(),
                    word: e.word.clone(),
                    meaning: e.first_meaning(),
                    details,
                    hidden: e.hide.clone(),
                    selected: sel,
                    expanded: self.expanded.contains(&key),
                })
            })
            .collect()
    }

    fn build_card_rows(&self) -> Vec<CardRow> {
        // 自动模式下把「今天生效的段」和「来源文件」查出来挂到卡片行上；
        // 手动展示没有日期段，来源就写"手动展示"。
        let act = schedule::active_today(&self.lib, self.today, &self.sc);
        self.floats
            .iter()
            .map(|f| {
                let a = act.iter().find(|a| a.word.trim().to_lowercase() == f.word);
                let mut hide = f.hide_extra.clone();
                if let Some(e) = self.entry_by_key(&f.word) {
                    for h in &e.hide {
                        if !hide.contains(h) {
                            hide.push(h.clone());
                        }
                    }
                }
                CardRow {
                    word: self
                        .entry_by_key(&f.word)
                        .map(|e| e.word.clone())
                        .unwrap_or_else(|| f.word.clone()),
                    range_label: a
                        .map(|a| {
                            a.ranges
                                .iter()
                                .map(|r| r.label())
                                .collect::<Vec<_>>()
                                .join("，")
                        })
                        .unwrap_or_default(),
                    source: a
                        .map(|a| a.source.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| crate::lang::l("手动展示").to_string()),
                    hide,
                }
            })
            .collect()
    }

    /// 卡片页的实时预览：只取当前真正上屏的第一张，使用与浮窗相同的 hide 集合。
    fn build_preview(&self, card_rows: &[CardRow]) -> Option<control::PreviewCard> {
        let row = card_rows.first()?;
        let key = row.word.trim().to_lowercase();
        let entry = self.lib.words.iter().find(|w| w.key() == key)?;
        Some(control::PreviewCard::from_entry(
            entry,
            &row.hide,
            &row.range_label,
            &row.source,
        ))
    }

    /// 排期页的一行 = 主库里一个词的一段日期（主库顺序，先导入的在前）
    fn build_plan_rows(&self) -> Vec<PlanRow> {
        let today = self.today;
        let mut out = Vec::new();
        for it in &self.lib.display_time {
            for r in &it.ranges {
                let state = schedule::range_state(r, today);
                let why = match state {
                    schedule::RangeState::Active => crate::lang::l("今天生效").to_string(),
                    schedule::RangeState::Future => {
                        let d = schedule::days_between(
                            today,
                            deck::parse_date(&r.from).unwrap_or(today),
                        );
                        if d <= 1 {
                            crate::lang::l("明天开始").to_string()
                        } else {
                            crate::lang::tf("还有 {d} 天开始", &[("d", &d)])
                        }
                    }
                    schedule::RangeState::Past => crate::lang::l("已结束").to_string(),
                };
                out.push(PlanRow {
                    word: it.word.clone(),
                    range: r.clone(),
                    state,
                    off: self.sc.is_off(&it.word, r),
                    source: it.source.clone(),
                    hide: it.hide.clone(),
                    expanded: self
                        .panel
                        .plans_open
                        .contains(&control::plan_key(&it.word, r)),
                    why,
                });
            }
        }
        out
    }

    // ── 卡片 ──

    /// 当前该按哪块屏算卡片（缩放系数 + 平铺锚点都跟着它）。
    ///
    /// 面板收进托盘 = 挪到 (-32000,-32000)：系统把它算成「**最近的**显示器」，
    /// 实时值会跳到另一块屏（P3a 实测：448 宽的卡隐藏后缩成 336、锚点也跑到左屏）。
    /// 所以规则是：面板可见 → 用实时值并记下来；收进托盘 → 用记下来的值。
    fn monitor_size(&self, ctx: &egui::Context) -> egui::Vec2 {
        let id = egui::Id::new("lexideck-monitor-size");
        if self.panel_visible {
            if let Some(ms) = ctx.input(|i| i.viewport().monitor_size) {
                if ms.x > 0.0 && ms.y > 0.0 {
                    ctx.data_mut(|d| d.insert_temp(id, ms));
                    return ms;
                }
            }
        }
        ctx.data(|d| d.get_temp::<egui::Vec2>(id))
            .unwrap_or(egui::vec2(1920.0, 1080.0))
    }

    /// 屏幕系数：不同分辨率下卡片相对屏幕的比例保持一致（1080p = 1.0）
    fn screen_scale(&self, ctx: &egui::Context) -> f32 {
        let ms = self.monitor_size(ctx);
        (ms.y / 1080.0).min(ms.x / 1920.0).clamp(0.5, 4.0)
    }

    fn make_plan(
        ctx: &egui::Context,
        entry: Option<&Entry>,
        th: &Theme,
        scale: f32,
        extra_hide: &[String],
    ) -> (Option<CardPlan>, egui::Vec2) {
        match entry {
            Some(e) => {
                let p = card::plan(ctx, e, th, scale, extra_hide);
                let size = egui::vec2(card::CARD_W * scale, p.height);
                (Some(p), size)
            }
            None => (None, egui::vec2(card::CARD_W * scale, 140.0 * scale)),
        }
    }

    /// 平铺：右上角起、自上而下、满一列向左开新列；放不下就截断。
    /// 返回 (落点, 放得下的张数)
    fn layout_cards(
        sizes: &[egui::Vec2],
        monitor: egui::Vec2,
        scale: f32,
    ) -> (Vec<egui::Pos2>, usize) {
        let gap = 18.0 * scale;
        let margin = 40.0 * scale;
        let top = 48.0 * scale;
        let bottom = 20.0 * scale;
        let w = card::CARD_W * scale;
        let max_cols = (((monitor.x - margin * 2.0 + gap) / (w + gap)).floor()).max(1.0) as usize;
        let mut out: Vec<egui::Pos2> = Vec::new();
        let mut y = top;
        let mut col = 0usize;
        for h in sizes {
            if y + h.y > monitor.y - bottom {
                col += 1;
                y = top;
                // 换到新列的头也放不下（单张就比屏幕高）→ 到此为止，按顺序截断
                if top + h.y > monitor.y - bottom {
                    break;
                }
            }
            if col >= max_cols {
                break;
            }
            let x = monitor.x - margin - w - col as f32 * (w + gap);
            if x < 0.0 {
                break;
            }
            out.push(egui::pos2(x, y));
            y += h.y + gap;
        }
        let n = out.len();
        (out, n)
    }

    /// 让悬浮窗数量 / 内容 / 位置与"当前屏幕来源"保持一致：
    /// Auto = 今日生效的词（带排期内隐藏），Manual = cfg.shown。截断/平铺算法不变。
    fn reconcile_floats(&mut self, ctx: &egui::Context, th: &Theme) {
        let scale = self.cfg.font_scale * self.screen_scale(ctx);
        let monitor = self.monitor_size(ctx);

        // 要显示的 (词条 key, 排期内额外隐藏)
        let want: Vec<(String, Vec<String>)> = match self.screen {
            Screen::Auto => {
                let mut out: Vec<(String, Vec<String>)> = Vec::new();
                // active_today 已按主库顺序（先导入的先上屏），并去掉被关闭的排期
                for a in schedule::active_today(&self.lib, self.today, &self.sc) {
                    // 映射到主库里的词条 key；库里没有的词跳过
                    let key = a.word.trim().to_lowercase();
                    if let Some(e) = self.lib.words.iter().find(|w| w.key() == key) {
                        out.push((e.key(), a.hide));
                    }
                    if out.len() >= control::MAX_FLOATS {
                        break;
                    }
                }
                out
            }
            Screen::Manual => self
                .cfg
                .shown
                .iter()
                .filter(|k| self.entry_by_key(k).is_some())
                .map(|k| (k.clone(), Vec::new()))
                .take(control::MAX_FLOATS)
                .collect(),
        };

        // 先估算每张的高度：已有的用真实尺寸，没建的按经验值
        let est = 150.0 * scale;
        let sizes: Vec<egui::Vec2> = want
            .iter()
            .enumerate()
            .map(|(i, _)| {
                self.floats
                    .get(i)
                    .and_then(|f| f.size)
                    .unwrap_or(egui::vec2(card::CARD_W * scale, est))
            })
            .collect();
        let (pos, fit) = Self::layout_cards(&sizes, monitor, scale);
        self.shown_fit = fit;

        let want: Vec<(String, Vec<String>)> = want.into_iter().take(fit).collect();

        // 多余的窗关掉
        while self.floats.len() > want.len() {
            self.floats.pop();
        }
        for (i, f) in self.floats.iter_mut().enumerate() {
            let (w, h) = &want[i];
            if f.word != *w || f.hide_extra != *h {
                f.word = w.clone();
                f.hide_extra = h.clone();
                f.plan_key = None;
                f.invalidate_plan();
            }
            let target = pos.get(i).copied();
            if target != f.pos {
                f.pos = target;
                if let Some(p) = target {
                    let vid = ViewportId::from_hash_of(("lexideck-float", f.id));
                    ctx.send_viewport_cmd_to(vid, ViewportCommand::OuterPosition(p));
                }
            }
        }
        // 缺的窗补上。注意：窗口被**最小化**时 eframe 会走那条没有事件循环上下文的
        // 直接补画旁路（同 hide_panel 注释里的坑），此刻新建窗口会被静默跳过 →
        // egui 断言崩。所以最小化时先不建，等窗口恢复后下一帧再补。
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        if !minimized {
            while self.floats.len() < want.len() {
                let i = self.floats.len();
                let (w, h) = want[i].clone();
                self.spawn_float(ctx, th, w, h, pos.get(i).copied(), scale);
            }
        }
    }

    fn spawn_float(
        &mut self,
        ctx: &egui::Context,
        th: &Theme,
        word: String,
        hide_extra: Vec<String>,
        pos: Option<egui::Pos2>,
        scale: f32,
    ) {
        if self.floats.len() >= control::MAX_FLOATS {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let (_, size) = Self::make_plan(ctx, self.entry_by_key(&word), th, scale, &hide_extra);
        let mut fw = FloatWin {
            id,
            word: word.clone(),
            anim: Anim::new(),
            drag: float::DragState::default(),
            anim_at: None,
            plan_dirty: true,
            pos,
            plan: None,
            plan_key: None,
            hide_extra,
            size: Some(size),
        };
        fw.replay_anim();
        self.floats.push(fw);
    }

    /// 逐帧声明所有悬浮窗 viewport（含排版计划重建）
    fn draw_floats(&mut self, ctx: &egui::Context, th: &Theme) {
        let scale = self.cfg.font_scale * self.screen_scale(ctx);
        // 层级与穿透各管各的（两者独立，四种组合都可能）
        let level = window::level_of(self.cfg.layer);
        let passthrough = self.cfg.passthrough;
        let theme_kind = th.kind;

        for f in self.floats.iter_mut() {
            let vid = ViewportId::from_hash_of(("lexideck-float", f.id));
            let entry = self.lib.words.iter().find(|w| w.key() == f.word);

            let key = entry.map(|e| {
                (
                    e.key(),
                    f32::to_bits(scale),
                    theme_kind,
                    f.hide_extra.clone(),
                )
            });
            if f.plan_key != key {
                f.plan_key = key;
                f.invalidate_plan();
            }

            let size = f
                .size
                .unwrap_or(egui::vec2(card::CARD_W * scale, 140.0 * scale));
            let builder = window::float_viewport(f.id, f.pos, level, passthrough, size);
            // 句柄每帧只查一次，三个用途共用（任务栏自查 / 触摸注册 / 拖拽取位置）。
            // 以前三次查找都做全桌面 FindWindowW，每卡每帧三次（评审实测指出）。
            let card_hwnd = window::find_window_by_title(&window::float_title(f.id));

            ctx.show_viewport_immediate(vid, builder, |ui, _class| {
                fps_tick(ui.ctx(), "card");
                // with_taskbar(false) 实测不生效（见 window::ensure_no_taskbar_hwnd 的说明），
                // 卡片会被塞进任务栏；每帧自查自纠一次，窗口重建也能纠回来
                window::ensure_no_taskbar_hwnd(card_hwnd);
                // 穿透时卡片要退出「触摸注册」：WM_TOUCH 不认透明（见
                // window::ensure_touch_state_hwnd 的说明），注册着就直达卡片、漏不到下面的 PPT。
                // 与 ensure_no_taskbar_hwnd 同理：每帧自查自纠，窗口重建也能纠回来。
                window::ensure_touch_state_hwnd(card_hwnd, passthrough);
                f.start_anim_if_due();
                if f.anim_at.is_some() {
                    ui.ctx().request_repaint_of(ui.ctx().viewport_id());
                }
                // ⚠️ 排版必须在这里做（悬浮窗自己的 pass 里）
                if f.plan_dirty {
                    f.plan_dirty = false;
                    let plan = entry.map(|e| card::plan(ui.ctx(), e, th, scale, &f.hide_extra));
                    f.plan = plan;
                    if let Some(p) = &f.plan {
                        let want = egui::vec2(card::CARD_W * scale, p.height);
                        if Some(want) != f.size {
                            f.size = Some(want);
                            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(want));
                        }
                    }
                }
                float::draw(
                    ui,
                    &mut f.anim,
                    f.plan.as_ref(),
                    th,
                    scale,
                    card_hwnd,
                    &mut f.drag,
                );
            });
        }
    }

    // ── 主窗口几何 ──

    fn place_once(&mut self, ctx: &egui::Context) {
        if self.placed {
            return;
        }
        let pos = match (self.cfg.window_x, self.cfg.window_y) {
            // x 明显在屏幕外 = 上一版「收进托盘」留下的脏位置，别用
            (Some(x), Some(y)) if x > -10000.0 => Some(egui::pos2(x, y)),
            _ => {
                let ms = self.monitor_size(ctx);
                Some(egui::pos2(60.0, (ms.y - self.cfg.window_h - 80.0).max(0.0)))
            }
        };
        if let Some(p) = pos {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
            self.placed = true;
        }
    }

    fn persist_geometry(&mut self, ctx: &egui::Context) {
        if self.last_persist.elapsed() < Duration::from_millis(2000) {
            return;
        }
        let vp = ctx.input(|i| i.viewport().clone());
        let mut dirty = false;
        if let Some(r) = vp.inner_rect {
            let w = r.width().round();
            let h = r.height().round();
            if (w - self.cfg.window_w).abs() > 1.0 {
                self.cfg.window_w = w;
                dirty = true;
            }
            if (h - self.cfg.window_h).abs() > 1.0 {
                self.cfg.window_h = h;
                dirty = true;
            }
        }
        if let Some(r) = vp.outer_rect {
            // 收进托盘时窗口被挪到屏幕外 —— 那个位置不能存进设置（下次启动就找不回来了）。
            // 注意还要按坐标本身排除一次：`show_panel` 会把 panel_visible 先置 true，
            // 而 OuterPosition 命令要到这一帧结束才真正生效——此时读到的还是 -32000，
            // 只看 panel_visible 会把停靠位置写进设置（真机实测写脏过）。
            let (x, y) = (r.min.x.round(), r.min.y.round());
            if self.panel_visible && x > -10000.0 {
                let changed = match (self.cfg.window_x, self.cfg.window_y) {
                    (Some(px), Some(py)) => (x - px).abs() > 1.0 || (y - py).abs() > 1.0,
                    _ => true,
                };
                if changed {
                    self.cfg.window_x = Some(x);
                    self.cfg.window_y = Some(y);
                    dirty = true;
                }
            }
        }
        if dirty {
            config::save(&config::settings_path(), &self.cfg);
            self.last_persist = Instant::now();
        }
    }

    // ── 托盘 / 关闭拦截（P3a；2026-12 重构）──

    /// 最小化也算「不可见」：eframe 对最小化窗口只跑 `logic` 不跑 `ui`，
    /// 面板可见性必须按事实算，否则托盘点击会误判成「隐藏」。
    fn minimized(ctx: &egui::Context) -> bool {
        ctx.input(|i| i.viewport().minimized).unwrap_or(false)
    }

    /// 托盘可用吗：设置成驻留托盘 **并且** 图标此刻真的在外壳里（现问一次）。
    /// 建不起来/失联时不敢藏面板（没有唤回通道 = 把自己锁死），关闭按「退出」处理。
    /// 现问一次的成本是一次 `Shell_NotifyIconGetRect`，只在「关窗/隐藏」这类低频动作上发生。
    ///
    /// 「刚创建、首次自检还没跑」的短暂窗口（≤0.7s）按可用处理：启动后立刻点 ✕ / 托盘
    /// 不应被当成「没有托盘」（旧行为是建出句柄就算可用，这里保留那半秒的手感，
    /// 之后以自检结果为准；真没注册成功会在自检里被丢掉并重试）。
    fn use_tray(&mut self) -> bool {
        if self.cfg.close_action != CloseAction::Tray {
            return false;
        }
        let Some(t) = &self.tray else {
            return false;
        };
        let ok = t.verify();
        self.tray_ready = ok;
        if ok {
            return true;
        }
        self.tray_check_at.is_some() && self.tray_check_tries == 0
    }

    /// 把面板收进托盘 = 挪到屏幕外（**不是** `Visible(false)`，原因见下）。
    ///
    /// eframe 0.36 对「不可见/最小化窗口」会走一条直接补画的旁路
    /// （run.rs `check_redraw_requests`，为修 egui#5229 的 Windows 问题所加）。
    /// 那条路**没有登记事件循环上下文**，于是「新建窗口」（= 新建浮窗/词卡）会被
    /// 静默跳过，egui 随即断言崩（`egui backend is implemented incorrectly`）——
    /// 实测：面板隐藏时从托盘点「显示全部卡片」必崩；课堂上新词到点上屏同样会崩。
    /// 挪到屏幕外则窗口仍是「可见」态，所有帧都走正常路径，建新窗口安全。
    fn hide_panel(&mut self, ctx: &egui::Context) {
        // 收进托盘时菜单没有继续存在的理由（它是独立视口，会一直浮在桌面最上层）
        self.menu_open = false;
        self.tray_hint = false;
        // 最小化时先还原：否则接下来的 OuterPosition 落不实，面板会停在
        // 「最小化 + 屏外 + 无任务栏按钮」的死状态（唤回时也解不开）。
        if Self::minimized(ctx) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        }
        if self.panel_visible {
            // 记住露脸时的位置，唤回时放回去（最小化时 outer_rect 是 None，别拿它覆盖）
            if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                self.panel_home = Some(r.min);
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Self::PARK_POS));
        // 只挪屏外不够：窗口还是「可见」态，任务栏按钮会一直留着（用户实测报过）。
        // 摘掉 WS_EX_APPWINDOW、置成 WS_EX_TOOLWINDOW —— 任务栏和 Alt+Tab 里都不再出现，
        // 但窗口本身仍是「可见」的，所有帧走正常路径（新建浮窗不会踩 eframe 那条旁路）。
        window::set_taskbar_visible(self.panel_hwnd, false);
        // 顺带把工作集还给系统（实测 132MB → 9MB）：收进托盘后绝大多数页都闲着，
        // 留着白占内存；缺页时系统自己换回来，唤出无感。
        // 注意：现在没有 1Hz 心跳重绘了，空出来的页不会被反复拉回（旧实现约 +3MB/15s）。
        trim_working_set();
        self.parked = true;
        self.panel_visible = false;
    }

    /// 把面板放回屏幕里并拿到前台。三处共用：托盘图标 / 托盘菜单 / 第二次启动（单实例唤回）。
    /// 收进托盘时窗口被挪到了屏幕外，所以唤回必须显式放回原位。
    fn show_panel(&mut self, ctx: &egui::Context) {
        // 最小化过就先还原：winit 的 Focus 对最小化窗口是 no-op（SetForegroundWindow 不还原），
        // 只发 Visible(true) 也解不开（窗口本来就是可见态）。
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        // 先把任务栏按钮还回来（收进托盘时摘掉了）
        window::set_taskbar_visible(self.panel_hwnd, true);
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        // 用记住的屏（此刻还没翻回可见，实时值会是屏外那个「最近的屏」）
        let ms = self.monitor_size(ctx);
        // 顺序：① 上次收进托盘前的位置；② 设置里存的位置（比如最小化前的位置）；
        // ③ 默认左下角。最小化时 outer_rect 是 None，② 是唯一的恢复线索。
        let saved = match (self.cfg.window_x, self.cfg.window_y) {
            (Some(x), Some(y)) if x > -10000.0 => Some(egui::pos2(x, y)),
            _ => None,
        };
        let fallback =
            saved.or_else(|| Some(egui::pos2(60.0, (ms.y - self.cfg.window_h - 80.0).max(0.0))));
        if let Some(p) = self.panel_home.take().or(fallback) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
        }
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.parked = false;
        self.panel_visible = true;
    }

    /// 明确退出：置上 `exiting`（关闭拦截放行）→ 存设置 → 请 eframe 关根窗口。
    /// 面板退出按钮、托盘菜单「退出」、两次确认关闭都走这里。
    fn quit_now(&mut self, ctx: &egui::Context) {
        self.exiting = true;
        config::save(&config::settings_path(), &self.cfg);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// 退出二次确认过期（5 秒）。放在 logic 里：最小化/隐藏时 ui 不跑，确认也要能过期。
    fn expire_confirm(&mut self) {
        if !self.confirm_exit {
            self.confirm_at = None;
            return;
        }
        match self.confirm_at {
            Some(t) if t.elapsed() >= Duration::from_secs(5) => {
                self.confirm_exit = false;
                self.confirm_at = None;
                if self.status.as_deref() == Some(crate::lang::l(EXIT_CONFIRM_HINT)) {
                    self.status = None;
                }
            }
            None => self.confirm_at = Some(Instant::now()),
            _ => {}
        }
    }

    /// 关闭拦截（系统级关闭：Alt+F4 / 任务栏「关闭窗口」/ 系统菜单「关闭」）。
    ///
    /// `window::install_close_hook` 在窗口过程里把 `WM_CLOSE` **吞掉**并置标记：
    /// 这样即使面板最小化、eframe 只跑 `logic` 不跑 `ui`，关闭请求也不会绕过应用直接被
    /// eframe 关掉（旧实现里最小化状态下点关闭 = 进程直接退出，卡片一起消失）。
    /// eframe 自己的 `close_requested` 作为兜底（钩子没挂上时仍然有效）。
    ///
    /// 面板自绘 ✕ 的两条路（托盘模式首击隐藏、退出模式二次确认）分别走
    /// handle_control 的 confirm_arm / exit 分支，不从这里过。
    fn intercept_close(&mut self, ctx: &egui::Context) {
        let sys = window::take_close_requested();
        let eframe_req = ctx.input(|i| i.viewport().close_requested());
        if cfg!(debug_assertions) && (sys || eframe_req) {
            eprintln!(
                "[close] sys={sys} eframe={eframe_req} exiting={} confirm={} tray_mode={}",
                self.exiting,
                self.confirm_exit,
                self.cfg.close_action == CloseAction::Tray
            );
        }
        if !sys && !eframe_req {
            return;
        }
        if self.exiting {
            return; // 明确退出：放行（eframe 接着退进程）
        }
        if self.use_tray() {
            if eframe_req {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            // 第一次收进托盘前，先让用户知道 Win11 把新图标放在 `^` 折叠区；
            // 不说明就隐藏，会觉得程序「关没了」。确认过一次后走原路径，不再打断。
            if !self.cfg.tray_hint_seen {
                self.tray_hint = true;
                ctx.request_repaint();
                return;
            }
            self.hide_panel(ctx);
            self.status = Some(
                crate::lang::l(
                    "已收进托盘（图标在右下角 ^ 折叠区；右键唤回，或再次启动 Lexideck）",
                )
                .into(),
            );
            return;
        }
        // 直接退出（或托盘不可用时的退化路径）：沿用 5 秒二次确认
        if self.confirm_exit {
            // 5 秒内第二次关闭：明确退出（钩子吞过 WM_CLOSE，这里要自己发 Close）
            self.quit_now(ctx);
            return;
        }
        if eframe_req {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.confirm_exit = true;
        self.confirm_at = Some(Instant::now());
        // 托盘不可用时不静默降级：明确告诉用户「再点一次就真的退出了」
        self.status = Some(if self.cfg.close_action == CloseAction::Tray {
            crate::lang::l("托盘不可用：再点一次关闭将直接退出程序（先把程序放到普通文件夹再试）")
                .into()
        } else {
            crate::lang::l(EXIT_CONFIRM_HINT).into()
        });
    }

    /// 托盘自检节奏：建好之后隔这么久查第一次，之后每次再隔这么久重查。
    /// 见 tray_tick 的自检说明（为什么要查）。
    const TRAY_CHECK_GAP: Duration = Duration::from_millis(700);
    /// 托盘自检最多查几次：外壳可能慢半拍，多给两次机会再判「没进托盘」。
    const TRAY_CHECK_MAX: u32 = 3;
    /// 托盘低频复检间隔（**与面板是否可见无关**：面板藏在托盘里时最需要复检）
    const TRAY_RECHECK_GAP: Duration = Duration::from_secs(45);

    /// 自检判定：`ok` = 外壳这次确认图标在托盘里了吗；`tries` = 已查次数（含这次）。
    /// 返回 true = 还要再查一次（还没确认、但还有机会）；false = 到此为止（确认了、或查够次数判失败）。
    /// 纯函数，好测。
    fn tray_check_again(ok: bool, tries: u32) -> bool {
        !ok && tries < Self::TRAY_CHECK_MAX
    }

    /// 托盘创建失败后，第 `attempts` 次尝试之后该等多久再试。
    /// 前几次快试（覆盖「启动那一瞬间外壳没准备好」这类瞬时失败），之后每分钟慢补一次。
    fn tray_retry_gap(attempts: u32) -> Duration {
        if attempts < 5 {
            Duration::from_secs(2)
        } else {
            Duration::from_secs(60)
        }
    }

    /// 这一帧该不该再试一次建托盘；该试就把下次时间点排上（见 tray_tick 的说明）。
    fn tray_due(&mut self) -> bool {
        let now = Instant::now();
        if let Some(t) = self.tray_next_try {
            if now < t {
                return false;
            }
        }
        self.tray_next_try = Some(now + Self::tray_retry_gap(self.tray_attempts));
        true
    }

    /// 托盘懒创建 + 每帧收干事件 + 低频自检/复检。
    ///
    /// **必须由 `logic()` 调用**（不是 `ui()`）：最小化/不可见时 eframe 只跑 `logic`，
    /// 把托盘轮询留在 `ui()` 里会让「最小化 → 托盘点击完全无响应、关闭直接退出」。
    ///
    /// **创建失败会重试**：前几次每 2 秒试一遍，之后每分钟补试一次，成功即恢复正常并把
    /// 重试计数清零。原先「失败只写一句 status、不重试」会让一次瞬时失败毁掉整轮托盘。
    fn tray_tick(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        // 隐藏验收：不向系统通知区注册任何图标，同时把托盘视为就绪，避免验收帧被环境提示污染。
        if crate::qa::hidden() {
            self.tray_ready = true;
            return;
        }
        // 关闭钩子：幂等挂一次（面板窗口理论上不会重建，但句柄变化时要重挂）。
        // 只在**挂成功**时缓存句柄：SetWindowSubclass 偶发失败时下一帧会重试，
        // 而不是静默退化成「最小化时关窗口由 eframe 直接处理」。
        if self.panel_hwnd != 0 && self.close_hook_hwnd != self.panel_hwnd {
            if window::install_close_hook(self.panel_hwnd, ctx) {
                self.close_hook_hwnd = self.panel_hwnd;
            }
        }

        if self.tray.is_none() && self.tray_due() {
            self.tray_attempts += 1;
            match tray::Tray::create(ctx, panel_hwnd(frame)) {
                Ok(t) => {
                    self.tray = Some(t);
                    // 建成功 ≠ 图标真的进了通知区（crate 把 NIM_ADD 的返回值吞了，
                    // 见 tray.rs 文件头）。先别报「已就绪」，隔一会儿回问外壳一次。
                    self.tray_ready = false;
                    self.tray_check_tries = 0;
                    self.tray_check_at = Some(Instant::now() + Self::TRAY_CHECK_GAP);
                }
                Err(e) => {
                    // 失败原因照实写出来（含 crate 给的细节）—— 用户看不到图标时，
                    // 这一行就是唯一线索；面板底部状态栏一直在。
                    self.status = Some(crate::lang::tf(
                        "托盘图标创建失败（第 {n} 次）：{e}；关闭窗口按「直接退出」处理，稍后自动重试",
                        &[("n", &self.tray_attempts), ("e", &e)],
                    ));
                }
            }
        }
        // 初检：建好之后隔 700ms 回问外壳，最多 TRAY_CHECK_MAX 次。
        if let Some(at) = self.tray_check_at {
            if Instant::now() >= at {
                self.tray_check_tries += 1;
                let ok = self.tray.as_ref().is_some_and(|t| t.verify());
                if ok {
                    self.tray_check_at = None;
                    self.tray_ready = true;
                    self.tray_attempts = 0;
                    // 到这一步才算真的「已注册」（不代表用户看得见，见 tray.rs 文件头）
                    self.status = Some(crate::lang::l(
                        "托盘图标已就绪：关掉面板＝收进托盘（图标在右下角 ^ 折叠区，可拖出来常驻）",
                    )
                    .into());
                } else if Self::tray_check_again(false, self.tray_check_tries) {
                    self.tray_check_at = Some(Instant::now() + Self::TRAY_CHECK_GAP);
                } else {
                    // 查够次数还是没有：如实报「没进通知区」，把图标丢掉交给重试重建。
                    self.tray_check_at = None;
                    self.tray_ready = false;
                    self.tray = None;
                    self.tray_next_try =
                        Some(Instant::now() + Self::tray_retry_gap(self.tray_attempts));
                    self.status = Some(
                        crate::lang::l(
                            "注意：托盘图标没能进入系统通知区（外壳静默拒绝了它）——\
                         已按「没有托盘」处理并自动重试；已知一类原因是程序所在的文件夹，\
                         把程序换到别的文件夹通常立刻恢复",
                        )
                        .into(),
                    );
                }
            }
        }
        // 低频复检：**与面板是否可见无关**（面板藏在托盘里时恰恰最需要复检：
        // Explorer 重启后 crate 的重挂失败是静默的，见 tray-icon windows/mod.rs:378-388）。
        if self.tray.is_some() {
            // `is_none_or`：没排过复检时间 = 立刻查一次
            let due = self.tray_recheck_at.is_none_or(|t| Instant::now() >= t);
            if due {
                self.tray_recheck_at = Some(Instant::now() + Self::TRAY_RECHECK_GAP);
                // 初检进行中的那支自己管着；这里只复检「已通过初检」的
                if self.tray_check_at.is_none() {
                    let ok = self.tray.as_ref().is_some_and(|t| t.verify());
                    self.tray_ready = ok;
                    if !ok {
                        self.tray = None;
                        self.tray_next_try =
                            Some(Instant::now() + Self::tray_retry_gap(self.tray_attempts));
                        self.status = Some(crate::lang::l(
                            "托盘图标失联了（系统可能重启过桌面）——已按「没有托盘」处理并自动重建",
                        )
                        .into());
                    }
                }
            }
        } else {
            self.tray_recheck_at = None;
        }
        // 事件（handler 已经在到达时把它们塞进队列并唤醒过一帧；这里只做映射）
        let actions: Vec<tray::TrayAction> = match &self.tray {
            Some(t) => {
                t.touch(); // 告诉看门狗"这一帧来了"（冻住检测用，见 tray.rs 文件头）
                t.poll()
            }
            None => Vec::new(),
        };
        for a in actions {
            self.do_tray_action(ctx, a);
        }
    }

    /// 执行一条托盘意图。图标点击与自绘菜单共用这条路由，保证两边行为一致。
    fn do_tray_action(&mut self, ctx: &egui::Context, a: tray::TrayAction) {
        match a {
            tray::TrayAction::OpenMenu { x, y } => {
                // 菜单是普通视口，只能在 ui() 里画。面板最小化时这一帧没有 ui，所以先唤回，
                // 菜单在窗口恢复后的第一帧出现；面板本来就可见时同一帧就能画出来。
                if !self.panel_visible || Self::minimized(ctx) {
                    self.show_panel(ctx);
                    self.status = Some(crate::lang::l("面板已唤回").into());
                }
                // 记下图标点击处（物理像素）；菜单在同一帧的 draw_menu 里画出来。
                // 菜单开着时再右键 = 换个位置重开，不叠窗。
                self.menu_pos = Some((x, y));
                self.menu_open = true;
                self.menu_need_focus = true;
                self.menu_refocus_at = None;
            }
            tray::TrayAction::TogglePanel => {
                // 双击去抖已在 tray::actions_from_events 里按 DoubleClick 处理（只执行一次），
                // 这里不再按时间窗吞掉「收起后马上唤回」这类正常操作。
                if !self.panel_visible || Self::minimized(ctx) {
                    self.show_panel(ctx);
                    self.status = Some(crate::lang::l("面板已唤回").into());
                } else if self.use_tray() {
                    self.hide_panel(ctx);
                    self.status = Some(crate::lang::l(
                        "面板已收进托盘（图标在右下角 ^ 折叠区；右键唤回，或再次启动 Lexideck）",
                    )
                    .into());
                } else {
                    // 托盘不可用：不把面板藏走（藏了就没有唤回通道 = 锁死），给明确提示。
                    self.status = Some(crate::lang::l(
                        "托盘不可用，面板保持显示：可把程序换到普通文件夹后重试，或用设置页的「打开任务栏设置」",
                    )
                    .into());
                }
            }
            // 复用面板里的动作，保持两边行为一致
            tray::TrayAction::ShowCards => {
                let res = control::ControlResult {
                    back_to_today: true,
                    ..Default::default()
                };
                self.handle_control(ctx, res);
            }
            tray::TrayAction::HideCards => {
                let res = control::ControlResult {
                    close_all: true,
                    ..Default::default()
                };
                self.handle_control(ctx, res);
            }
            tray::TrayAction::Quit => self.quit_now(ctx),
        }
    }

    /// 菜单位置（egui 点）：右下角贴住点击处，再钳进「点击处所在显示器的工作区」。
    /// 工作区拿不到时退回「面板所在屏尺寸」的旧钳制（不会崩，只是可能不够准）。
    fn menu_pos_in_points(&self, ctx: &egui::Context, x: f32, y: f32) -> egui::Pos2 {
        let ppp = ctx.pixels_per_point();
        let want = egui::pos2(x / ppp - menu::W, y / ppp - menu::H);
        if let Some(wa) = window::work_area_for_point(x, y) {
            // 工作区是物理像素；和 x/y 用同一个 ppp 换算，保证两者在同一坐标系里钳制
            let min = wa.min / ppp;
            let max = wa.max / ppp;
            return egui::pos2(
                want.x.clamp(min.x, (max.x - menu::W).max(min.x)),
                want.y.clamp(min.y, (max.y - menu::H).max(min.y)),
            );
        }
        let ms = self.monitor_size(ctx);
        egui::pos2(
            want.x.clamp(0.0, (ms.x - menu::W).max(0.0)),
            want.y.clamp(0.0, (ms.y - menu::H).max(0.0)),
        )
    }

    /// 画托盘右键菜单（自绘，即时视口；机制见 menu.rs）。
    ///
    /// 为什么不用系统原生菜单：原生菜单走模态 TrackPopupMenu，会把 winit 主循环
    /// 冻住、并可能卡成「点不动的幽灵」（tray.rs 文件头有完整实测记录）。
    /// 自绘菜单只是普通的一帧里画出的小窗口：不冻主循环、样式和面板同源。
    /// 关闭条件：点了条目 / ESC / 失焦（点到别处——菜单都拿过一次焦点后才启用，
    /// 免得新窗口还没拿到焦点就被误判关掉；一直没拿到就每 400ms 重试要一次焦点，
    /// 免得系统前台锁拒绝过一次之后菜单永远关不掉）。
    /// 注：重试用**时间基准**——空闲时整机约 2 秒一帧，按帧计数会退化成半分钟一次。
    fn draw_menu(&mut self, ctx: &egui::Context, th: &Theme) {
        if !self.menu_open {
            return;
        }
        let panel_visible = self.panel_visible;
        let need_focus = self.menu_need_focus;
        self.menu_need_focus = false;
        let now = Instant::now();
        let refocus = !self.menu_got_focus && self.menu_refocus_at.is_some_and(|t| now >= t);
        if !self.menu_got_focus && (refocus || self.menu_refocus_at.is_none()) {
            self.menu_refocus_at = Some(now + Duration::from_millis(400));
        }
        let (x, y) = self.menu_pos.unwrap_or((0.0, 0.0));
        // 光标位置是物理像素、egui 用点；菜单右下角贴住点击处（托盘菜单惯例：向上向左展开）。
        // 位置钳制到「点击处所在显示器的工作区」，多屏 / 任务栏在侧边 / 高 DPI 下不跑出屏。
        let pos = self.menu_pos_in_points(ctx, x, y);
        let vid = ViewportId::from_hash_of(("lexideck-menu", 0u8));
        let mut act: Option<tray::TrayAction> = None;
        let mut close = false;
        let mut got_focus = self.menu_got_focus;
        ctx.show_viewport_immediate(vid, window::menu_viewport(pos), |ui, _class| {
            if need_focus || refocus {
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            }
            // 菜单窗口也会被塞进任务栏（with_taskbar 实测不生效，见 window.rs），
            // 和卡片一样每帧自查自纠一次
            window::ensure_no_taskbar_by_title(window::MENU_TITLE);
            match ui.input(|i| i.viewport().focused) {
                Some(true) => got_focus = true,
                Some(false) if got_focus => close = true,
                _ => {}
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            act = menu::draw(ui, th, panel_visible);
        });
        self.menu_got_focus = got_focus;
        if act.is_some() || close {
            self.menu_open = false;
            self.menu_got_focus = false;
            self.menu_refocus_at = None;
        }
        if let Some(a) = act {
            self.do_tray_action(ctx, a);
        }
    }

    // ── 意图处理 ──

    fn handle_control(&mut self, ctx: &egui::Context, res: control::ControlResult) {
        if res.style_changed {
            let lvl = window::level_of(self.cfg.layer);
            // 层级与穿透是两件事，两个都要发全（两者独立，四种组合都可能）
            let pt = self.cfg.passthrough;
            for f in &self.floats {
                let vid = ViewportId::from_hash_of(("lexideck-float", f.id));
                ctx.send_viewport_cmd_to(vid, ViewportCommand::WindowLevel(lvl));
                ctx.send_viewport_cmd_to(vid, ViewportCommand::MousePassthrough(pt));
            }
        }
        if res.open_taskbar_settings {
            // 用户已经看到「其他系统托盘图标」在哪，首次定位提示不必再挡一次关闭。
            self.cfg.tray_hint_seen = true;
            config::save(&config::settings_path(), &self.cfg);
            open_taskbar_settings();
            self.status = Some(
                crate::lang::l(
                    "已打开「任务栏」设置：把 Lexideck 从「其他系统托盘图标」里打开，图标就常驻了",
                )
                .into(),
            );
        }
        if let Some(action) = res.tray_hint_action {
            match action {
                control::TrayHintAction::OpenSettings => {
                    // 记住「已经说明过」，但弹窗保持显示：用户从设置页回来后，
                    // 还要能选择「收进托盘」或「暂不隐藏」。
                    self.cfg.tray_hint_seen = true;
                    config::save(&config::settings_path(), &self.cfg);
                    open_taskbar_settings();
                    self.status = Some(
                        crate::lang::l(
                            "已打开「任务栏」设置：把 Lexideck 从「其他系统托盘图标」里打开，图标就常驻了",
                        )
                        .into(),
                    );
                }
                control::TrayHintAction::Dismiss => {
                    self.tray_hint = false;
                    self.status = Some(crate::lang::l("面板保持显示").into());
                }
                control::TrayHintAction::Hide => {
                    self.tray_hint = false;
                    if self.use_tray() {
                        if !self.cfg.tray_hint_seen {
                            self.cfg.tray_hint_seen = true;
                            config::save(&config::settings_path(), &self.cfg);
                        }
                        self.hide_panel(ctx);
                        self.status = Some(
                            crate::lang::l(
                                "已收进托盘（图标在右下角 ^ 折叠区；右键唤回，或再次启动 Lexideck）",
                            )
                            .into(),
                        );
                    } else {
                        self.status = Some(
                            crate::lang::l(
                                "托盘不可用，面板保持显示：可把程序换到普通文件夹后重试，或用设置页的「打开任务栏设置」",
                            )
                            .into(),
                        );
                    }
                }
            }
        }
        if res.reload {
            self.reload_library(); // 里面已经 prune_state
            self.status = Some("已重新读取主库".into());
        }
        if res.pick_import {
            // 开新导入时清掉上一次的错误弹窗（否则错误分支会压住冲突弹窗）
            self.import_error = None;
            self.pick_import();
        }
        if res.retry_tray {
            // 设置页「重试托盘图标」：丢掉当前句柄、清掉退避，立刻重建一次
            self.tray = None;
            self.tray_ready = false;
            self.tray_next_try = None;
            self.tray_check_at = None;
            self.tray_recheck_at = None;
            self.tray_attempts = 0;
            self.status = Some(crate::lang::l("正在重试托盘图标…").into());
        }
        if res.show_keyboard && !window::show_touch_keyboard() {
            self.status = Some(
                crate::lang::l("没能拉起屏幕键盘（tabtip/osk 都不可用），请用实体键盘输入").into(),
            );
        }
        if let Some(choice) = res.resolve {
            self.resolve_conflict(choice);
        }
        if res.cancel_import {
            self.cancel_import();
        }
        if res.dismiss_dialog {
            self.import_error = None;
            self.status = None;
        }
        if let Some(k) = res.toggle_select {
            if !self.selected.remove(&k) {
                self.selected.insert(k);
            }
        }
        if let Some(k) = res.toggle_expand {
            if !self.expanded.remove(&k) {
                self.expanded.insert(k);
            }
        }
        if res.select_all {
            for e in &self.lib.words {
                self.selected.insert(e.key());
            }
        }
        if res.clear_selection {
            self.selected.clear();
        }
        if res.show_selected {
            if self.selected.is_empty() {
                self.status = Some("先在词表里勾几个词，再点「立即展示」".into());
            } else {
                // 按词表顺序展示，保证每次结果一致
                let mut keys: Vec<String> = self
                    .sorted_indices()
                    .into_iter()
                    .map(|i| self.lib.words[i].key())
                    .filter(|k| self.selected.contains(k))
                    .collect();
                keys.truncate(control::MAX_FLOATS);
                let n = keys.len();
                self.cfg.shown = keys;
                config::save(&config::settings_path(), &self.cfg);
                self.screen = Screen::Manual; // 「立即展示」= 手动模式
                                              // 状态栏等下一帧 reconcile 之后再报：勾选数 ≠ 平铺放得下的张数
                self.pending_show = Some(n);
                // 重建窗（内容变了）
                self.floats.clear();
            }
        }
        if res.close_all {
            self.cfg.shown.clear();
            self.floats.clear();
            self.screen = Screen::Manual;
            config::save(&config::settings_path(), &self.cfg);
            self.status = Some(
                "已关闭全部卡片 · 恢复：底部「按今日展示」按钮，或托盘菜单「显示全部卡片」".into(),
            );
        }
        if res.back_to_today {
            self.screen = Screen::Auto;
            self.floats.clear();
            let (_, words, _) = schedule::today_counts(&self.lib, self.today, &self.sc);
            self.status = Some(crate::lang::tf(
                "已回到今日展示：今日生效 {n} 个",
                &[("n", &words)],
            ));
        }
        // 卡片页的两档内容来源（面板切「按今日展示 / 手动展示」）
        if let Some(auto) = res.set_screen_auto {
            self.floats.clear();
            if auto {
                self.screen = Screen::Auto;
                let (_, words, _) = schedule::today_counts(&self.lib, self.today, &self.sc);
                self.status = Some(crate::lang::tf(
                    "已切回按今日展示：今日生效 {n} 个词",
                    &[("n", &words)],
                ));
            } else {
                self.screen = Screen::Manual;
                self.status = Some(if self.cfg.shown.is_empty() {
                    crate::lang::l("已切到手动展示（还没勾词 —— 去「词表」勾几个词点「立即展示」）")
                        .into()
                } else {
                    crate::lang::tf(
                        "已切到手动展示：显示勾选的 {n} 个词",
                        &[("n", &self.cfg.shown.len())],
                    )
                });
            }
        }
        // 面板产生的一句反馈（如「设置已保存」）压过上面的状态行
        if let Some(s) = res.status_msg {
            self.status = Some(s);
        }
        if let Some((word, rng)) = res.toggle_off {
            self.toggle_strategy(&word, &rng);
        }
        if res.replay_anim {
            for (i, f) in self.floats.iter_mut().enumerate() {
                f.replay_anim_delayed(i as u64 * 200);
            }
        }
        if res.confirm_arm {
            if self.use_tray() {
                // 托盘模式：面板的 ✕ 首击 = 收进托盘（不进入退出确认）。
                // 第一次先弹出图标位置提示，避免 Win11 把它折叠进 `^` 后看起来像程序消失。
                if !self.cfg.tray_hint_seen {
                    self.tray_hint = true;
                    ctx.request_repaint();
                } else {
                    self.hide_panel(ctx);
                    self.status = Some(
                        crate::lang::l(
                            "已收进托盘（图标在右下角 ^ 折叠区；右键唤回，或再次启动 Lexideck）",
                        )
                        .into(),
                    );
                }
            } else {
                self.confirm_exit = true;
                self.confirm_at = Some(Instant::now());
            }
        }
        if res.minimize {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if res.changed {
            config::save(&config::settings_path(), &self.cfg);
        }
        if res.exit {
            self.quit_now(ctx);
        }
        if res.quit_now {
            self.quit_now(ctx);
        }
        // 设置页「关闭窗口时」两档：更新 + 存盘 + 反馈
        if let Some(a) = res.set_close_action {
            self.cfg.close_action = a;
            config::save(&config::settings_path(), &self.cfg);
            self.status = Some(match a {
                CloseAction::Tray => {
                    crate::lang::l("关闭窗口时：驻留托盘（点 ✕ 收进托盘；图标在右下角 ^ 折叠区）")
                        .into()
                }
                CloseAction::Exit => {
                    crate::lang::l("关闭窗口时：直接退出（5 秒内点两次 ✕ 才会退）").into()
                }
            });
        }
        // 设置页「开机自启动」：写注册表（开关显示以注册表为准，所以写完成败都照实反馈）
        if let Some(on) = res.set_autostart {
            let exe = autostart::current_exe();
            let done = if on {
                autostart::enable(&exe)
            } else {
                autostart::disable()
            };
            match done {
                Ok(()) => {
                    self.cfg.autostart = on;
                    config::save(&config::settings_path(), &self.cfg);
                    self.status = Some(if on {
                        crate::lang::tf("开机自启动已开启：{p}", &[("p", &exe.display())])
                    } else {
                        crate::lang::l("开机自启动已关闭（启动项已删掉）").into()
                    });
                }
                Err(e) => {
                    self.status = Some(crate::lang::tf(
                        "开机自启动没改成：{e}（开关位置显示的是注册表里的实际状态）",
                        &[("e", &e)],
                    ));
                }
            }
        }
    }

    /// 永久关闭 / 打开一条排期（词 + 日期段）。
    /// 状态文件读不懂时**拒绝写入**，绝不覆盖坏文件。
    fn toggle_strategy(&mut self, word: &str, rng: &deck::Range) {
        if !self.sc_ok {
            self.status = Some(
                crate::lang::l(
                    "状态文件读不懂，已拒绝写入（避免覆盖坏文件）；请先修好或删掉 状态.json",
                )
                .into(),
            );
            return;
        }
        let now_off = !self.sc.is_off(word, rng);
        self.sc.set_off(word, rng, now_off);
        match schedule::save_state(&self.sc_path, &self.sc) {
            Ok(()) => {
                self.status = Some(if now_off {
                    crate::lang::tf("已关闭「{word}」这条排期", &[("word", &word)])
                } else {
                    crate::lang::tf("已打开「{word}」这条排期", &[("word", &word)])
                });
                // 如果是 Auto，重建卡片（下一帧按新集合上屏）
                if self.screen == Screen::Auto {
                    self.floats.clear();
                }
            }
            Err(e) => {
                // 写盘失败就把内存里的改动退回去，别让两边不一致
                self.sc.set_off(word, rng, !now_off);
                self.status = Some(crate::lang::tf("保存状态失败：{e}", &[("e", &e)]));
            }
        }
    }

    // ── 导入 ──

    fn pick_import(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title(crate::lang::l("选择要导入的词表（.json）"))
            .add_filter(crate::lang::l("词表文件"), &["json"])
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| crate::lang::l("词表").into());
        match deck::load_file(&path) {
            Err(errs) => {
                self.import_error = Some((name, errs));
                self.status = Some(crate::lang::l("导入失败：文件格式不对，主库未改动").into());
            }
            Ok((incoming, _warns)) => {
                let sess = import::Session::new(name, incoming, &self.lib.words);
                let has = sess.has_conflict();
                self.import = Some(sess);
                if !has {
                    self.finish_import();
                }
            }
        }
    }

    fn resolve_conflict(&mut self, choice: ConflictChoice) {
        let Some(sess) = self.import.as_mut() else {
            return;
        };
        sess.resolve(choice.to_import());
        if self.import.as_ref().is_some_and(|s| !s.has_conflict()) {
            self.finish_import();
        }
    }

    /// 放弃本次导入（冲突弹窗的「取消导入」按钮 / ESC）：会话整个丢掉，主库完全不动。
    /// 导入在 `apply()` 之前从不碰主库（见 import.rs 文件头），所以取消是绝对安全的。
    fn cancel_import(&mut self) {
        if let Some(sess) = self.import.take() {
            self.status = Some(crate::lang::tf(
                "已取消导入「{f}」，主库未改动",
                &[("f", &sess.file)],
            ));
        }
    }

    fn finish_import(&mut self) {
        // 先做「能不能写」的检查，**不要先 take**：中止时把用户已做的选择留在会话里，
        // 修好文件后还能继续（旧实现先 take 再判，中止即丢失全部选择）。
        let Some(sess) = self.import.as_ref() else {
            return;
        };
        let file = sess.file.clone();
        // 主库读不懂时绝不写盘：否则等于拿空库把坏文件覆盖掉，原始内容全丢
        if self.lib_corrupt {
            self.status = Some(crate::lang::l(
                "导入已中止：主库文件现在读不懂，先修好或删掉 lexideck.json 再来（本次选择已保留）",
            )
            .into());
            return;
        }
        // 主库文件当前不在（被删/被隔离/原子保存间隙）：同样绝不写盘
        if self.lib_missing {
            self.status = Some(
                crate::lang::l(
                    "导入已中止：主库文件当前不在，已拒绝写入（本次选择已保留，文件回来后重试）",
                )
                .into(),
            );
            return;
        }
        // 冲突弹窗停留期间主库被外部改过 → 放弃本次，免得基于旧内容算重复词
        if library::mtime(&self.lib_path) != self.lib_mtime {
            self.import = None;
            self.reload_library();
            self.status =
                Some(crate::lang::l("导入已中止：这期间主库被外部改过，请再导入一次").into());
            return;
        }
        let (next, summary) = match self.import.take() {
            Some(sess) => sess.apply(&self.lib),
            None => return,
        };
        match library::save(&self.lib_path, &next) {
            Ok(()) => {
                self.lib = next;
                self.lib_rev = self.lib_rev.wrapping_add(1);
                self.lib_mtime = library::mtime(&self.lib_path);
                self.prune_selection();
                self.prune_state();
                // 被替换的词如果正在屏上，卡片要立刻按新内容重排
                for f in &mut self.floats {
                    f.invalidate_plan();
                }
                self.status = Some(import::Session::summary_line(&file, &summary));
            }
            Err(e) => {
                self.status = Some(crate::lang::tf(
                    "导入失败：写入主库出错（{e}），主库未改动",
                    &[("e", &e)],
                ));
            }
        }
    }

    fn conflict_view(&self) -> Option<(usize, usize, String, String, String)> {
        let sess = self.import.as_ref()?;
        let (old, new, idx, total) = sess.current()?;
        // 用 preview() 而不是 summary()：后者只给计数，两条例义条数相同时两行会一模一样，
        // 用户没法判断该不该替换（评审记录的可用性问题）
        Some((idx, total, new.word.clone(), old.preview(), new.preview()))
    }
}

impl eframe::App for LexideckApp {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        // 全透明清屏：悬浮窗需要真透明 —— 闪烁段整窗只有色块，色块半透明时背后透出桌面。
        [0.0, 0.0, 0.0, 0.0]
    }

    /// 平台/状态逻辑：每帧、以及**窗口最小化/不可见时**都会调用（eframe 0.36 的
    /// `App::logic` 语义：隐藏时只跑 logic、不跑 ui）。
    ///
    /// 所有「不依赖绘制」的每帧工作都必须在这里：托盘事件轮询、关闭拦截、单实例唤回、
    /// 退出二次确认过期。旧实现把它们全放在 `ui()` 里，于是最小化之后：
    /// 托盘点击无响应、任务栏关窗口直接退出进程（实测必现）。
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if ctx.viewport_id() != egui::ViewportId::ROOT {
            return;
        }
        self.panel_hwnd = panel_hwnd(frame);
        // 语言先同步（ui 里也会设一次，但 logic 可能先于 ui 跑：托盘 tooltip 是创建时
        // 定稿的，必须保证创建那一刻语言已经正确）。
        crate::lang::set(crate::lang::Lang::parse(&self.cfg.lang));
        // 「可见」= 没被收进托盘，并且当前没最小化。**每帧按事实推导**，不要手工长期缓存：
        // 最小化后用户从任务栏恢复窗口时，没有任何回调可以告诉我们——只有这一句能纠回来
        // （旧写法只在 show_panel 里置回 true，于是恢复后面板一直算「不可见」：位置不再存盘、
        // 卡片按旧屏尺寸排版、下一次托盘点击还会把窗口瞬移到旧位置）。
        self.panel_visible = !self.parked && !Self::minimized(ctx);

        self.tray_tick(ctx, frame);
        // 语言切换后同步托盘 tooltip（tooltip 只在创建时设置一次）
        let lang_now = crate::lang::Lang::parse(&self.cfg.lang);
        if let Some(t) = &self.tray {
            if self.tray_lang != Some(lang_now) {
                t.set_tooltip(crate::lang::l("Lexideck — 词卡看板控制面板"));
                self.tray_lang = Some(lang_now);
            }
        }

        // P3c 单实例：别人又启动了一次（第二次双击 exe）→ 敲门线程已置标记，
        // 这里把面板（哪怕最小化/藏在托盘里）唤回前台。
        if single::take_wake() {
            // 面板本来就在屏幕上时**不要**走 show_panel：那会把老师拖到的位置
            // 挪回默认左下角（show_panel 会无条件重设 OuterPosition）。
            if !self.panel_visible || Self::minimized(ctx) {
                self.show_panel(ctx);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            self.status = Some(crate::lang::l("Lexideck 已经在跑：把面板唤到了前台").into());
        }

        self.intercept_close(ctx);
        self.expire_confirm();

        // 隐藏/最小化时 eframe 只跑 logic：这里补一个节拍，让托盘自检/重试、
        // 退出确认过期这类后台任务继续推进（2s 一次，开销可忽略）。
        //（「按天换批」仍在 ui() 里做：面板可见/停靠时 ui 正常跑，最小化时窗口本来就
        // 不画，等恢复窗口后的第一帧再换批即可。）
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 只有根 viewport 是"控制面板"
        if ctx.viewport_id() != egui::ViewportId::ROOT {
            return;
        }
        let _ = frame;
        fps_tick(&ctx, "root");
        // 界面语言跟着设置走（每帧同步一次；设置页切换后下一帧生效）
        crate::lang::set(crate::lang::Lang::parse(&self.cfg.lang));

        self.place_once(&ctx);
        // ESC = 取消导入（弹窗遮罩挡住了面板自己的 ✕，键盘是第二条出口）。
        // 必须趁早：后面会大量借用 self（词表行缓存等），改 self.import 得在这里。
        if self.import.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cancel_import();
        }
        self.poll_library();
        // 跨日换批：日期一变，Auto 模式把卡片清空，下一帧按新的一天重建（带入场动画）
        let now_day = schedule::today();
        if now_day != self.today {
            self.today = now_day;
            if self.screen == Screen::Auto {
                self.floats.clear();
            }
            let (_, words, _) = schedule::today_counts(&self.lib, self.today, &self.sc);
            self.status = Some(crate::lang::tf(
                "日期变了：今日生效 {n} 个",
                &[("n", &words)],
            ));
        }
        self.persist_geometry(&ctx);

        let kind = ThemeKind::parse(&self.cfg.theme);
        let th = theme::get(kind);
        control::sync_appearance(&ctx, kind, self.cfg.corner_style);

        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, control::canvas_bg(kind));

        self.reconcile_floats(&ctx, &th);
        if let Some(n) = self.pending_show.take() {
            // 「立即展示」的收尾：等 reconcile 之后报真实上屏张数
            // （勾选 20 个只放得下 16 张时，报的 N 要和平铺结果、和「卡片」页统计一致）
            let fit = self.floats.len();
            self.status = Some(crate::lang::tf(
                "已让 {n} 个词上屏（本次放得下 {fit} 张；放不下的排在后面，见「卡片」页）",
                &[("n", &n), ("fit", &fit)],
            ));
        }
        // 冲突弹窗的第二条出口：ESC = 取消导入（已在上面处理过，这里不再重复）
        self.draw_floats(&ctx, &th);
        self.draw_menu(&ctx, &th);

        // 词表行：只在指纹变化（词库版本/搜索/筛选/选择/展开）时重建
        let fp = self.word_rows_fp();
        if self
            .word_rows_cache
            .as_ref()
            .map(|(f, _)| f != &fp)
            .unwrap_or(true)
        {
            let rows = self.build_word_rows();
            self.word_rows_cache = Some((fp, rows));
        }
        let rows: &[WordRow] = match &self.word_rows_cache {
            Some((_, rows)) => rows,
            None => &[],
        };
        let card_rows = self.build_card_rows();
        let plan_rows = self.build_plan_rows();
        let preview = self.build_preview(&card_rows);
        let today_label = format!(
            "{:04}-{:02}-{:02}",
            self.today.0, self.today.1, self.today.2
        );
        let conflict = crate::qa::conflict_from_env().or_else(|| self.conflict_view());
        let errors: Vec<String> = self
            .import_error
            .as_ref()
            .map(|(_, e)| e.clone())
            .unwrap_or_default();
        let (file,) = self
            .import_error
            .as_ref()
            .map(|(f, _)| (f.clone(),))
            .unwrap_or_else(|| {
                self.import
                    .as_ref()
                    .map(|s| (s.file.clone(),))
                    .unwrap_or_default()
            });
        let session_file = self
            .import
            .as_ref()
            .map(|s| s.file.clone())
            .unwrap_or_default();

        let import_ctx = ImportCtx {
            file: if !file.is_empty() {
                &file
            } else {
                &session_file
            },
            errors: &errors,
            conflict: conflict
                .as_ref()
                .map(|(i, n, w, o, nw)| (*i, *n, w.as_str(), o.as_str(), nw.as_str())),
            done: self.status.as_deref(),
        };
        // 验收专用：仅在显式设置 LEXIDECK_QA_NAV_AT 时，在指定帧切页以捕捉真实动画中间帧。
        // 该模式同时把 egui 时间固定为 60fps 的帧时，保证不同进程/机器抓到的中间帧可比。
        if let Some((at, page)) = crate::qa::nav_at_from_env() {
            if crate::qa::hidden() {
                let fixed_time = self.qa_frame as f64 / 60.0;
                ui.ctx().input_mut(|i| i.time = fixed_time);
            }
            if self.qa_frame == at {
                self.panel.tab = page;
            }
        }
        let cx = control::Ctx {
            lib_label: library::LIB_NAME,
            total_entries: self.lib.words.len(),
            selected: self.selected.len(),
            display_items: self.lib.display_time.len(),
            card_rows: &card_rows,
            plan_rows: &plan_rows,
            effective: schedule::today_counts(&self.lib, self.today, &self.sc).1,
            shown: self.floats.len(),
            screen_auto: self.screen == Screen::Auto,
            today: &today_label,
            status: self.status.as_deref().unwrap_or(""),
            warns: &self.warns,
            import: &import_ctx,
            confirm_exit: self.confirm_exit,
            // 首次自检还没跑完（托盘刚建、外壳可能慢半拍）时按「就绪」显示设置页：
            // 这半秒里报「托盘不可用」会吓人，真正的失败会在自检里落定。
            tray_ready: self.tray_ready || self.tray_check_at.is_some(),
            tray_hint: self.tray_hint || crate::qa::tray_hint_from_env(),
            preview: preview.as_ref(),
        };
        let res = control::draw(ui, &mut self.cfg, &mut self.panel, &cx, rows);
        self.handle_control(&ctx, res);

        // 面板自己不必全速重绘：卡片动画是由各自的浮窗视口用 request_repaint_of
        // 驱动的（见 draw_floats）。这里如果写成「有卡片在动画就 ctx.request_repaint()」，
        // 会把每帧绘制很重的面板一起拉进全速渲染，反而把卡片入场动画的帧率拖下来
        // —— 表现就是「动画卡卡的」。
        //
        // 空闲节奏：2026-12 起不再有 1Hz 托盘心跳线程（托盘事件改成事件唤醒，
        // 点图标立刻出帧）。这里留一个 2s 慢速节拍，保证「跨日换批 / 外部文件变化 /
        // 托盘自检重试」这类非交互刷新不会没人管；空闲约 0.5fps，实测停靠 8–10 秒
        // CPU 增量 0.02–0.11s（约 0.2–1.4% 单核，随帧对齐波动），旧实现 1Hz 心跳约 2.3%。
        ctx.request_repaint_after(Duration::from_millis(2000));

        self.qa_frame = self.qa_frame.wrapping_add(1);
        if let Some(shot) = self.qa_shot.as_ref() {
            if self.qa_frame >= shot.after_frame {
                let path = shot.path.clone();
                ctx.request_screenshot(move |img| {
                    let ok = crate::qa::save_png(&path, &img);
                    crate::qa::print_and_exit(ok, &path);
                });
                self.qa_shot = None;
                ctx.request_repaint();
            } else {
                ctx.request_repaint();
            }
        }
    }
}

// ── 帧率探针（诊断用） ──

/// 打开 Windows 的「任务栏」设置页。
///
/// 用在哪：Windows 11 默认把新托盘图标收进右下角的 `^` 折叠区，**应用自己抢不到常驻位**
/// （只能由用户在设置里打开）—— 面板里给一个直达入口，省得用户找不到唤回面板的图标。
/// 目标页是「设置 → 个性化 → 任务栏」，里面就有「其他系统托盘图标」。
fn open_taskbar_settings() {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:taskbar"])
        .spawn();
}

/// 把本进程的工作集还给系统（EmptyWorkingSet）。
/// 用在「收进托盘」之后：页都闲着，留着白占内存；再唤出时缺页换回来，无感。
/// 实测一个 132MB 工作集的实例调用后掉到 ~9MB，且之后照常出帧不反弹。
fn trim_working_set() {
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        EmptyWorkingSet(GetCurrentProcess());
    }
}

/// 面板窗口句柄（托盘唤醒要用，见 tray.rs 文件头）。拿不到就回 0 ——
/// 只是少一道唤醒保险，其它功能不受影响。
fn panel_hwnd(frame: &eframe::Frame) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

/// 设了 `LEXIDECK_FPS_LOG=<文件>` 时，把每帧间隔按来源追加进该文件，每行 `来源 毫秒`：
///   `root` = 控制面板那一趟；`card` = 某个悬浮窗的那一趟。
/// 用途：判断「卡片动画卡」是被谁拖慢的 —— 面板太慢 / 浮窗自己太慢 / 根本没人驱动重绘。
/// 只在设了环境变量时才工作，平时零开销。
fn fps_tick(ctx: &egui::Context, tag: &str) {
    let Ok(path) = std::env::var("LEXIDECK_FPS_LOG") else {
        return;
    };
    let id = egui::Id::new(("lexideck-fps-probe", tag));
    let out = ctx.data_mut(|d| {
        let p: &mut FpsProbe = d.get_temp_mut_or_insert_with(id, FpsProbe::default);
        let now = std::time::Instant::now();
        let dt = p.last.map(|l| now.duration_since(l).as_secs_f32() * 1000.0);
        p.last = Some(now);
        let dt = dt?;
        p.buf.push_str(&format!("{tag} {dt:.1}\n"));
        // 攒够一把或「这一帧明显空了」就落盘，保证动画结束后的尾帧也能及时看到
        if p.buf.len() < 512 && dt < 100.0 {
            return None;
        }
        Some(std::mem::take(&mut p.buf))
    });
    if let Some(s) = out {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(s.as_bytes());
        }
    }
}

#[derive(Default, Clone)]
struct FpsProbe {
    last: Option<std::time::Instant>,
    buf: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 托盘自检判定：确认即停；没确认时给足 TRAY_CHECK_MAX 次机会才判失败
    #[test]
    fn tray_check_again_until_confirm_or_give_up() {
        assert!(!LexideckApp::tray_check_again(true, 1), "确认了就别再查");
        assert!(LexideckApp::tray_check_again(false, 1), "没确认但还有机会");
        assert!(LexideckApp::tray_check_again(
            false,
            LexideckApp::TRAY_CHECK_MAX - 1
        ));
        assert!(
            !LexideckApp::tray_check_again(false, LexideckApp::TRAY_CHECK_MAX),
            "查够次数就判失败（不能无限查）"
        );
    }

    /// 托盘创建失败后的重试节奏：前 5 次每 2 秒，之后每分钟补一次
    #[test]
    fn tray_retry_gap_escalates() {
        use std::time::Duration;
        assert_eq!(LexideckApp::tray_retry_gap(0), Duration::from_secs(2));
        assert_eq!(LexideckApp::tray_retry_gap(4), Duration::from_secs(2));
        assert_eq!(LexideckApp::tray_retry_gap(5), Duration::from_secs(60));
        assert_eq!(LexideckApp::tray_retry_gap(99), Duration::from_secs(60));
    }

    /// 单张比屏幕还高的卡：按顺序截断，绝不硬塞到屏幕上
    #[test]
    fn oversized_card_is_truncated() {
        let monitor = egui::vec2(1920.0, 1080.0);
        let sizes = vec![egui::vec2(640.0, 2000.0), egui::vec2(640.0, 200.0)];
        let (pos, fit) = LexideckApp::layout_cards(&sizes, monitor, 1.0);
        assert_eq!(fit, 0);
        assert!(pos.is_empty());
    }

    /// 一列排满后向左开新列
    #[test]
    fn cards_fill_right_column_then_go_left() {
        let monitor = egui::vec2(1920.0, 1080.0);
        let sizes = vec![egui::vec2(640.0, 480.0); 3];
        let (pos, fit) = LexideckApp::layout_cards(&sizes, monitor, 1.0);
        assert_eq!(fit, 3);
        assert_eq!(pos[0].x, pos[1].x);
        assert!(pos[2].x < pos[1].x, "第一列排满后应向左开第二列");
    }
}
