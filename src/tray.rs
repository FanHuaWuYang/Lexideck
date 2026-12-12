//! 系统托盘（P3a；2026-12 重构）：图标 + 事件唤醒 + 自检 + 看门狗。
//!
//! 三条硬约束（设计 §6.4 / §8 已核对）：
//!   ① 图标必须在**主线程、事件循环跑起来之后**创建（win32 消息循环要求），
//!      所以不在 `LexideckApp::new` 里建，而是等 `logic()`/`ui()` 第一帧懒创建；
//!   ② `TrayIcon` 句柄必须**长期持有**（随最后一个实例 drop 就从托盘消失），
//!      由调用方存进自己的结构体字段；
//!   ③ 事件**不再靠每帧轮询**：安装 crate 自带的事件处理器（`set_event_handler`），
//!      事件一到就 `Context::request_repaint()`——点图标立刻出帧，而不是等下一次心跳。
//!
//! # 为什么旧实现慢（2026-12 评审结论）
//!
//! 旧实现：不挂 handler，每帧在 `ui()` 里 drain crate 的全局 channel。于是「事件到达」
//! 没有任何东西去唤醒 winit 事件循环，只能靠一个 1Hz 心跳线程 `request_repaint` 兜着——
//! 用户点图标后要等 **0–1 秒**才落地（实测 576/630ms），表现为「点了没反应 / 要点两次」；
//! 而且心跳每拍都把面板+卡片全量重绘一遍，空闲 CPU 约 2.3%。
//!
//! 现在：`set_event_handler` 在 crate 的窗口过程里被同步调用（主线程），
//! 处理器只做两件极轻的事：把事件塞进进程内队列 + `request_repaint()`。
//! crate 文档明确建议这种用法（`tray-icon-0.26.0/src/lib.rs:97-102`），
//! 而且 handler 与 channel 是**互斥**的（同一文件 872-898 行）——旧代码「自挂 handler
//! 会偶发丢事件」的真实原因多半是「设了 handler 还在轮询 channel，channel 永远为空」。
//!
//! # 自检（`verify`）为什么不用旧那套 uID 扫描
//!
//! `TrayIconBuilder::build()` 返回 `Ok` 只说明 crate 建宿主窗口成功——crate 把
//! `Shell_NotifyIcon(NIM_ADD)` 的 BOOL 直接丢掉了（`tray-icon-0.26.0/src/platform_impl/
//! windows/mod.rs:164-167`），所以图标是否真的登记进通知区必须回问外壳。
//! 旧实现自己 `EnumWindows` 找 `tray_icon_app` 窗口、再扫 uID 0..=32——问题是 crate 的
//! uID 是**进程内递增计数器**，而且**每建一个图标会消耗两次**（`TrayIconBuilder::new()`
//! 里的 `TrayIconId::new_unique()` 一次、Windows 后端的 `internal_id` 一次，见
//! `counter.rs:10-16`、`lib.rs:308-312`、`platform_impl/windows/mod.rs:97`），所以首个图标
//! uID=2、之后每次重建 +2。旧实现自检失败就重建，**第 17 次创建起 uID=34 超出 0..=32
//! 扫描范围**，`verify()` 会**永久失灵**（即使环境已恢复）；而且扫描是 33 次跨进程同步调用。
//! 现在直接用 crate 公开的 `TrayIcon::rect()`（`lib.rs:700-707`）：一次调用、带正确身份。
//!
//! 注意：`rect()` 成功只代表「外壳登记了这个图标」，**不代表用户看得见**——
//! Windows 11 会把新图标收进 `^` 折叠区，此时 `rect()` 返回的是折叠按钮附近的矩形
//! （实测）。所以状态文案写「已注册」，不承诺「常驻/可见」。
//!
//! # 看门狗（为什么还留一个 2s 线程）
//!
//! 历史实测：系统文件对话框等模态路径返回后，winit 主循环会「睡死」——消息泵还在转、
//! 但一帧都不跑，posted 的普通消息（包括 `request_repaint`）都不派发，只有一条
//! **真实鼠标消息**能叫醒它（winit 自己对系统菜单冻结用的也是这招）。
//! 这里保留一个极轻的看门狗：每 2s 读一次「最近一帧」的单调时间戳，超过 6s 没帧才补发
//! 一条 `WM_MOUSEMOVE`；空闲时只是读原子变量，不重绘、不上报。坐标钳在 16 位有符号
//! 范围内（旧实现在面板停靠 -32000 时按客户区分量打包，坐标溢出成垃圾值）。
//!
//! 图标逐字节画（雾青圆角方块 + 白色「L」，和面板顶栏标记同源），不引图片素材；
//! 尺寸按系统 `SM_CXSMICON` 生成（100% DPI = 16px），圆角与笔画都做 4×4 超采样抗锯齿。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, PostMessageW, SM_CXSMICON, WM_MOUSEMOVE,
};

/// 托盘产生的意图；app 每帧收干后执行。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayAction {
    /// 图标左键单击 / 菜单「显示 / 隐藏面板」：切换面板可见性
    TogglePanel,
    /// 图标右键：打开自绘菜单（x, y = 点击处的光标位置，物理像素）
    OpenMenu { x: f32, y: f32 },
    /// 菜单「显示全部卡片」（等价面板里的「按今日展示」）
    ShowCards,
    /// 菜单「隐藏全部卡片」（等价面板里的「隐藏全部卡片」）
    HideCards,
    /// 菜单「退出 Lexideck」：明确退出（绕过关闭拦截）
    Quit,
}

/// 固定的图标身份（NIF_GUID）。
///
/// 用 `(hWnd, uID)` 时身份每次启动都变（uID 来自进程内计数器），Windows 把用户
/// 「始终显示这个图标」的偏好绑在身份上——固定 GUID 才能让偏好在更新/重建后保留
/// （官方文档：设置只在文件路径与 GUID 都不变时跨升级保留）。解码后是 ASCII
/// `Lexideck-tray-01`，只作可读性用途。
const TRAY_GUID: u128 = 0x4c65_7869_6465_636b_2d74_7261_792d_3031;

/// 事件队列：crate 的事件处理器把「可能引起动作」的事件塞进来，app 每帧 drain。
/// 必须是进程级静态：`set_event_handler` 只能装一次，图标重建也不换处理器。
static EVENTS: OnceLock<Mutex<Vec<TrayIconEvent>>> = OnceLock::new();
/// 给事件处理器用的 egui Context（克隆是 Arc 句柄，可跨线程）。
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// 单调时钟起点：`last_frame` 与看门狗都基于它，避免系统墙钟被 NTP 校正时误判。
static START: OnceLock<Instant> = OnceLock::new();

fn events() -> &'static Mutex<Vec<TrayIconEvent>> {
    EVENTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn start() -> Instant {
    *START.get_or_init(Instant::now)
}

/// 进程启动至今的毫秒数（单调，不受系统时间调整影响）。
fn now_ms() -> u64 {
    start().elapsed().as_millis() as u64
}

/// 安装托盘事件处理器。**进程内只能装一次**（crate 的 handler 槽位是 set-once），
/// 所以在 `LexideckApp::new` 里调用；后续图标重建不需要（也不应该）重复安装。
pub fn install(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
    TrayIconEvent::set_event_handler(Some(|ev: TrayIconEvent| {
        // 事件先入队（poll 里按「抬起 / 双击」过滤并映射动作；Enter/Move/Leave 在映射时忽略）。
        // 只有「抬起 / 双击」需要立刻唤醒一帧；按下事件留在队列里等下一帧处理也无所谓。
        let wake = matches!(
            &ev,
            TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                ..
            } | TrayIconEvent::DoubleClick { .. }
        );
        if let Ok(mut q) = events().lock() {
            q.push(ev);
        }
        if wake {
            if let Some(ctx) = CTX.get() {
                ctx.request_repaint();
            }
        }
    }));
}

/// 托盘句柄。**必须长期持有**：drop 掉图标就从托盘消失。
/// Drop 同时会停掉看门狗线程、清掉队列里属于旧图标的事件。
pub struct Tray {
    // 只为「持有」而存在的字段：没有别处读它，但一 drop 图标就没了。
    #[allow(dead_code)]
    icon: TrayIcon,
    /// 看门狗线程开关（Drop 置 false，线程自己退出）
    alive: Arc<AtomicBool>,
    /// 最近一帧的时刻（app 每帧 `touch()`）；看门狗据此判断主循环冻没冻
    last_frame_ms: Arc<AtomicU64>,
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        // 旧图标的事件不能在新图标上回放（channel 是进程级的；handler 队列同理）
        if let Ok(mut q) = events().lock() {
            q.clear();
        }
    }
}

/// 看门狗间隔（读一次原子变量，成本可忽略）。
const WATCHDOG_MS: u64 = 2000;

/// 超过这么久没有新帧就按「主循环冻住了」处理。
/// 正常空闲节奏是 2s 一帧（`request_repaint_after`），留 3 倍余量。
const FROZEN_MS: u64 = 6000;

/// 拿不到系统小图标尺寸时的兜底（32×32，外壳会按需缩放）。
const DEFAULT_ICON_SIZE: u32 = 32;

impl Tray {
    /// 创建托盘图标。必须**在主线程、事件循环跑起来之后**调用。
    /// 失败只回 `Err(说明)`，绝不 panic —— 调用方降级为「没有托盘照常用」。
    ///
    /// 注意：返回 `Ok` 只代表宿主窗口建好了，**不保证图标进了通知区** ——
    /// 调用方还要过一道 [`Tray::verify`]（见文件头）。
    pub fn create(ctx: &egui::Context, hwnd: isize) -> Result<Tray, String> {
        // 事件唤醒由 install() 统一处理；这里保留参数是为了调用方签名稳定。
        let _ = ctx;
        let icon = make_icon()?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(crate::lang::l("Lexideck — 词卡看板控制面板"))
            .with_icon(icon)
            // 固定 GUID：用户的「始终显示」偏好能跨更新保留（见 TRAY_GUID）。
            .with_guid(TRAY_GUID)
            // 不挂任何原生菜单：右键由我们自己弹自绘菜单（menu.rs）。
            // 挂原生菜单 = 系统模态 TrackPopupMenu = 冻主循环（见旧文件头记录）。
            .build()
            .map_err(|e| format!("托盘图标创建失败：{e}"))?;

        let alive = Arc::new(AtomicBool::new(true));
        let last_frame_ms = Arc::new(AtomicU64::new(now_ms()));
        Tray::trace(&format!("创建托盘：面板 hwnd = {hwnd:#x}"));

        // 看门狗：只负责「冻住时补一条真实鼠标消息」，正常路径完全无感。
        {
            let (alive, last_frame_ms) = (alive.clone(), last_frame_ms.clone());
            std::thread::spawn(move || {
                while alive.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(WATCHDOG_MS));
                    if !alive.load(Ordering::Relaxed) {
                        break;
                    }
                    let stale = now_ms().saturating_sub(last_frame_ms.load(Ordering::Relaxed));
                    if stale > FROZEN_MS {
                        Tray::trace(&format!("疑似冻住（{stale}ms 没出帧）→ 发唤醒消息"));
                        poke(hwnd);
                    }
                }
            });
        }

        Ok(Tray {
            icon,
            alive,
            last_frame_ms,
        })
    }

    /// 自检：图标到底在不在系统通知区。
    ///
    /// 直接用 crate 的 `TrayIcon::rect()`（内部就是一次带正确 `(hWnd, GUID)` 的
    /// `Shell_NotifyIconGetRect`）。`Some` = 外壳认得这个图标（可能在 `^` 折叠区里，
    /// 见文件头），`None` = 没登记或已失联。
    pub fn verify(&self) -> bool {
        let ok = self.icon.rect().is_some();
        if !ok {
            Tray::trace("自检未通过：外壳认不出本图标的矩形（可能没进通知区）");
        }
        ok
    }

    /// 更新 tooltip（跟随界面语言变化；失败不影响功能，下一帧/下次重建再试）。
    pub fn set_tooltip(&self, text: &str) {
        let _ = self.icon.set_tooltip(Some(text));
    }

    /// app 每帧调一次：看门狗用它判断主循环冻没冻（见文件头）。
    pub fn touch(&self) {
        self.last_frame_ms.store(now_ms(), Ordering::Relaxed);
    }

    /// 每帧把事件队列收干，翻译成动作列表（没有事件的帧就是空表）。
    ///
    /// 只把「抬起」翻译成动作：一次物理点击会来「按下 + 抬起」两条事件，不滤就会触发两次。
    ///
    /// 双击：crate 对一次双击会发 `Click(Down) / Click(Up) / DoubleClick / Click(Up)`。
    /// 旧实现里最后那条 Up 会再触发一次 Toggle，于是「隐藏 → 立刻唤回」闪一下。
    /// 现在用 `DoubleClick` 做一次「吃掉下一抬起」，只执行第一下的动作——
    /// 不按时间窗去抖：真实用户「收起又马上唤回」的两次单击间隔可能很近，
    /// 实测 350ms 的时间窗就会误吞正常操作。
    pub fn poll(&self) -> Vec<TrayAction> {
        let Ok(mut q) = events().lock() else {
            return Vec::new();
        };
        // 去抖状态必须跨帧保存：双击的 4 条事件可能被拆到两次 poll 里
        // （up 先到、DoubleClick 在下一帧的队列里），状态放在 poll 里清零就会
        // 让第二下抬起照样触发一次切换（实测：双击变成「隐藏→唤回」闪一下）。
        let mut skip = SKIP_NEXT_UP.load(Ordering::Relaxed);
        let out = actions_from_events(q.drain(..), &mut skip);
        SKIP_NEXT_UP.store(skip, Ordering::Relaxed);
        out
    }

    /// 诊断用：debug 版打到控制台；**release 版也落盘**（`托盘诊断.log`，程序同目录）。
    /// 调用点只在创建/自检失败/看门狗动作这类低频事件上，不会刷屏。
    fn trace(msg: &str) {
        if cfg!(debug_assertions) {
            eprintln!("[tray] {msg}");
        }
        let path = crate::config::exe_dir().join("托盘诊断.log");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = writeln!(f, "[{}] {msg}", epoch_secs());
        }
    }
}

/// 托盘点击 → 动作。纯映射（托盘在 CI 里点不了，接线是否正确全靠它 + 单测保证）。
///
/// 只认「抬起」：一次物理点击会来「按下 + 抬起」两条事件，不滤就会触发两次。
/// 左键 = 切换面板；右键 = 开自绘菜单。
fn click_action(
    button: MouseButton,
    state: MouseButtonState,
    x: f32,
    y: f32,
) -> Option<TrayAction> {
    match (button, state) {
        (MouseButton::Left, MouseButtonState::Up) => Some(TrayAction::TogglePanel),
        (MouseButton::Right, MouseButtonState::Up) => Some(TrayAction::OpenMenu { x, y }),
        _ => None,
    }
}

/// 双击「吃掉下一抬起」的跨帧标记（见 [`actions_from_events`]）。
static SKIP_NEXT_UP: AtomicBool = AtomicBool::new(false);

/// 事件序列 → 动作序列（纯函数，方便单测）。
///
/// 规则：
///   · `Click` 只认抬起（按下忽略）；按下一律清掉「吃掉下一抬起」标记
///     （真实双击序列里没有第二次按下，清掉只会影响异常序列，避免误吞下一次点击）；
///   · `DoubleClick` 之后紧跟的那一条抬起要**吃掉**：一次双击只做一次动作
///     （crate 的 Windows 后端会把双击拆成 4 条事件：Down / Up / DoubleClick / Up）；
///   · 其余事件（Enter/Move/Leave）忽略。
/// `skip_next_up` 由调用方跨帧保存（双击事件可能跨两次 poll）。
fn actions_from_events(
    events: impl Iterator<Item = TrayIconEvent>,
    skip_next_up: &mut bool,
) -> Vec<TrayAction> {
    let mut out = Vec::new();
    for ev in events {
        match ev {
            TrayIconEvent::DoubleClick { .. } => *skip_next_up = true,
            TrayIconEvent::Click {
                button,
                button_state,
                position,
                ..
            } => {
                if button_state == MouseButtonState::Down {
                    *skip_next_up = false;
                    continue;
                }
                if button_state == MouseButtonState::Up && *skip_next_up {
                    *skip_next_up = false;
                    continue;
                }
                if let Some(a) =
                    click_action(button, button_state, position.x as f32, position.y as f32)
                {
                    out.push(a);
                }
            }
            _ => {}
        }
    }
    out
}

/// Unix 秒（只给诊断日志加时间戳用）。
fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 唤醒被系统模态路径冻住的主循环：给窗口发一条"鼠标在原地动了一下"的消息。
///
/// 为什么是鼠标移动：主循环冻住时 posted 的普通消息（WM_CLOSE、egui 的唤醒）都不派发，
/// 只有假鼠标移动能叫醒 —— winit 源码自己对系统菜单冻结用的就是这一招。
/// lparam 取光标在窗口客户区的**真实位置**；坐标钳到 16 位有符号范围（`WM_MOUSEMOVE`
/// 的坐标是 16 位有符号数，见微软文档）。面板停靠时客户区坐标会到 ±33000，旧实现直接打包
/// 会溢出成垃圾坐标（实测 lparam=0x80728271，两个分量都越界）。
/// 最坏情况下（窗口停靠、光标位置取不到）发 (0,0)——仍然是窗口内合法坐标，只用于唤醒。
fn poke(hwnd: isize) {
    if hwnd == 0 {
        Tray::trace("拿不到面板句柄，跳过唤醒");
        return;
    }
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        let mut lp = 0isize;
        if GetCursorPos(&mut pt) != 0 && ScreenToClient(hwnd as HWND, &mut pt) != 0 {
            let x = pt.x.clamp(0, i16::MAX as i32);
            let y = pt.y.clamp(0, i16::MAX as i32);
            lp = ((y as isize) << 16) | (x as isize & 0xFFFF);
        }
        let ok = PostMessageW(hwnd as HWND, WM_MOUSEMOVE, 0, lp);
        if ok == 0 {
            Tray::trace(&format!("唤醒消息发送失败 → hwnd={hwnd:#x} lparam={lp}"));
        } else {
            Tray::trace(&format!("已发唤醒消息 → hwnd={hwnd:#x} lparam={lp}"));
        }
    }
}

/// 生成托盘图标：雾青（#668D82）圆角方块 + 中心白色「L」。
fn make_icon() -> Result<Icon, String> {
    let size = system_icon_size();
    let rgba = icon_rgba(size);
    Icon::from_rgba(rgba, size, size).map_err(|e| format!("托盘图标数据不合法：{e}"))
}

/// 系统要求的小图标边长（`SM_CXSMICON`；100% DPI = 16，150% = 24，200% = 32）。
/// 官方文档建议按 `SM_CXSMICON` 提供图标、不要只给一个 32×32 让外壳缩。
fn system_icon_size() -> u32 {
    let px = unsafe { GetSystemMetrics(SM_CXSMICON) };
    if (16..=64).contains(&px) {
        px as u32
    } else {
        DEFAULT_ICON_SIZE
    }
}

/// 逐像素画图标（32bpp RGBA，直通 alpha）。
///
/// 用 4×4 超采样算覆盖率：圆角、以及小尺寸下「L」的笔画边缘都不会是硬锯齿。
/// 纯函数、不碰 win32 句柄，单测只查数据。
fn icon_rgba(size: u32) -> Vec<u8> {
    let n = size as f32;
    let fg = [0x66u8, 0x8D, 0x82]; // 雾青 = 主题强调色
    let radius = n * 0.22;
    // 「L」按比例定位：竖笔 + 横笔；小尺寸下也保持同样的视觉比例
    let stem_x = (n * 0.28, n * 0.47);
    let stem_y = (n * 0.24, n * 0.76);
    let foot_x = (n * 0.28, n * 0.76);
    let foot_y = (n * 0.62, n * 0.76);
    const S: u32 = 4; // 每个像素 4×4 采样
    let inv = 1.0 / (S * S) as f32;

    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut rect_cov = 0u32;
            let mut glyph_cov = 0u32;
            for sy in 0..S {
                for sx in 0..S {
                    let px = x as f32 + (sx as f32 + 0.5) / S as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / S as f32;
                    if !inside_round_rect(px, py, n, n, radius) {
                        continue;
                    }
                    rect_cov += 1;
                    let in_stem =
                        (stem_x.0..stem_x.1).contains(&px) && (stem_y.0..stem_y.1).contains(&py);
                    let in_foot =
                        (foot_x.0..foot_x.1).contains(&px) && (foot_y.0..foot_y.1).contains(&py);
                    if in_stem || in_foot {
                        glyph_cov += 1;
                    }
                }
            }
            if rect_cov == 0 {
                continue; // 圆角之外保持全透明
            }
            let alpha = rect_cov as f32 * inv;
            let glyph = glyph_cov as f32 / rect_cov as f32;
            let c = [
                (fg[0] as f32 + (255.0 - fg[0] as f32) * glyph).round() as u8,
                (fg[1] as f32 + (255.0 - fg[1] as f32) * glyph).round() as u8,
                (fg[2] as f32 + (255.0 - fg[2] as f32) * glyph).round() as u8,
            ];
            let i = ((y * size + x) * 4) as usize;
            rgba[i] = c[0];
            rgba[i + 1] = c[1];
            rgba[i + 2] = c[2];
            rgba[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    rgba
}

/// 点 (px,py) 是否落在 (0,0)-(w,h) 的圆角矩形里（圆角半径 r）
fn inside_round_rect(px: f32, py: f32, w: f32, h: f32, r: f32) -> bool {
    if px < 0.0 || py < 0.0 || px > w || py > h {
        return false;
    }
    let dx = px - px.clamp(r, w - r);
    let dy = py - py.clamp(r, h - r);
    dx * dx + dy * dy <= r * r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 点击映射：左键抬起 = 切换面板；右键抬起 = 开菜单（带坐标）；只认抬起
    #[test]
    fn click_mapping() {
        assert_eq!(
            click_action(MouseButton::Left, MouseButtonState::Up, 10.0, 20.0),
            Some(TrayAction::TogglePanel)
        );
        assert_eq!(
            click_action(MouseButton::Right, MouseButtonState::Up, 10.0, 20.0),
            Some(TrayAction::OpenMenu { x: 10.0, y: 20.0 })
        );
        assert_eq!(
            click_action(MouseButton::Left, MouseButtonState::Down, 0.0, 0.0),
            None,
            "按下不触发（否则一次点击切换两次）"
        );
        assert_eq!(
            click_action(MouseButton::Right, MouseButtonState::Down, 0.0, 0.0),
            None
        );
        assert_eq!(
            click_action(MouseButton::Middle, MouseButtonState::Up, 0.0, 0.0),
            None
        );
    }

    /// 事件序列 → 动作：双击只做一次动作（crate 的双击是 4 条事件）
    #[test]
    fn double_click_runs_once() {
        use tray_icon::dpi::{PhysicalPosition, PhysicalSize};
        use tray_icon::{Rect, TrayIconId};
        let id = TrayIconId::new("t");
        let rect = Rect {
            position: PhysicalPosition::new(0.0, 0.0),
            size: PhysicalSize::new(16u32, 16u32),
        };
        let pos = PhysicalPosition::new(1500.0, 1040.0);
        let click = |state| TrayIconEvent::Click {
            id: id.clone(),
            position: pos,
            rect,
            button: MouseButton::Left,
            button_state: state,
        };
        let evs = vec![
            click(MouseButtonState::Down),
            click(MouseButtonState::Up),
            TrayIconEvent::DoubleClick {
                id: id.clone(),
                position: pos,
                rect,
                button: MouseButton::Left,
            },
            click(MouseButtonState::Up),
        ];
        let mut skip = false;
        let acts = actions_from_events(evs.into_iter(), &mut skip);
        assert_eq!(
            acts,
            vec![TrayAction::TogglePanel],
            "双击只应切换一次（第二下抬起吃掉）"
        );
        assert!(!skip, "吃完标记要复位");

        // 跨帧：Up 先到、DoubleClick 与第二条 Up 在下一帧 —— 也要吞掉第二下
        let mut skip = false;
        let a1 = actions_from_events(
            vec![click(MouseButtonState::Down), click(MouseButtonState::Up)].into_iter(),
            &mut skip,
        );
        let a2 = actions_from_events(
            vec![
                TrayIconEvent::DoubleClick {
                    id: id.clone(),
                    position: pos,
                    rect,
                    button: MouseButton::Left,
                },
                click(MouseButtonState::Up),
            ]
            .into_iter(),
            &mut skip,
        );
        assert_eq!(a1, vec![TrayAction::TogglePanel]);
        assert!(a2.is_empty(), "跨帧的第二条抬起也要被吃掉: {a2:?}");

        // 两次分开的单击（中间没有 DoubleClick）仍然是两次动作：不能被时间窗误吞
        let mut skip = false;
        let evs = vec![
            click(MouseButtonState::Down),
            click(MouseButtonState::Up),
            click(MouseButtonState::Down),
            click(MouseButtonState::Up),
        ];
        assert_eq!(
            actions_from_events(evs.into_iter(), &mut skip),
            vec![TrayAction::TogglePanel, TrayAction::TogglePanel]
        );
    }

    /// 图标数据：尺寸正确、圆角外透明、底色雾青、中心是白色「L」；小尺寸也不能画崩
    #[test]
    fn icon_rgba_shape_and_pixels() {
        let px = icon_rgba(DEFAULT_ICON_SIZE);
        assert_eq!(
            px.len(),
            (DEFAULT_ICON_SIZE * DEFAULT_ICON_SIZE * 4) as usize
        );
        let at = |x: u32, y: u32| {
            let i = ((y * DEFAULT_ICON_SIZE + x) * 4) as usize;
            (px[i], px[i + 1], px[i + 2], px[i + 3])
        };
        assert_eq!(at(0, 0).3, 0, "圆角之外应透明");
        assert_eq!(at(31, 31).3, 0, "圆角之外应透明");
        assert!(at(16, 16).3 > 0, "方块内不透明");
        assert_eq!(at(12, 16), (255, 255, 255, 255), "「L」竖笔是白色");
        assert_eq!(at(20, 22), (255, 255, 255, 255), "「L」横笔是白色");
        assert_eq!(at(16, 10), (0x66, 0x8D, 0x82, 255), "底色是雾青");

        // 抗锯齿：圆角边缘与镜面对称位置应出现半透明像素（不再是硬边）
        let has_partial = (0..DEFAULT_ICON_SIZE).any(|y| {
            (0..DEFAULT_ICON_SIZE).any(|x| {
                let a = at(x, y).3;
                a > 0 && a < 255
            })
        });
        assert!(has_partial, "圆角 / 笔画边缘应有抗锯齿的半透明像素");
    }

    /// 16px（100% DPI 的实际托盘尺寸）也要能画，边长、透明度范围合法
    #[test]
    fn icon_rgba_small_size() {
        let px = icon_rgba(16);
        assert_eq!(px.len(), 16 * 16 * 4);
        assert_eq!(px[3], 0, "角上透明（像素 0 的 alpha）");
        // 画面中心附近必须是可见的
        let center = (16 / 2) * 16 + 16 / 2;
        assert!(px[center * 4 + 3] > 0);
        // 至少有一个像素是完全不透明的（方块内部），否则说明覆盖计算写错了
        assert!(px.iter().step_by(4).any(|a| *a == 255));
    }

    /// GUID 常量必须是可读的 ASCII（防止手滑改坏）
    #[test]
    fn tray_guid_is_stable() {
        let bytes = TRAY_GUID.to_be_bytes();
        let ascii = String::from_utf8_lossy(&bytes);
        assert_eq!(ascii, "Lexideck-tray-01");
    }
}
