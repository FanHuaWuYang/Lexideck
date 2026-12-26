//! 仅供离屏/隐藏窗口验收使用的最小钩子（环境变量触发，正常启动完全不受影响）。
//!
//!   LEXIDECK_QA_SHOT=<png 路径>   渲染若干帧后从真实 glow 帧缓冲回读一张截图并退出
//!   LEXIDECK_QA_PAGE=words|cards|plans|settings   起始页（仅验收）
//!   LEXIDECK_QA_FRAMES=<n>        截图前等待的帧数（默认 24）
//!   LEXIDECK_QA_HIDDEN=1          根窗口与浮窗都以 with_visible(false) 创建，不映射到桌面
//!   LEXIDECK_QA_CONFLICT=1        注入一条冲突样例，仅用于拍导入冲突弹窗（须同时 HIDDEN=1）
//!   LEXIDECK_QA_TRAY_HINT=1       显示首次收进托盘前的图标定位提示（仅用于验收，须同时 HIDDEN=1）
//!
//! 这组变量不会读写用户配置，也不改变业务路径；最终截图仍是 release exe 的真实渲染帧。

use std::io::Write;
use std::path::PathBuf;

use eframe::egui;

use crate::control::PanelTab;

pub struct QaShot {
    pub path: PathBuf,
    pub after_frame: u64,
}

pub fn hidden() -> bool {
    matches!(
        std::env::var("LEXIDECK_QA_HIDDEN").ok().as_deref(),
        Some("1") | Some("true")
    )
}

fn parse_page(s: &str) -> Option<PanelTab> {
    match s.trim().to_ascii_lowercase().as_str() {
        "words" | "vocab" | "vocabulary" => Some(PanelTab::Words),
        "cards" => Some(PanelTab::Cards),
        "plans" | "schedule" => Some(PanelTab::Plans),
        "settings" => Some(PanelTab::Settings),
        _ => None,
    }
}

pub fn page_from_env() -> Option<PanelTab> {
    parse_page(&std::env::var("LEXIDECK_QA_PAGE").ok()?)
}

/// 验收专用：`LEXIDECK_QA_NAV_AT=<帧号>@<页面>` 在指定帧切页，用于捕捉真实过渡中间帧。
/// 仅在同时设置 `LEXIDECK_QA_HIDDEN=1` 时由 app 消费；不改变正常业务路径。
pub fn nav_at_from_env() -> Option<(u64, PanelTab)> {
    let raw = std::env::var("LEXIDECK_QA_NAV_AT").ok()?;
    let (frame, page) = raw.split_once('@')?;
    Some((frame.trim().parse().ok()?, parse_page(page)?))
}

/// 验收预置：把前 N 个词条置为已勾选（只用于截图/回归，不写盘）。
pub fn select_first_from_env() -> usize {
    std::env::var("LEXIDECK_QA_SELECT")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0)
}

/// 验收预置：展开第一个词条或指定词条的明细（`1` = 第一个词条，其他值按词条 key 匹配）。
pub fn expand_key_from_env() -> Option<String> {
    let v = std::env::var("LEXIDECK_QA_EXPAND").ok()?;
    let v = v.trim().to_lowercase();
    if v.is_empty() {
        None
    } else if v == "1" || v == "true" {
        Some(String::new())
    } else {
        Some(v)
    }
}

/// 验收：注入一条导入冲突样例，配合 `LEXIDECK_QA_SHOT` 拍真实渲染帧。
/// 只替换传给 `control::draw` 的展示数据，不创建导入会话、不改主库。
pub fn conflict_from_env() -> Option<(usize, usize, String, String, String)> {
    if !hidden() {
        return None;
    }
    let enabled = std::env::var("LEXIDECK_QA_CONFLICT").ok()?;
    if enabled != "1" {
        return None;
    }
    Some((
        1,
        3,
        "seek".to_string(),
        "v. 寻找".to_string(),
        "v. 试图找到".to_string(),
    ))
}

/// 验收：强制显示首次「收进托盘」定位提示，配合 `LEXIDECK_QA_SHOT` 拍真实渲染帧。
/// 只影响传给 `control::draw` 的显示标志，不改变托盘、设置文件或关闭流程。
pub fn tray_hint_from_env() -> bool {
    hidden()
        && matches!(
            std::env::var("LEXIDECK_QA_TRAY_HINT").ok().as_deref(),
            Some("1") | Some("true")
        )
}

pub fn shot_from_env() -> Option<QaShot> {
    let path = std::env::var_os("LEXIDECK_QA_SHOT")?;
    let after_frame = std::env::var("LEXIDECK_QA_FRAMES")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(24)
        .max(4);
    Some(QaShot {
        path: PathBuf::from(path),
        after_frame,
    })
}

pub fn save_png(path: &PathBuf, img: &egui::ColorImage) -> bool {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let result = (|| -> std::io::Result<()> {
        let file = std::fs::File::create(path)?;
        let writer = std::io::BufWriter::new(file);
        let enc = image::codecs::png::PngEncoder::new(writer);
        image::ImageEncoder::write_image(
            enc,
            img.as_raw(),
            img.width() as u32,
            img.height() as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        Ok(())
    })();
    result.is_ok()
}

pub fn print_and_exit(ok: bool, path: &PathBuf) -> ! {
    println!(
        "QA_SHOT_{} {}",
        if ok { "SAVED" } else { "FAILED" },
        path.display()
    );
    let _ = std::io::stdout().flush();
    std::process::exit(if ok { 0 } else { 3 });
}
