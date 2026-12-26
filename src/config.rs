//! 设置读写：全部存在 exe 同目录的 `设置.txt`（绿色版原则：不写 AppData）。
//!
//! 两条铁律：
//!   ① 读取永远宽容 —— 坏行/未知键直接忽略，用默认值，绝不因为设置文件坏了就不启动；
//!   ② 写入失败一律静默忽略 —— 受限账户/只读目录下也照常运行。

use std::path::{Path, PathBuf};

/// 卡片层级（设计 §5.2）：默认**置底**（贴桌面最底层，PPT 全屏时被盖住）；
/// 置顶时配合鼠标穿透，卡片常显但点击穿过去落到 PPT 上。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layer {
    #[default]
    Bottom,
    Top,
}

impl Layer {
    pub fn as_str(self) -> &'static str {
        match self {
            Layer::Bottom => "bottom",
            Layer::Top => "top",
        }
    }
    pub fn parse(s: &str) -> Option<Layer> {
        match s.trim().to_lowercase().as_str() {
            "top" | "置顶" => Some(Layer::Top),
            "bottom" | "置底" => Some(Layer::Bottom),
            _ => None,
        }
    }
}

/// 关闭面板窗口时的行为（P3a，设计 §6.5）：默认**驻留托盘**（关掉面板 ≠ 退程序）；
/// 教室管理策略挡掉托盘图标时，用户可切「直接退出」退回 P2 的用法，不会把自己锁死。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloseAction {
    #[default]
    Tray,
    Exit,
}

impl CloseAction {
    pub fn as_str(self) -> &'static str {
        match self {
            CloseAction::Tray => "tray",
            CloseAction::Exit => "exit",
        }
    }
    pub fn parse(s: &str) -> Option<CloseAction> {
        match s.trim().to_lowercase().as_str() {
            "tray" | "驻留托盘" => Some(CloseAction::Tray),
            "exit" | "直接退出" => Some(CloseAction::Exit),
            _ => None,
        }
    }
}

/// 控制面板的轮廓风格：圆角（LATTICE 的柔和卡片）或直角（COMMAND DECK 的秩序感）。
/// 只影响控制面板；桌面上的浮窗词卡保持原有的直角 + 右侧色条版式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CornerStyle {
    #[default]
    Rounded,
    Square,
}

impl CornerStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            CornerStyle::Rounded => "rounded",
            CornerStyle::Square => "square",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CornerStyle::Rounded => "圆角",
            CornerStyle::Square => "直角",
        }
    }

    pub fn parse(s: &str) -> Option<CornerStyle> {
        match s.trim().to_lowercase().as_str() {
            "rounded" | "round" | "radius" | "圆角" => Some(CornerStyle::Rounded),
            "square" | "sharp" | "直角" => Some(CornerStyle::Square),
            _ => None,
        }
    }
}

/// 老设置里 `always_on_top` 这类开关的宽松解析
fn parse_bool(s: &str) -> bool {
    matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "on" | "是")
}

#[derive(Debug, Clone)]
pub struct Config {
    pub window_w: f32,
    pub window_h: f32,
    /// 窗口位置（None = 首次启动，程序自动放到右下角）
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    /// 用户字号微调（A+ / A-）；总缩放 = 本值 × 屏幕系数（程序自动，见 app::screen_scale）
    pub font_scale: f32,
    /// 卡片层级：置底（默认）/ 置顶
    pub layer: Layer,
    /// 鼠标穿透（设计 §5.2）：开启后卡片窗口收不到任何鼠标事件，只能从面板关掉
    pub passthrough: bool,
    /// 垂直同步：开（默认）= 跟着显示器刷新率走，不撕裂、不白烧 CPU/GPU；
    /// 关 = 不限帧（高刷屏上想看满帧、或面板在 60Hz 屏而卡片在 165Hz 屏时用）
    pub vsync: bool,
    /// 关闭面板窗口时的行为：驻留托盘（默认）/ 直接退出（P3a）
    pub close_action: CloseAction,
    /// 是否已经向用户说明过托盘图标位置（Windows 11 默认收进 `^` 折叠区）。
    /// 只在第一次「关闭到托盘」前弹一次定位提示；确认或打开过任务栏设置后置 true。
    pub tray_hint_seen: bool,
    /// 开机自启动的**意图**（P3b）：设置页的开关状态显示的是注册表事实（`autostart::query`），
    /// 这一份只在「注册表里没有、但设置里记着要开」时提示用户重新登记（比如整个文件夹拷到新机器）。
    pub autostart: bool,
    /// 主题："plain" | "wuling" | "yellow"
    pub theme: String,
    /// 控制面板轮廓：圆角（默认）/ 直角；旧设置没有这一项时沿用圆角。
    pub corner_style: CornerStyle,
    /// 界面语言："zh"（默认）| "en"；见 src/lang.rs
    pub lang: String,
    /// 当前在桌面上的卡片（词条 word，小写；顺序 = 平铺顺序）
    pub shown: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            window_w: 1004.0,
            window_h: 640.0,
            window_x: None,
            window_y: None,
            font_scale: 0.7,
            layer: Layer::Bottom,
            passthrough: false,
            vsync: true,
            close_action: CloseAction::Tray,
            tray_hint_seen: false,
            autostart: false,
            theme: "plain".into(),
            corner_style: CornerStyle::Rounded,
            lang: "zh".into(),
            shown: Vec::new(),
        }
    }
}

/// exe 所在目录（绿色版：配置、主库都在这里）
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    exe_dir().join("设置.txt")
}

/// 宽容读取：任何一行读不懂就用默认值，绝不失败。
/// 编码走和词表同一条宽容链路（UTF-8 / 带 BOM / GBK 都能读）——
/// 记事本按 ANSI 另存过的设置不再整份静默回默认。
pub fn load(path: &Path) -> Config {
    let mut cfg = Config::default();
    let Some(text) = crate::util::read_text_any_encoding(path) else {
        return cfg;
    };
    let text = text.trim_start_matches('\u{feff}');
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(idx) = line.find(['=', ':']) else {
            continue;
        };
        let key = line[..idx].trim();
        let val = line[idx + 1..].trim();
        match key {
            "window_w" => {
                if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() {
                        cfg.window_w = v.clamp(560.0, 10000.0);
                    }
                }
            }
            "window_h" => {
                if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() {
                        cfg.window_h = v.clamp(360.0, 10000.0);
                    }
                }
            }
            "window_x" => {
                if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() && v > -10000.0 {
                        cfg.window_x = Some(v);
                    }
                }
            }
            "window_y" => {
                if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() && v > -10000.0 {
                        cfg.window_y = Some(v);
                    }
                }
            }
            "font_scale" => {
                if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() {
                        cfg.font_scale = v.clamp(0.5, 3.0);
                    }
                }
            }
            "layer" => {
                if let Some(l) = Layer::parse(val) {
                    cfg.layer = l;
                }
            }
            "passthrough" => {
                cfg.passthrough = parse_bool(val);
            }
            "vsync" => {
                cfg.vsync = parse_bool(val);
            }
            "close_action" => {
                // 读不懂 = 保持默认（tray）：托盘驻留是默认行为
                if let Some(a) = CloseAction::parse(val) {
                    cfg.close_action = a;
                }
            }
            "tray_hint_seen" => {
                // 旧设置没有这一项 = 还没提示过（首次收进托盘前说明一次）
                cfg.tray_hint_seen = parse_bool(val);
            }
            // 开机自启动（P3b）：这里只是「人的意图」，开关的真实状态看注册表
            "autostart" => {
                cfg.autostart = parse_bool(val);
            }
            // 老键兼容：P1 的设置文件里是 always_on_top = true|false
            "always_on_top" => {
                cfg.layer = if parse_bool(val) {
                    Layer::Top
                } else {
                    Layer::Bottom
                };
            }
            "theme" => {
                cfg.theme = val.to_string();
            }
            "corner_style" => {
                if let Some(style) = CornerStyle::parse(val) {
                    cfg.corner_style = style;
                }
            }
            "lang" => {
                cfg.lang = match val.trim().to_ascii_lowercase().as_str() {
                    "en" | "english" | "英文" => "en".into(),
                    "zh" | "chinese" | "中文" => "zh".into(),
                    _ => cfg.lang.clone(), // 读不懂就保持默认（zh）
                };
            }
            "shown" => {
                // 新格式是 JSON 数组：词条本身可能带逗号（"Well, done."），逗号分隔存不住
                let t = val.trim();
                cfg.shown = if t.starts_with('[') {
                    serde_json::from_str::<Vec<String>>(t)
                        .map(clean_keys)
                        .unwrap_or_default()
                } else {
                    // 兼容旧格式
                    clean_keys(t.split([',', '，']).map(|s| s.to_string()).collect())
                };
            }
            _ => {}
        }
    }
    cfg
}

/// 统一 key 的形态：去空白、转小写、丢掉空串
fn clean_keys(v: Vec<String>) -> Vec<String> {
    v.into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 写入失败静默忽略（写不了就算了，程序照常跑）
pub fn save(path: &Path, cfg: &Config) {
    let mut s = String::new();
    s.push_str("# Lexideck 设置（这一行和以 # 开头的行会被忽略）\n");
    s.push_str(&format!("window_w = {}\n", cfg.window_w.round()));
    s.push_str(&format!("window_h = {}\n", cfg.window_h.round()));
    s.push_str(&format!(
        "window_x = {}\n",
        cfg.window_x.map(|v| v.round()).unwrap_or(-1.0)
    ));
    s.push_str(&format!(
        "window_y = {}\n",
        cfg.window_y.map(|v| v.round()).unwrap_or(-1.0)
    ));
    s.push_str(&format!("font_scale = {:.2}\n", cfg.font_scale));
    s.push_str(&format!("layer = {}\n", cfg.layer.as_str()));
    s.push_str(&format!("passthrough = {}\n", cfg.passthrough));
    s.push_str(&format!("vsync = {}\n", cfg.vsync));
    s.push_str(&format!("close_action = {}\n", cfg.close_action.as_str()));
    s.push_str(&format!("tray_hint_seen = {}\n", cfg.tray_hint_seen));
    s.push_str(&format!("autostart = {}\n", cfg.autostart));
    s.push_str(&format!("theme = {}\n", cfg.theme));
    s.push_str(&format!("corner_style = {}\n", cfg.corner_style.as_str()));
    s.push_str(&format!("lang = {}\n", cfg.lang));
    s.push_str(&format!(
        "shown = {}\n",
        serde_json::to_string(&cfg.shown).unwrap_or_else(|_| "[]".into())
    ));
    let _ = crate::util::write_atomic(path, &s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_round_trips() {
        let dir = std::env::temp_dir().join("lexideck-test-cfg");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let mut c = Config::default();
        c.shown = vec!["seek".into(), "abandon".into()];
        save(&p, &c);
        let back = load(&p);
        assert_eq!(back.shown, vec!["seek".to_string(), "abandon".to_string()]);
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join("lexideck-test-cfg2");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        std::fs::write(&p, "window_w = abc\n????\nshown = ,,\n").unwrap();
        let c = load(&p);
        assert_eq!(c.window_w, 1004.0);
        assert!(c.shown.is_empty());
    }

    /// 词条本身带逗号（"as, well as"）时也要能原样存回来
    #[test]
    fn shown_keeps_commas_in_words() {
        let dir = std::env::temp_dir().join(format!("lexideck-test-cfg-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);
        let mut c = Config::default();
        c.shown = vec!["as, well as".into(), "hello".into()];
        save(&p, &c);
        let back = load(&p);
        assert_eq!(
            back.shown,
            vec!["as, well as".to_string(), "hello".to_string()]
        );
    }

    /// 副屏在主屏左侧/上方时窗口坐标是负数：必须存得进、读得回；
    /// 收托盘留下的 -32000 脏位置仍要被拒（与 place_once 的判据保持一致）。
    #[test]
    fn negative_positions_round_trip_but_park_is_rejected() {
        let dir = std::env::temp_dir().join(format!("lx-cfg-neg-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);
        let mut c = Config::default();
        c.window_x = Some(-1200.0);
        c.window_y = Some(-40.0);
        save(&p, &c);
        let back = load(&p);
        assert_eq!(back.window_x, Some(-1200.0), "负坐标（左屏）要存得住读得回");
        assert_eq!(back.window_y, Some(-40.0));
        // 收进托盘时窗口在 (-32000,-32000)：这个脏位置不能当用户位置用
        std::fs::write(&p, "window_x = -32000\nwindow_y = -32000\n").unwrap();
        let back = load(&p);
        assert_eq!(back.window_x, None, "收托盘的屏外位置要被拒");
        assert_eq!(back.window_y, None);
        let _ = std::fs::remove_file(&p);
    }

    /// 层级两档：新键 layer/passthrough 往返；老键 always_on_top 迁成 layer
    #[test]
    fn layer_round_trips_and_old_key_migrates() {
        let dir =
            std::env::temp_dir().join(format!("lexideck-test-cfg-layer-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);

        let mut c = Config::default();
        assert_eq!(c.layer, Layer::Bottom, "默认置底");
        assert!(!c.passthrough, "默认不穿透");
        c.layer = Layer::Top;
        c.passthrough = true;
        save(&p, &c);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("layer = top"), "{text}");
        assert!(text.contains("passthrough = true"), "{text}");
        assert!(
            !text.contains("always_on_top"),
            "新文件不该再写老键：{text}"
        );
        let back = load(&p);
        assert_eq!(back.layer, Layer::Top);
        assert!(back.passthrough);

        // 老文件只有 always_on_top = true → 迁成置顶
        std::fs::write(&p, "always_on_top = true\n").unwrap();
        assert_eq!(load(&p).layer, Layer::Top);
        // always_on_top = false → 置底
        std::fs::write(&p, "always_on_top = false\n").unwrap();
        assert_eq!(load(&p).layer, Layer::Bottom);
        let _ = std::fs::remove_file(&p);
    }

    /// 关闭行为两档（P3a）：默认驻留托盘；save/load 往返；非法值兜底 tray
    #[test]
    fn close_action_round_trips_and_falls_back_to_tray() {
        let dir =
            std::env::temp_dir().join(format!("lexideck-test-cfg-close-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);

        let mut c = Config::default();
        assert_eq!(c.close_action, CloseAction::Tray, "默认驻留托盘");

        c.close_action = CloseAction::Exit;
        save(&p, &c);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("close_action = exit"), "{text}");
        assert_eq!(load(&p).close_action, CloseAction::Exit);

        c.close_action = CloseAction::Tray;
        save(&p, &c);
        assert!(std::fs::read_to_string(&p)
            .unwrap()
            .contains("close_action = tray"));
        assert_eq!(load(&p).close_action, CloseAction::Tray);

        // 非法值 → tray 兜底（不是报错、也不是当成 exit）
        std::fs::write(&p, "close_action = ???\n").unwrap();
        assert_eq!(load(&p).close_action, CloseAction::Tray);
        // 大小写 / 空白宽容
        std::fs::write(&p, "close_action =  EXIT \n").unwrap();
        assert_eq!(load(&p).close_action, CloseAction::Exit);
        let _ = std::fs::remove_file(&p);
    }

    /// 托盘定位提示的一次性标记：旧设置缺省为 false；保存/读取往返；非法值退回 false。
    #[test]
    fn tray_hint_seen_round_trips_and_defaults_to_unseen() {
        let dir = std::env::temp_dir().join(format!(
            "lexideck-test-cfg-tray-hint-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);

        let mut c = Config::default();
        assert!(!c.tray_hint_seen, "没有看过定位提示时应先提示");
        c.tray_hint_seen = true;
        save(&p, &c);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("tray_hint_seen = true"), "{text}");
        assert!(load(&p).tray_hint_seen);

        // 旧文件没有新键：按「未看过」处理，升级后仍提示一次。
        std::fs::write(&p, "close_action = tray\n").unwrap();
        assert!(!load(&p).tray_hint_seen);

        // 读不懂就退回 false，不把误值当成「已提示」。
        std::fs::write(&p, "tray_hint_seen = maybe\n").unwrap();
        assert!(!load(&p).tray_hint_seen);
        let _ = std::fs::remove_file(&p);
    }

    /// 两档的解析本身：只认 tray/exit（含对应中文），其余给 None
    #[test]
    fn close_action_parse_rejects_unknown() {
        assert_eq!(CloseAction::parse("tray"), Some(CloseAction::Tray));
        assert_eq!(CloseAction::parse(" Exit "), Some(CloseAction::Exit));
        assert_eq!(CloseAction::parse("驻留托盘"), Some(CloseAction::Tray));
        assert_eq!(CloseAction::parse("直接退出"), Some(CloseAction::Exit));
        assert_eq!(CloseAction::parse("啥"), None);
        assert_eq!(CloseAction::parse(""), None);
    }

    /// 开机自启动（P3b）：默认关闭；save/load 往返；宽松解析（on/是/1 都算开）
    #[test]
    fn autostart_round_trips_and_parses_loosely() {
        let dir =
            std::env::temp_dir().join(format!("lexideck-test-cfg-auto-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);

        let mut c = Config::default();
        assert!(
            !c.autostart,
            "默认不开机自启（不改用户机器，要开得他自己点）"
        );

        c.autostart = true;
        save(&p, &c);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("autostart = true"), "{text}");
        assert!(load(&p).autostart);

        c.autostart = false;
        save(&p, &c);
        assert!(!load(&p).autostart);

        // 宽松写法都认（手改文件的人不一定写 true）
        for v in ["on", "1", "是", "TRUE"] {
            std::fs::write(&p, format!("autostart = {v}\n")).unwrap();
            assert!(load(&p).autostart, "{v} 应当算开");
        }
        std::fs::write(&p, "autostart = 乱写\n").unwrap();
        assert!(!load(&p).autostart, "读不懂 = 不开");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn corner_style_round_trips_defaults_rounded_and_ignores_bad_values() {
        let dir =
            std::env::temp_dir().join(format!("lexideck-test-cfg-corners-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("设置.txt");
        let _ = std::fs::remove_file(&p);

        let mut c = Config::default();
        assert_eq!(c.corner_style, CornerStyle::Rounded, "旧设置缺省为圆角");

        c.corner_style = CornerStyle::Square;
        save(&p, &c);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("corner_style = square"), "{text}");
        assert_eq!(load(&p).corner_style, CornerStyle::Square);

        // 旧版设置文件没有 corner_style，读出来仍是圆角。
        std::fs::write(&p, "theme = wuling\nlang = zh\n").unwrap();
        assert_eq!(load(&p).corner_style, CornerStyle::Rounded);
        // 无法识别的值不覆盖默认，也不会让整个设置文件读取失败。
        std::fs::write(&p, "corner_style = ???\nwindow_w = 1100\n").unwrap();
        let back = load(&p);
        assert_eq!(back.corner_style, CornerStyle::Rounded);
        assert_eq!(back.window_w, 1100.0);
        assert_eq!(CornerStyle::parse(" 方角 "), None);
        assert_eq!(CornerStyle::parse(" ROUND "), Some(CornerStyle::Rounded));
        assert_eq!(CornerStyle::parse("直角"), Some(CornerStyle::Square));
        let _ = std::fs::remove_file(&p);
    }
}
