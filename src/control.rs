//! Lexideck 控制面板 · CONTROL DECK（实装版）
//!
//! 这是真实应用的面板：读取主库摘要、修改真实设置、产生明确意图交给 `app` 执行。
//! 界面由 eframe/egui 0.38.1 + shadcn-egui 0.10.1 驱动，外观融合两版用户认可的方向：
//!   · LATTICE：浅色呼吸感、圆角卡片、触控友好的组件节奏；
//!   · COMMAND DECK：描边轨道、编号模块、制图网格、等宽微标签与严谨的信息层级。
//!
//! 文件结构：
//!   `appearance`  四套色板（含莱茵生命）、shadcn 主题、字体、圆角/直角几何
//!   `kit`         自绘小工具
//!   `shell`       左侧轨道、顶栏、底栏、页头、拖拽与窗口按钮
//!   `words` / `cards` / `plans` / `settings`   四页
//!   `dialogs`     导入错误与冲突弹窗
//!   `tests`       纯逻辑 + 无头事件级 UI 回归

mod appearance;
mod cards;
mod dialogs;
mod kit;
mod motion;
mod plans;
mod settings;
mod shell;
#[cfg(test)]
mod tests;
mod words;

use std::collections::HashSet;

use eframe::egui;

use crate::autostart;
use crate::config::{CloseAction, Config, CornerStyle};
use crate::deck::{self, Range};
use crate::schedule::RangeState;
use crate::theme::ThemeKind;

/// 悬浮窗数量上限（防御性封顶；实际上限由屏幕能放几张决定）。
pub const MAX_FLOATS: usize = 40;

/// 控制面板背景（app 在首帧安装完整主题前也要先填一块不透明的底色）。
pub fn canvas_bg(kind: ThemeKind) -> egui::Color32 {
    appearance::canvas_bg(kind)
}

/// 安装或同步控制面板外观。app 在构造时与每帧绘制前调用；重复调用是幂等的。
pub fn sync_appearance(ctx: &egui::Context, kind: ThemeKind, corners: CornerStyle) {
    appearance::sync(ctx, kind, corners);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Words,
    Cards,
    Plans,
    Settings,
}

impl Default for PanelTab {
    fn default() -> Self {
        PanelTab::Words
    }
}

impl PanelTab {
    pub fn index(self) -> usize {
        match self {
            PanelTab::Words => 0,
            PanelTab::Cards => 1,
            PanelTab::Plans => 2,
            PanelTab::Settings => 3,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PanelTab::Words => "VOCABULARY",
            PanelTab::Cards => "CARD STUDIO",
            PanelTab::Plans => "SCHEDULE",
            PanelTab::Settings => "SETTINGS",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PanelTab::Words => crate::lang::l("词表"),
            PanelTab::Cards => crate::lang::l("卡片"),
            PanelTab::Plans => crate::lang::l("排期"),
            PanelTab::Settings => crate::lang::l("设置"),
        }
    }
}

/// 词表筛选。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WordFilter {
    All,
    Unselected,
    Selected,
}

/// 面板自己的瞬时状态（不写盘；保存的是 `cfg`）。
pub struct PanelState {
    pub tab: PanelTab,
    pub search: String,
    pub filter: WordFilter,
    /// 排期页里展开看明细的那几条（键 = `plan_key`）
    pub plans_open: HashSet<String>,
    /// 排期页「已经结束」那段是否展开（默认收起）
    pub past_open: bool,
    /// 设置页「开机自启动」的现状（`None` = 还没查过 / 该重查）。
    /// 状态以注册表为准，所以离开设置页就丢缓存，下一帧现读。
    pub autostart: Option<autostart::State>,
    /// 标题栏拖拽的跨帧起点：(窗口外沿, 指针屏幕位置)；None = 这一帧没在拖。
    pub drag_from: Option<(egui::Pos2, egui::Pos2)>,
    /// 本次拖拽是否触摸发起（触摸走手动移动，见 window::drag_target）。
    pub drag_by_touch: bool,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            tab: PanelTab::default(),
            search: String::new(),
            filter: WordFilter::All,
            plans_open: HashSet::new(),
            past_open: false,
            autostart: None,
            drag_from: None,
            drag_by_touch: false,
        }
    }
}

/// 排期行的稳定键（词 + 日期段）。
pub fn plan_key(word: &str, r: &Range) -> String {
    format!(
        "{}\u{1}{}\u{1}{}",
        word.trim().to_lowercase(),
        r.from.trim(),
        r.to.trim()
    )
}

/// 冲突弹窗的处理方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoice {
    Skip,
    Replace,
    SkipAll,
    ReplaceAll,
}

impl ConflictChoice {
    pub fn to_import(self) -> crate::import::Choice {
        match self {
            ConflictChoice::Skip => crate::import::Choice::Skip,
            ConflictChoice::Replace => crate::import::Choice::Replace,
            ConflictChoice::SkipAll => crate::import::Choice::SkipAll,
            ConflictChoice::ReplaceAll => crate::import::Choice::ReplaceAll,
        }
    }
}

/// 首次收进托盘前「先确认图标位置」弹窗的三个出口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayHintAction {
    /// 已经明白图标在哪：记住提示，立即收进托盘
    Hide,
    /// 打开 Windows 的「任务栏」设置页（弹窗保留，方便回来后再收进托盘）
    OpenSettings,
    /// 暂不隐藏，面板继续显示
    Dismiss,
}

/// 面板产生的一句反馈，交给 app 显示在底栏。
#[derive(Default)]
pub struct ControlResult {
    pub changed: bool,       // cfg 有改动 → 存盘
    pub style_changed: bool, // 层级或穿透变了 → 给所有浮窗重发 WindowLevel / MousePassthrough
    pub reload: bool,        // 重新读取主库
    pub pick_import: bool,   // 打开导入对话框
    pub show_selected: bool,
    pub close_all: bool,
    /// 打开 Windows 的「任务栏」设置页
    pub open_taskbar_settings: bool,
    /// 回到「按今日展示」
    pub back_to_today: bool,
    /// 永久关闭 / 打开一条排期（词 + 日期段）
    pub toggle_off: Option<(String, Range)>,
    /// 屏幕内容来源：Some(true) = 按今日展示，Some(false) = 手动展示
    pub set_screen_auto: Option<bool>,
    /// 关闭窗口时的档位：由 app 更新 cfg + 存盘 + 反馈
    pub set_close_action: Option<CloseAction>,
    /// 开机自启动：真假由 app 去读写注册表决定成败
    pub set_autostart: Option<bool>,
    /// 设置页「退出 Lexideck」按钮
    pub quit_now: bool,
    pub status_msg: Option<String>,
    pub replay_anim: bool,
    pub select_all: bool,
    pub clear_selection: bool,
    pub toggle_select: Option<String>,
    pub toggle_expand: Option<String>,
    pub resolve: Option<ConflictChoice>,
    pub dismiss_dialog: bool,
    pub cancel_import: bool,
    pub retry_tray: bool,
    /// 首次收进托盘提示里的选择（None = 这一帧没点弹窗按钮）
    pub tray_hint_action: Option<TrayHintAction>,
    pub show_keyboard: bool,
    pub exit: bool,
    pub confirm_arm: bool,
    pub minimize: bool,
}

/// 词表列表里的一行（由 app 组装好，面板只画）。
pub struct WordRow {
    pub key: String,
    pub word: String,
    pub meaning: String,
    /// 展开后显示的明细：(区块名, 内容)
    pub details: Vec<(String, String)>,
    /// 被关闭默认展示的区块名
    pub hidden: Vec<String>,
    pub selected: bool,
    pub expanded: bool,
}

/// 卡片列表里的一行。
pub struct CardRow {
    pub word: String,
    /// 这张卡的日期段（自动模式下有；手动展示为空）
    pub range_label: String,
    /// 来源文件（没有就写"手动展示"）
    pub source: String,
    /// 这张卡额外隐藏的区块（排期内隐藏 ∪ 词条自己的 hide）
    pub hide: Vec<String>,
}

/// 排期（展示时间）列表里的一行。
pub struct PlanRow {
    pub word: String,
    /// 原始日期段（开关回传要用它）
    pub range: Range,
    /// 今天落在段内 / 还没开始 / 已经结束
    pub state: RangeState,
    /// 被永久关闭（状态.json 里记着）
    pub off: bool,
    /// 来自哪份导入文件（只作展示）
    pub source: String,
    /// 这段排期里额外隐藏的区块名
    pub hide: Vec<String>,
    /// 展开看明细
    pub expanded: bool,
    /// 一句话状态（"今天生效" / "还有 3 天开始" / "已结束"）
    pub why: String,
}

impl PlanRow {
    pub fn key(&self) -> String {
        plan_key(&self.word, &self.range)
    }
}

/// 导入过程中的状态（冲突弹窗 / 结果）。
pub struct ImportCtx<'a> {
    pub file: &'a str,
    /// 格式错误（有错就整份拒绝）
    pub errors: &'a [String],
    /// 冲突：当前第几个 / 共几个 + 两边摘要
    pub conflict: Option<(usize, usize, &'a str, &'a str, &'a str)>,
    /// 一次性结果说明
    pub done: Option<&'a str>,
}

/// 卡片页的实时预览内容：来自当前真正上屏的第一张卡，而不是演示数据。
#[derive(Clone, Debug, Default)]
pub struct PreviewCard {
    pub word: String,
    pub senses: Vec<(String, String)>,
    pub forms: Option<String>,
    pub derivations: Vec<(String, String)>,
    pub phrases: Vec<(String, String)>,
    pub sentences: Vec<(String, String)>,
    pub note: String,
    /// 生效的隐藏区块（词条自身 hide ∪ 排期 hide）
    pub hide: Vec<String>,
    pub range_label: String,
    pub source: String,
}

impl PreviewCard {
    /// 从真实词条生成预览模型；内容与浮窗的六个可隐藏区块保持同一口径。
    pub fn from_entry(
        entry: &deck::Entry,
        hide: &[String],
        range_label: &str,
        source: &str,
    ) -> Self {
        let senses = entry
            .senses
            .iter()
            .map(|s| (s.pos.trim().to_string(), s.meaning.trim().to_string()))
            .filter(|(_, m)| !m.is_empty())
            .collect();
        let derivations: Vec<(String, String)> = entry
            .derivations
            .iter()
            .filter_map(|d| {
                let word = d.word.trim();
                if word.is_empty() {
                    return None;
                }
                let meaning = d
                    .senses
                    .iter()
                    .map(|s| {
                        let pos = s.pos.trim();
                        let m = s.meaning.trim();
                        if pos.is_empty() {
                            m.to_string()
                        } else {
                            format!("{pos} {m}")
                        }
                    })
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("；");
                Some((word.to_string(), meaning))
            })
            .collect();
        let phrases = entry
            .phrases
            .iter()
            .filter(|p| !p.text.trim().is_empty())
            .map(|p| (p.text.trim().to_string(), p.meaning.trim().to_string()))
            .collect();
        let sentences = entry
            .sentences
            .iter()
            .filter(|s| !s.en.trim().is_empty())
            .map(|s| (s.en.trim().to_string(), s.zh.trim().to_string()))
            .collect();
        Self {
            word: entry.word.trim().to_string(),
            senses,
            forms: entry.forms_line(),
            derivations,
            phrases,
            sentences,
            note: entry.note.trim().to_string(),
            hide: hide.to_vec(),
            range_label: range_label.to_string(),
            source: source.to_string(),
        }
    }

    pub fn is_hidden(&self, key: &str) -> bool {
        self.hide.iter().any(|h| h == key)
    }

    fn section_present(&self, key: &str) -> bool {
        match key {
            "senses" => !self.senses.is_empty(),
            "forms" => self.forms.is_some(),
            "derivations" => !self.derivations.is_empty(),
            "phrases" => !self.phrases.is_empty(),
            "sentences" => !self.sentences.is_empty(),
            "note" => !self.note.is_empty(),
            _ => false,
        }
    }

    /// 有内容且未被隐藏的区块数。
    pub fn visible_sections(&self) -> usize {
        [
            "senses",
            "forms",
            "derivations",
            "phrases",
            "sentences",
            "note",
        ]
        .into_iter()
        .filter(|k| self.section_present(k) && !self.is_hidden(k))
        .count()
    }

    /// 有内容（不考虑隐藏）的区块数，作为 "x / n 区块" 的分母。
    pub fn present_sections(&self) -> usize {
        [
            "senses",
            "forms",
            "derivations",
            "phrases",
            "sentences",
            "note",
        ]
        .into_iter()
        .filter(|k| self.section_present(k))
        .count()
    }
}

pub struct Ctx<'a> {
    /// 主库文件名
    pub lib_label: &'a str,
    pub total_entries: usize,
    pub selected: usize,
    pub display_items: usize,
    pub card_rows: &'a [CardRow],
    pub plan_rows: &'a [PlanRow],
    /// 生效 / 已显示
    pub effective: usize,
    pub shown: usize,
    /// 屏幕内容来源：true = 按今日展示（自动）
    pub screen_auto: bool,
    /// 今天（YYYY-MM-DD）
    pub today: &'a str,
    /// 最近一次操作的反馈（空串 = 显示默认状态行）
    pub status: &'a str,
    /// 解析与校验
    pub warns: &'a [String],
    pub import: &'a ImportCtx<'a>,
    pub confirm_exit: bool,
    /// 托盘图标当前是否确认可用
    pub tray_ready: bool,
    /// 是否显示「首次收进托盘前，先确认图标位置」弹窗（由 app 的关闭拦截置位）
    pub tray_hint: bool,
    /// 当前第一张上屏卡片的真实预览（没有卡片时为 None）
    pub preview: Option<&'a PreviewCard>,
}

/// 面板绘制入口：真实状态进，明确意图出。
pub fn draw(
    ui: &mut egui::Ui,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    rows: &[WordRow],
) -> ControlResult {
    // 面板自己保证文案语言与配置同步：无论设置由哪里改动，下一帧都立即生效。
    crate::lang::set(crate::lang::Lang::parse(&cfg.lang));
    let kind = ThemeKind::parse(&cfg.theme);
    let corners_before = cfg.corner_style;
    appearance::sync(ui.ctx(), kind, cfg.corner_style);
    appearance::set_current(kind, cfg.corner_style);
    let mut r = ControlResult::default();
    // 离开设置页就丢掉「开机自启动」缓存：下次进设置页现读一次注册表。
    if panel.tab != PanelTab::Settings {
        panel.autostart = None;
    }
    shell::draw(ui, cfg, panel, cx, rows, &mut r);
    dialogs::draw(ui, cx, &mut r);
    // 如果这一帧点击了主题/轮廓，当前帧用旧色画完，下一帧立即整体重装。
    let next_kind = ThemeKind::parse(&cfg.theme);
    if next_kind != kind || cfg.corner_style != corners_before {
        ui.ctx().request_repaint();
    }
    r
}

/// 排期三段计数：今日生效（未关）/ 被永久关闭 / 未来排期。
pub(crate) fn plan_counts(rows: &[PlanRow]) -> (usize, usize, usize) {
    let mut now = 0usize;
    let mut off = 0usize;
    let mut future = 0usize;
    for row in rows {
        if row.off {
            off += 1;
        }
        match row.state {
            RangeState::Active if !row.off => now += 1,
            RangeState::Future => future += 1,
            _ => {}
        }
    }
    (now, off, future)
}
