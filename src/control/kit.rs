//! 自绘小工具：和 shadcn 控件共用同一套颜色与轮廓，不改变布局游标之外的任何状态。

use eframe::egui::{
    self, pos2, vec2, Color32, CursorIcon, FontId, Id, Key, Layout, Modifiers, Painter, Pos2, Rect,
    Response, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
};
use shadcn_egui::components::icon::{paint_icon, Icon};

use super::appearance::{self, pal, r, DeckPalette};

pub fn child<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    add(&mut child)
}

pub fn tracked_galley(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: tracking,
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// 绘制带字距的等宽/展示文字，返回绘制尺寸。
pub fn tracked(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
) -> Vec2 {
    let g = tracked_galley(painter, text, font, color, tracking);
    let size = g.size();
    painter.galley(pos, g, color);
    size
}

pub fn tracked_size(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
) -> Vec2 {
    tracked_galley(painter, text, font, color, tracking).size()
}

/// 单行文字，左上角定位。
pub fn line(painter: &Painter, pos: Pos2, text: &str, font: FontId, color: Color32) -> Vec2 {
    let g = painter.layout_no_wrap(text.to_owned(), font, color);
    let size = g.size();
    painter.galley(pos, g, color);
    size
}

/// 垂直居中于 rect、从 x 起画一行。
pub fn vline(
    painter: &Painter,
    x: f32,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) -> Vec2 {
    let g = painter.layout_no_wrap(text.to_owned(), font, color);
    let size = g.size();
    painter.galley(pos2(x, rect.center().y - size.y / 2.0), g, color);
    size
}

pub fn wrapped(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    wrap: f32,
) -> Vec2 {
    let g = painter.layout(text.to_owned(), font, color, wrap);
    let size = g.size();
    painter.galley(pos, g, color);
    size
}

pub fn measure(painter: &Painter, text: &str, font: FontId, color: Color32) -> Vec2 {
    painter.layout_no_wrap(text.to_owned(), font, color).size()
}

/// 单行省略：先量再决定是否截断，末尾补省略号。
pub fn elide(painter: &Painter, text: &str, font: FontId, color: Color32, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if measure(painter, text, font.clone(), color).x <= max_w {
        return text.to_owned();
    }
    let ell = "…";
    let ell_w = measure(painter, ell, font.clone(), color).x;
    let mut out = String::new();
    for ch in text.chars() {
        let mut trial = out.clone();
        trial.push(ch);
        if measure(painter, &trial, font.clone(), color).x + ell_w > max_w {
            break;
        }
        out = trial;
    }
    out.push_str(ell);
    out
}

pub fn icon(painter: &Painter, rect: Rect, ic: &Icon, color: Color32) {
    paint_icon(painter, rect, ic, color, 2.0);
}

pub fn icon_centered(painter: &Painter, center: Pos2, size: f32, ic: &Icon, color: Color32) {
    icon(
        painter,
        Rect::from_center_size(center, Vec2::splat(size)),
        ic,
        color,
    );
}

pub fn dot(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    painter.circle_filled(center, radius, color);
}

/// 自绘圆角矩形（圆角/直角由当前外观决定）。
pub fn rr(painter: &Painter, rect: Rect, radius: u8, fill: Color32, stroke: Option<Color32>) {
    painter.rect_filled(rect, r(radius), fill);
    if let Some(c) = stroke {
        painter.rect_stroke(rect, r(radius), Stroke::new(1.0, c), StrokeKind::Inside);
    }
}

pub fn paint_card(painter: &Painter, rect: Rect, radius: u8) {
    let p = pal();
    rr(painter, rect, radius, p.card, Some(p.card_line));
}

pub fn paint_pill(
    painter: &Painter,
    rect: Rect,
    fill: Color32,
    stroke: Option<Color32>,
    fg: Color32,
    text: &str,
) {
    let rad = appearance::pill_corner(rect.height());
    painter.rect_filled(rect, rad, fill);
    if let Some(c) = stroke {
        painter.rect_stroke(rect, rad, Stroke::new(1.0, c), StrokeKind::Inside);
    }
    let g = painter.layout_no_wrap(text.to_owned(), appearance::f_cn(11.4), fg);
    let size = g.size();
    painter.galley(
        pos2(
            rect.center().x - size.x / 2.0,
            rect.center().y - size.y / 2.0,
        ),
        g,
        fg,
    );
}

pub fn pill_bg(p: &DeckPalette, kind: PillKind) -> (Color32, Color32, Color32) {
    match kind {
        PillKind::Accent => (p.accent_soft, p.accent_text, p.accent_line),
        PillKind::Success => (p.success_bg, p.success, p.success),
        PillKind::Warn => (p.warn_bg, p.warn, p.warn),
        PillKind::Danger => (p.danger_bg, p.danger, p.danger),
        PillKind::Neutral => (p.card_alt, p.text_muted, p.card_line),
    }
}

#[derive(Clone, Copy)]
pub enum PillKind {
    Accent,
    Success,
    Warn,
    Danger,
    Neutral,
}

/// 粗体小标题前的一根 accent 竖条，返回绘制宽度。
pub fn eyebrow(painter: &Painter, pos: Pos2, latin: &str, cn: &str, p: &DeckPalette) -> Vec2 {
    let mut x = pos.x;
    painter.rect_filled(Rect::from_min_size(pos, vec2(3.0, 12.0)), r(1), p.accent);
    x += 8.0;
    let a = tracked(
        painter,
        pos2(x, pos.y + 0.5),
        latin,
        appearance::f_display(10.4),
        p.accent_text,
        1.25,
    );
    x += a.x + 8.0;
    let b = line(
        painter,
        pos2(x, pos.y - 1.0),
        cn,
        appearance::f_cn(11.4),
        p.text_muted,
    );
    vec2(x + b.x - pos.x, 14.0)
}

/// 柔和但清晰的分组标题（自定义绘制的卡片内使用）。
pub fn section_heading(
    painter: &Painter,
    pos: Pos2,
    title: &str,
    helper: Option<&str>,
    right: f32,
    p: &DeckPalette,
) {
    let title_font = appearance::f_cn_bold(14.0);
    let ts = line(painter, pos, title, title_font, p.text);
    if let Some(helper) = helper {
        let hs = measure(painter, helper, appearance::f_cn(11.2), p.text_muted);
        let x = (pos.x + ts.x + 10.0).min(right - hs.x);
        if x >= pos.x + ts.x + 6.0 {
            line(
                painter,
                pos2(x, pos.y + 3.0),
                helper,
                appearance::f_cn(11.2),
                p.text_muted,
            );
        }
    }
}

pub fn focus_ring(painter: &Painter, rect: Rect, radius: u8, color: Color32) {
    painter.rect_stroke(
        rect.expand(2.0),
        r(radius.saturating_add(2)),
        Stroke::new(2.0, color),
        StrokeKind::Outside,
    );
}

/// Pointer click or Enter/Space activation for custom widgets.
pub fn activate(ui: &Ui, resp: &Response) -> bool {
    if resp.clicked() {
        return true;
    }
    if resp.has_focus() {
        ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
        })
    } else {
        false
    }
}

pub fn report(resp: &Response, role: egui::Role, label: impl Into<String>, selected: Option<bool>) {
    let label = label.into();
    resp.widget_info(|| WidgetInfo {
        enabled: true,
        selected,
        ..WidgetInfo::labeled(role, true, label.clone())
    });
}

/// 右侧图标/文字片段的宽度：由 Shadcn Button 自测即可；这里只用于点击热区。
pub fn point_at(rect: Rect) -> Rect {
    rect.shrink2(vec2(0.0, 0.5))
}

/// 绘制一个带图标与标题的柔和提示条。
pub fn callout(
    ui: &mut Ui,
    rect: Rect,
    ic: &Icon,
    text: &str,
    tint_bg: Color32,
    tint_fg: Color32,
    stroke: Option<Color32>,
) {
    let p = ui.painter().clone();
    rr(&p, rect, 10, tint_bg, stroke);
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + 20.0, rect.top() + 21.0),
        vec2(16.0, 16.0),
    );
    icon(&p, icon_rect, ic, tint_fg);
    let inner_w = rect.width() - 50.0;
    let mut y = rect.top() + 10.0;
    let g = p.layout(
        text.to_owned(),
        appearance::f_cn(12.0),
        tint_fg,
        inner_w.max(40.0),
    );
    let h = g.size().y;
    p.galley(pos2(rect.left() + 36.0, y), g, tint_fg);
    y += h;
    let _ = y;
}

/// 估算一条 callout 自然高度（给流程布局用）。
pub fn callout_height(painter: &Painter, text: &str, width: f32) -> f32 {
    let g = painter.layout(
        text.to_owned(),
        appearance::f_cn(12.0),
        Color32::TRANSPARENT,
        (width - 50.0).max(40.0),
    );
    g.size().y + 20.0
}

pub fn centered_text(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    let g = painter.layout_no_wrap(text.to_owned(), font, color);
    let size = g.size();
    let pos = pos2(
        rect.center().x - size.x / 2.0,
        rect.center().y - size.y / 2.0,
    );
    painter.galley(pos, g, color);
    Rect::from_min_size(pos, size)
}

pub fn right_text(
    painter: &Painter,
    right: f32,
    y: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> Vec2 {
    let g = painter.layout_no_wrap(text.to_owned(), font, color);
    let size = g.size();
    painter.galley(pos2(right - size.x, y), g, color);
    size
}

/// `tracked` 文本的居中版本，返回外框。
pub fn tracked_center(
    painter: &Painter,
    center: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    tracking: f32,
) -> Rect {
    let g = tracked_galley(painter, text, font, color, tracking);
    let size = g.size();
    let min = pos2(center.x - size.x / 2.0, center.y - size.y / 2.0);
    painter.galley(min, g, color);
    Rect::from_min_size(min, size)
}

pub fn hline(painter: &Painter, left: f32, right: f32, y: f32, color: Color32) {
    painter.hline(left..=right, y.round() + 0.5, Stroke::new(1.0, color));
}

pub fn vline_divider(painter: &Painter, x: f32, top: f32, bottom: f32, color: Color32) {
    painter.vline(x.round() + 0.5, top..=bottom, Stroke::new(1.0, color));
}

/// 一个自有绘制、可键盘聚焦的整块按钮热区。
pub fn hit(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    role: egui::Role,
    label: &str,
    selected: Option<bool>,
) -> Response {
    let resp = ui.interact(rect, id, egui::Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    report(&resp, role, label, selected);
    resp
}

pub fn paint_focus_if(ui: &Ui, resp: &Response, rect: Rect, radius: u8) {
    if resp.has_focus() {
        let p = ui.painter();
        let d = pal();
        focus_ring(p, rect, radius, appearance::focus_color(&d));
    }
}

/// 主画布上的极淡制图网格（COMMAND DECK 的技术底纹，LATTICE 的低对比度）。
pub fn paint_canvas_grid(painter: &Painter, rect: Rect, step: f32) {
    let p = pal();
    let stroke = Stroke::new(1.0, p.canvas_grid);
    let mut x = rect.left() + step;
    while x < rect.right() - 1.0 {
        painter.vline(x.round() + 0.5, rect.y_range(), stroke);
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() - 1.0 {
        painter.hline(rect.x_range(), y.round() + 0.5, stroke);
        y += step;
    }
}

pub fn round_icon_box(painter: &Painter, rect: Rect, fill: Color32, ic: &Icon, fg: Color32) {
    rr(painter, rect, 9, fill, None);
    icon_centered(
        painter,
        rect.center(),
        (rect.width() * 0.46).clamp(13.0, 20.0),
        ic,
        fg,
    );
}

pub fn draw_dot_matrix(
    painter: &Painter,
    right: f32,
    center_y: f32,
    lit: usize,
    total: usize,
    p: &DeckPalette,
) {
    let cols = 8usize.min(total.max(1));
    let gap = 5.0;
    let cell = 4.0;
    for i in 0..total.min(24) {
        let col = i % cols;
        let x = right - (cols as f32) * (cell + gap) + col as f32 * (cell + gap);
        let y = center_y + (i / cols) as f32 * (cell + gap);
        let rect = Rect::from_min_size(pos2(x, y), vec2(cell, cell));
        painter.rect_filled(rect, r(1), if i < lit { p.accent } else { p.line });
    }
}

/// paint_icon 的薄封装：接受值而非引用，方便直接传 `lucide::X`。
pub fn ic(painter: &Painter, rect: Rect, icon: &Icon, color: Color32) {
    paint_icon(painter, rect, icon, color, 2.0);
}

/// 千分位分隔：12832 → "12,832"。
pub fn fmt_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let first = s.len() % 3;
    if first > 0 {
        out.push_str(&s[..first]);
    }
    let mut i = first;
    while i < s.len() {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&s[i..i + 3]);
        i += 3;
    }
    out
}
