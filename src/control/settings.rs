//! 设置页：四套主题（含莱茵生命）、圆角/直角轮廓，以及全部真实行为开关。

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Frame, Label, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};
use shadcn_egui::components::button::{Button, ButtonVariant};
use shadcn_egui::components::icon::{paint_icon, Glyph};
use shadcn_egui::components::switch::Switch;
use shadcn_egui::components::tabs::Tabs;
use shadcn_egui::icons::lucide;

use super::appearance::{
    self, f_cn, f_cn_bold, f_display, f_display_bold, f_mono, pal, r, BTN_TOUCH, TABS_DECK,
};
use super::kit::{self, elide, line, measure, tracked};
use super::motion;
use super::shell;
use super::{ControlResult, Ctx, PanelState, PanelTab};
use crate::autostart;
use crate::config::{CloseAction, Config, CornerStyle, Layer};
use crate::theme::ThemeKind;

const THEME_CARD_H: f32 = 112.0;

pub(super) fn draw(
    ui: &mut Ui,
    content: Rect,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    r_out: &mut ControlResult,
) {
    let reserved = if crate::lang::current() == crate::lang::Lang::En {
        178.0
    } else {
        164.0
    };
    let body_y = shell::paint_header(ui, content, PanelTab::Settings, reserved);
    shell::show_header_actions(ui, content, reserved, |ui| {
        let b = Button::new(crate::lang::l("保存设置"))
            .variant(ButtonVariant::Default)
            .size(BTN_TOUCH)
            .icon(Glyph::Icon(lucide::SAVE));
        let resp = ui.add(b);
        if resp.clicked() {
            r_out.changed = true;
            r_out.status_msg = Some(crate::lang::l("设置已保存（即时生效）").into());
            motion::start_burst(ui, ui.id().with("settings-save-sweep"));
        }
        if let Some(t) = motion::burst_t(ui, ui.id().with("settings-save-sweep"), motion::SWEEP) {
            motion::paint_sweep(
                ui.painter(),
                resp.rect,
                appearance::r_u8(12),
                t,
                Color32::from_white_alpha(110),
            );
        }
    });
    let body = Rect::from_min_max(
        pos2(content.left(), body_y.min(content.bottom())),
        content.max,
    );
    if body.height() < 80.0 {
        return;
    }
    let two_cols = body.width() >= 1080.0;
    kit::child(ui, body, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical()
            .id_salt("lexideck-settings-page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(body.width());
                ui.spacing_mut().item_spacing.y = 0.0;
                if two_cols {
                    let gap = 20.0;
                    let left_w = ((body.width() - gap) * 0.64).floor();
                    let right_w = (body.width() - gap - left_w).max(260.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        ui.allocate_ui_with_layout(
                            vec2(left_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left_w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                left_column(ui, cfg, panel, cx, r_out);
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            vec2(right_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(right_w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                right_column(ui, cfg, cx);
                            },
                        );
                    });
                } else {
                    left_column(ui, cfg, panel, cx, r_out);
                    ui.add_space(14.0);
                    right_column(ui, cfg, cx);
                }
                ui.add_space(8.0);
            });
    });
}

fn left_column(
    ui: &mut Ui,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    r_out: &mut ControlResult,
) {
    appearance_card(ui, cfg, r_out);
    ui.add_space(12.0);
    behavior_card(ui, cfg, panel, cx, r_out);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let p = pal();
    Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.card_line))
        .corner_radius(r(16))
        .inner_margin(Margin {
            left: 18,
            right: 18,
            top: 15,
            bottom: 15,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

fn card_title(ui: &mut Ui, title: &str, code: &str, helper: Option<&str>) {
    let p = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(title).font(f_cn_bold(15.2)).color(p.text));
        ui.add_space(2.0);
        ui.label(RichText::new(code).font(f_display(9.0)).color(p.text_faint));
    });
    if let Some(h) = helper {
        ui.add_space(3.0);
        ui.add(
            Label::new(RichText::new(h).font(f_cn(10.6)).color(p.text_muted))
                .wrap()
                .selectable(false),
        );
    }
    ui.add_space(11.0);
}

fn divider(ui: &mut Ui) {
    let p = pal();
    ui.add_space(10.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, p.line_soft),
    );
    ui.add_space(8.0);
}

fn appearance_card(ui: &mut Ui, cfg: &mut Config, r_out: &mut ControlResult) {
    let p = pal();
    let selected_kind = ThemeKind::parse(&cfg.theme);
    card(ui, |ui| {
        card_title(
            ui,
            crate::lang::l("外观与主题"),
            "APPEARANCE / THEME & CORNER",
            Some(crate::lang::l(
                "四套配色 + 两种轮廓；点击即时生效，并写入设置。",
            )),
        );
        let inner_w = ui.available_width();
        let cols = if inner_w >= 620.0 { 4 } else { 2 };
        let gap = 9.0;
        let cw = (inner_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let kinds = [
            ThemeKind::Plain,
            ThemeKind::Wuling,
            ThemeKind::Rhine,
            ThemeKind::Yellow,
        ];
        for row_start in (0..kinds.len()).step_by(cols) {
            let row_h = THEME_CARD_H;
            let (row_rect, _) = ui.allocate_exact_size(vec2(inner_w, row_h), Sense::hover());
            for (c, kind) in kinds[row_start..(row_start + cols).min(kinds.len())]
                .iter()
                .enumerate()
            {
                let rect = Rect::from_min_size(
                    pos2(row_rect.left() + c as f32 * (cw + gap), row_rect.top()),
                    vec2(cw, row_h),
                );
                theme_card(ui, rect, *kind, *kind == selected_kind, cfg, r_out);
            }
            ui.add_space(gap);
        }
        ui.add_space(-gap);
        divider(ui);
        draw_corner_row(ui, cfg, r_out);
        let _ = p;
    });
}

fn theme_card(
    ui: &mut Ui,
    rect: Rect,
    kind: ThemeKind,
    selected: bool,
    cfg: &mut Config,
    r_out: &mut ControlResult,
) {
    let p = pal();
    let tp = appearance::palette(kind);
    let id = ui.id().with(("theme-card", kind.as_str()));
    let resp = kit::hit(
        ui,
        rect,
        id,
        egui::Role::RadioButton,
        &format!("主题：{}", crate::lang::l(kind.label())),
        Some(selected),
    )
    .on_hover_cursor(CursorIcon::PointingHand);
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let hov = motion::tween(
        ui,
        id.with("hover"),
        if hot { 1.0 } else { 0.0 },
        motion::HOVER,
    );
    let press_level = motion::press(ui, id.with("press"), motion::held(ui, &resp, rect));
    let check_pop = motion::change_pulse(ui, id.with("check-pop"), selected as u64, motion::POP);
    let fill = if selected {
        p.accent_soft
    } else {
        motion::mix(p.card_alt, p.card_hover, hov)
    };
    let stroke = if selected {
        appearance::focus_color(&p)
    } else {
        p.card_line
    };
    let painter = ui.painter().clone();
    painter.rect_filled(rect, r(12), fill);
    painter.rect_stroke(
        rect,
        r(12),
        Stroke::new(if selected { 1.6 } else { 1.0 }, stroke),
        egui::StrokeKind::Inside,
    );
    if !selected && hov > 0.002 {
        painter.rect_stroke(
            rect,
            r(12),
            Stroke::new(1.0, motion::fade(p.accent_line, hov)),
            egui::StrokeKind::Inside,
        );
    }
    let compact = rect.width() < 164.0;
    let mx = rect.left() + 11.0;
    let my = rect.top() + 11.0;
    let mw = if compact { 38.0 } else { 42.0 };
    let mh = 36.0;
    let mini = Rect::from_min_size(pos2(mx, my), vec2(mw, mh));
    painter.rect_filled(mini, r(7), tp.bg);
    painter.rect_stroke(
        mini,
        r(7),
        Stroke::new(1.0, tp.card_line),
        egui::StrokeKind::Inside,
    );
    // a tiny screen: card + accent signal bar + ink line
    let mc = Rect::from_min_size(
        pos2(mini.left() + 5.0, mini.top() + 6.0),
        vec2(mw - 10.0, mh - 12.0),
    );
    painter.rect_filled(mc, r(4), tp.card);
    painter.rect_filled(
        Rect::from_min_size(
            pos2(mc.left() + 4.0, mc.top() + 4.0),
            vec2(mc.width() * 0.48, 3.0),
        ),
        r(1),
        tp.text,
    );
    painter.rect_filled(
        Rect::from_min_size(
            pos2(mc.left() + 4.0, mc.top() + 10.0),
            vec2(mc.width() * 0.66, 2.0),
        ),
        r(1),
        tp.text_muted,
    );
    painter.rect_filled(
        Rect::from_min_size(
            pos2(mc.left() + 4.0, mc.bottom() - 5.0),
            vec2(mc.width() - 8.0, 2.0),
        ),
        r(1),
        tp.accent_hi,
    );
    let tx = mx + mw + 9.0;
    let title_owned;
    let title: &str =
        if crate::lang::current() == crate::lang::Lang::En && kind == ThemeKind::Yellow {
            "Yellow"
        } else if crate::lang::current() == crate::lang::Lang::En && kind == ThemeKind::Rhine {
            "Rhine Lab"
        } else {
            title_owned = crate::lang::l(kind.label()).to_string();
            &title_owned
        };
    let title_max = rect.right() - 25.0 - tx;
    let title = elide(
        &painter,
        title,
        f_cn_bold(14.2),
        p.text,
        title_max.max(30.0),
    );
    line(
        &painter,
        pos2(tx, my - 1.0),
        &title,
        f_cn_bold(14.2),
        p.text,
    );
    let code = match kind {
        ThemeKind::Plain => "PLAIN",
        ThemeKind::Wuling => "WULING",
        ThemeKind::Rhine => "RHINE LAB",
        ThemeKind::Yellow => "YELLOW",
    };
    tracked(
        &painter,
        pos2(tx + 0.5, my + 21.0),
        code,
        f_display(8.1),
        p.text_muted,
        1.1,
    );
    if selected {
        let c = pos2(rect.right() - 16.0, rect.top() + 17.0);
        let radius = 8.5 + 1.3 * check_pop;
        if check_pop > 0.002 {
            painter.circle_filled(
                c,
                radius + 4.0 * check_pop,
                motion::fade(p.accent, 0.18 * (1.0 - check_pop)),
            );
        }
        painter.circle_filled(c, radius, p.accent);
        paint_icon(
            &painter,
            Rect::from_center_size(c, vec2(12.0 + 1.2 * check_pop, 12.0 + 1.2 * check_pop)),
            &lucide::CHECK,
            p.on_accent,
            2.4,
        );
    } else if hov > 0.01 {
        painter.circle_stroke(
            pos2(rect.right() - 16.0, rect.top() + 17.0),
            8.0,
            Stroke::new(1.0, motion::fade(p.card_line, hov)),
        );
    }
    let desc = match kind {
        ThemeKind::Plain => crate::lang::l("冷白纸面 · 松石细线"),
        ThemeKind::Wuling => crate::lang::l("清透浅青 · 武陵松绿"),
        ThemeKind::Yellow => crate::lang::l("夜间指挥舱 · 荧光黄黑"),
        ThemeKind::Rhine => crate::lang::l("浅米纸 · 青柠点睛"),
    };
    let desc = elide(
        &painter,
        desc,
        f_cn(10.5),
        p.text_muted,
        rect.width() - 22.0,
    );
    line(
        &painter,
        pos2(mx, rect.top() + 62.0),
        &desc,
        f_cn(10.5),
        p.text_muted,
    );
    // Four semantic swatches along the bottom edge.
    for (i, col) in [tp.bg, tp.card, tp.accent_hi, tp.text]
        .into_iter()
        .enumerate()
    {
        let c = pos2(mx + 4.0 + i as f32 * 12.0, rect.bottom() - 15.5);
        painter.circle_filled(c, 4.0, col);
        painter.circle_stroke(c, 4.0, Stroke::new(1.0, tp.card_line));
    }
    let vibe = match kind {
        ThemeKind::Rhine => "RHINE LAB / 04",
        _ => "",
    };
    if !vibe.is_empty() && rect.width() >= 170.0 {
        let vw = kit::tracked_size(&painter, vibe, f_mono(7.8), p.text_faint, 0.6).x;
        tracked(
            &painter,
            pos2(rect.right() - 11.0 - vw, rect.bottom() - 21.0),
            vibe,
            f_mono(7.8),
            p.text_faint,
            0.6,
        );
    }
    if let Some(t) = motion::burst_t(ui, id.with("sweep"), motion::SWEEP) {
        motion::paint_sweep(
            &painter,
            rect,
            appearance::r_u8(12),
            t,
            motion::fade(p.accent, 0.24),
        );
    }
    if press_level > 0.002 {
        motion::press_wash(&painter, rect, appearance::r_u8(12), press_level, &p);
    }
    if resp.has_focus() {
        kit::focus_ring(&painter, rect, 12, appearance::focus_color(&p));
    }
    if kit::activate(ui, &resp) {
        resp.request_focus();
        if !selected {
            cfg.theme = kind.as_str().to_string();
            r_out.changed = true;
            r_out.status_msg = Some(crate::lang::tf(
                "主题已切换为「{theme}」",
                &[("theme", &crate::lang::l(kind.label()))],
            ));
        }
        motion::start_burst(ui, id.with("sweep"));
    }
}

fn draw_corner_row(ui: &mut Ui, cfg: &mut Config, r_out: &mut ControlResult) {
    let p = pal();
    let idx = if cfg.corner_style == CornerStyle::Rounded {
        0usize
    } else {
        1usize
    };
    let labels = [crate::lang::l("圆角"), crate::lang::l("直角")];
    let w = 196.0_f32.min(ui.available_width() - 100.0).max(150.0);
    let title = crate::lang::l("界面轮廓");
    let helper = crate::lang::l("圆角柔和，直角利落；即时作用于控制面板，浮窗词卡保持原有版式。");
    let mut idx_mut = idx;
    let new = setting_tabs_raw(ui, title, helper, &labels, &mut idx_mut, w);
    let _ = p;
    if let Some(new_idx) = new {
        let next = if new_idx == 1 {
            CornerStyle::Square
        } else {
            CornerStyle::Rounded
        };
        if next != cfg.corner_style {
            cfg.corner_style = next;
            r_out.changed = true;
            r_out.status_msg = Some(crate::lang::tf(
                "界面轮廓已切换为「{style}」",
                &[("style", &crate::lang::l(next.label()))],
            ));
        }
    }
}

fn setting_tabs_raw(
    ui: &mut Ui,
    title: &str,
    helper: &str,
    labels: &[&str],
    idx: &mut usize,
    width: f32,
) -> Option<usize> {
    let p = pal();
    let (rect, ctrl) = row_slots(ui, title, helper, width, 56.0);
    let _ = rect;
    let before = *idx;
    kit::child(ui, ctrl, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add(Tabs::new(idx, labels).variant(TABS_DECK).width(width));
    });
    if *idx != before {
        Some(*idx)
    } else {
        let _ = p;
        None
    }
}

fn row_slots(ui: &mut Ui, title: &str, helper: &str, control_w: f32, min_h: f32) -> (Rect, Rect) {
    let p = pal();
    let w = ui.available_width();
    let left_w = (w - control_w - 20.0).max(80.0);
    let helper_g = ui
        .painter()
        .layout(helper.to_owned(), f_cn(11.0), p.text_muted, left_w);
    let h = (33.0 + helper_g.size().y + 8.0).max(min_h).max(46.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let painter = ui.painter().clone();
    if ui.rect_contains_pointer(rect) {
        painter.rect_filled(rect.expand2(vec2(7.0, 1.0)), r(10), p.card_alt);
    }
    line(
        &painter,
        pos2(rect.left() + 2.0, rect.top() + 8.0),
        title,
        f_cn_bold(13.7),
        p.text,
    );
    painter.galley(
        pos2(rect.left() + 2.0, rect.top() + 29.0),
        helper_g,
        p.text_muted,
    );
    let ctrl = Rect::from_min_size(
        pos2(rect.right() - control_w, rect.top() + (h - 44.0) / 2.0),
        vec2(control_w, 44.0),
    );
    (rect, ctrl)
}

fn setting_tabs(
    ui: &mut Ui,
    title: &str,
    helper: &str,
    labels: &[&str],
    current: usize,
    width: f32,
) -> Option<usize> {
    let mut idx = current;
    setting_tabs_raw(ui, title, helper, labels, &mut idx, width)
}

fn setting_switch(ui: &mut Ui, title: &str, helper: &str, on: bool) -> Option<bool> {
    let p = pal();
    let (rect, ctrl) = row_slots(ui, title, helper, 48.0, 56.0);
    let row_id = ui.id().with(("setting-switch-row", title));
    let row_resp = ui
        .interact(rect, row_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let mut v = on;
    let changed = kit::child(
        ui,
        ctrl,
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| ui.add(Switch::new(&mut v)).changed(),
    );
    if changed {
        return Some(v);
    }
    let over_switch = ui.rect_contains_pointer(ctrl.expand2(vec2(3.0, 3.0)));
    if (row_resp.clicked() && !over_switch)
        || (row_resp.has_focus()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)))
    {
        return Some(!on);
    }
    let _ = p;
    None
}

fn note(ui: &mut Ui, text: &str) {
    let p = pal();
    ui.add_space(3.0);
    ui.add(
        Label::new(RichText::new(text).font(f_cn(10.8)).color(p.text_muted))
            .wrap()
            .selectable(false),
    );
    ui.add_space(4.0);
}

fn warning_box(ui: &mut Ui, text: &str) {
    let p = pal();
    let w = ui.available_width();
    let h = kit::callout_height(ui.painter(), text, w);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    kit::callout(
        ui,
        rect,
        &lucide::TRIANGLE_ALERT,
        text,
        p.warn_bg,
        p.warn,
        Some(p.accent_line),
    );
    ui.add_space(6.0);
}

fn behavior_card(
    ui: &mut Ui,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    r_out: &mut ControlResult,
) {
    card(ui, |ui| {
        card_title(
            ui,
            crate::lang::l("显示与课堂行为"),
            "DISPLAY & BEHAVIOR",
            Some(crate::lang::l(
                "所有更改即时生效，并写入设置文件；点击右上角「保存设置」确认。",
            )),
        );

        // Language
        let lang_idx = if cfg.lang == "en" { 1 } else { 0 };
        let labels = ["中文", "English"];
        if let Some(new) = setting_tabs(
            ui,
            crate::lang::l("界面语言"),
            crate::lang::l("切换面板文案语言；不改动词卡内容与主库。"),
            &labels,
            lang_idx,
            180.0,
        ) {
            let next = if new == 1 { "en" } else { "zh" };
            if cfg.lang != next {
                cfg.lang = next.to_string();
                r_out.changed = true;
                r_out.status_msg = Some(crate::lang::l("界面语言已切换").into());
            }
        }
        divider(ui);

        // Layer
        let layer_idx = if cfg.layer == Layer::Top { 1 } else { 0 };
        let layer_labels = [crate::lang::l("置底（默认）"), crate::lang::l("置顶")];
        if let Some(new) = setting_tabs(
            ui,
            crate::lang::l("卡片层级"),
            crate::lang::l("置底避免遮挡课件；置顶让卡片常显。两种层级都不影响鼠标穿透。"),
            &layer_labels,
            layer_idx,
            214.0,
        ) {
            let want_top = new == 1;
            if want_top != (cfg.layer == Layer::Top) {
                set_level(cfg, want_top, r_out);
                r_out.status_msg = Some(crate::lang::tf(
                    "卡片层级已设为「{level}」 · 即时生效",
                    &[(
                        "level",
                        &crate::lang::l(if want_top {
                            "置顶"
                        } else {
                            "置底（默认）"
                        }),
                    )],
                ));
            }
        }
        divider(ui);

        // Click-through
        let passthrough_helper = if cfg.passthrough {
            crate::lang::l("已开启：卡片忽略点击，点击会穿到下层窗口；请从本面板关闭。")
        } else {
            crate::lang::l("关闭时卡片可点击与拖动；开启后只能从本面板恢复。与卡片层级独立。")
        };
        if let Some(next) = setting_switch(
            ui,
            crate::lang::l("鼠标穿透"),
            passthrough_helper,
            cfg.passthrough,
        ) {
            set_passthrough(cfg, next, r_out);
            r_out.status_msg = Some(if next {
                crate::lang::l("鼠标穿透已开启 · 请回到本面板关闭").into()
            } else {
                crate::lang::l("鼠标穿透已关闭 · 卡片恢复点击").into()
            });
        }
        if cfg.passthrough {
            warning_box(
                ui,
                crate::lang::l(
                    "穿透作用于整个卡片窗口。开启后仅可通过本面板关闭穿透或隐藏全部卡片。",
                ),
            );
        }
        // Hide all cards action.
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let b = Button::new(crate::lang::l("隐藏全部卡片"))
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH)
                .icon(Glyph::Icon(lucide::CIRCLE_X));
            if ui.add_enabled(cx.shown > 0, b).clicked() {
                r_out.close_all = true;
            }
            ui.label(
                RichText::new(crate::lang::l("立即清空当前上屏的卡片，不删除词库与排期。"))
                    .font(f_cn(10.8))
                    .color(pal().text_muted),
            );
        });
        divider(ui);

        // Close window action
        let close_idx = if cfg.close_action == CloseAction::Exit {
            1
        } else {
            0
        };
        let close_labels = [
            crate::lang::l("驻留托盘（默认）"),
            crate::lang::l("直接退出"),
        ];
        if let Some(new) = setting_tabs(
            ui,
            crate::lang::l("关闭窗口时"),
            crate::lang::l(
                "驻留托盘：关闭后继续展示，可从托盘或再次启动唤回；直接退出：5 秒内点两次 ✕。",
            ),
            &close_labels,
            close_idx,
            240.0,
        ) {
            let next = if new == 1 {
                CloseAction::Exit
            } else {
                CloseAction::Tray
            };
            if next != cfg.close_action {
                r_out.set_close_action = Some(next);
            }
        }
        if cfg.close_action == CloseAction::Tray && !cx.tray_ready {
            warning_box(
                ui,
                crate::lang::l(
                    "托盘当前不可用（图标没能注册）：关闭面板会变成「直接退出」。把程序放到普通文件夹后点「重试托盘图标」；仍不行就切换成「直接退出」，避免误以为驻留。",
                ),
            );
            let b = Button::new(crate::lang::l("重试托盘图标"))
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH)
                .icon(Glyph::Icon(lucide::REFRESH_CW));
            if ui.add(b).clicked() {
                r_out.retry_tray = true;
            }
            ui.add_space(6.0);
        }
        note(ui, crate::lang::l("Win11 默认把新托盘图标收进 ^ 折叠区；可打开任务栏设置把它打开，或再次启动 Lexideck 唤回面板。"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let taskbar = Button::new(crate::lang::l("打开任务栏设置"))
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH)
                .icon(Glyph::Icon(lucide::SETTINGS_2));
            if ui.add(taskbar).clicked() {
                r_out.open_taskbar_settings = true;
            }
            let quit = Button::new(crate::lang::l("退出 Lexideck"))
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH)
                .icon(Glyph::Icon(lucide::POWER));
            if ui.add(quit).clicked() {
                r_out.quit_now = true;
            }
        });
        divider(ui);

        // Vsync
        let vs_idx = if cfg.vsync { 0 } else { 1 };
        let vs_labels = [
            crate::lang::l("跟随显示器（默认）"),
            crate::lang::l("不限帧（最快）"),
        ];
        if let Some(new) = setting_tabs(
            ui,
            crate::lang::l("动画流畅度"),
            crate::lang::l(
                "帧率上限：跟随显示器更稳、更省资源；不限帧更流畅但占用更高。重启程序后生效。",
            ),
            &vs_labels,
            vs_idx,
            268.0,
        ) {
            let want = new == 0;
            if want != cfg.vsync {
                cfg.vsync = want;
                r_out.changed = true;
                r_out.status_msg = Some(crate::lang::l("动画流畅度已更改 · 重启程序后生效").into());
            }
        }
        divider(ui);

        // Autostart (registry truth)
        if panel.autostart.is_none() {
            panel.autostart = Some(autostart::query());
        }
        let st = panel.autostart.clone().unwrap_or(autostart::State::Off);
        let on = !matches!(st, autostart::State::Off | autostart::State::Unknown(_));
        let desc = match &st {
            autostart::State::On => crate::lang::l("已开启：登录这台机器后自动启动（登记的是当前程序位置）").to_string(),
            autostart::State::Off if cfg.autostart => crate::lang::l("未开启 —— 设置文件里记的是「开启」，但注册表里没有这一项（多半被安全软件清过）。拨一下开关重新登记。").to_string(),
            autostart::State::Off => crate::lang::l("未开启：开机后要手动打开 Lexideck").to_string(),
            autostart::State::Stale(p) => crate::lang::tf("已开启，但指向的是旧位置：{p}", &[("p", p)]),
            autostart::State::Unknown(e) => crate::lang::tf("读不到启动项：{e}", &[("e", e)]),
        };
        if let Some(next) = setting_switch(ui, crate::lang::l("开机自启动"), &desc, on) {
            r_out.set_autostart = Some(next);
            panel.autostart = None;
        }
        if matches!(st, autostart::State::Stale(_)) {
            ui.add_space(4.0);
            let b = Button::new(crate::lang::l("重写为当前位置"))
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH)
                .icon(Glyph::Icon(lucide::ROTATE_CCW));
            if ui.add(b).clicked() {
                r_out.set_autostart = Some(true);
                panel.autostart = None;
            }
            note(
                ui,
                crate::lang::l("把启动项改为当前程序位置（移动过程序文件夹后点这里）"),
            );
        }
        note(ui, crate::lang::l("自启动只在登录后把程序拉起来，卡片照常按今天该显示的词上屏；把启动项里这一条删掉就等于关闭。教室一体机如果被组排期挡着，这一项会写不进去，面板会如实报错。"));
        note(
            ui,
            crate::lang::l("单实例 · 重复启动不会新建窗口，将唤回已有窗口。"),
        );
        let _ = panel;
    });
}

fn set_level(cfg: &mut Config, top: bool, r_out: &mut ControlResult) {
    cfg.layer = if top { Layer::Top } else { Layer::Bottom };
    r_out.changed = true;
    r_out.style_changed = true;
}

fn set_passthrough(cfg: &mut Config, on: bool, r_out: &mut ControlResult) {
    cfg.passthrough = on;
    r_out.changed = true;
    r_out.style_changed = true;
}

// ───────────────────────── Right column ─────────────────────────

fn right_column(ui: &mut Ui, cfg: &Config, cx: &Ctx) {
    session_card(ui, cfg, cx);
    ui.add_space(12.0);
    about_card(ui, cx);
    ui.add_space(12.0);
    diagnostics_card(ui, cx);
}

fn session_card(ui: &mut Ui, cfg: &Config, cx: &Ctx) {
    let p = pal();
    card(ui, |ui| {
        card_title(ui, crate::lang::l("当前会话"), "CURRENT SESSION", None);
        let kind = ThemeKind::parse(&cfg.theme);
        let mode = if cx.screen_auto {
            crate::lang::l("按今日展示")
        } else {
            crate::lang::l("手动展示")
        };
        let rows: Vec<(&str, String)> = vec![
            (crate::lang::l("主题"), shell::theme_label(kind)),
            (
                crate::lang::l("界面轮廓"),
                format!(
                    "{} · {}",
                    crate::lang::l(cfg.corner_style.label()),
                    if cfg.corner_style == CornerStyle::Rounded {
                        "ROUNDED"
                    } else {
                        "SQUARE"
                    }
                ),
            ),
            (
                crate::lang::l("界面语言"),
                if cfg.lang == "en" {
                    "English".into()
                } else {
                    "简体中文".into()
                },
            ),
            (
                crate::lang::l("已选入词表"),
                crate::lang::tf(
                    "{sel} / {total} 条",
                    &[("sel", &cx.selected), ("total", &cx.total_entries)],
                ),
            ),
            (
                crate::lang::l("已上屏"),
                crate::lang::tf("{n} 张 · {mode}", &[("n", &cx.shown), ("mode", &mode)]),
            ),
            (
                crate::lang::l("统一字号"),
                format!("{:.2}×", cfg.font_scale),
            ),
            (
                crate::lang::l("卡片层级"),
                crate::lang::l(if cfg.layer == Layer::Top {
                    "置顶"
                } else {
                    "置底（默认）"
                })
                .to_string(),
            ),
            (
                crate::lang::l("鼠标穿透"),
                crate::lang::l(if cfg.passthrough {
                    "穿透"
                } else {
                    "不穿透（默认）"
                })
                .to_string(),
            ),
            (
                crate::lang::l("关闭窗口时"),
                crate::lang::l(if cfg.close_action == CloseAction::Tray {
                    "驻留托盘（默认）"
                } else {
                    "直接退出"
                })
                .to_string(),
            ),
        ];
        for (k, v) in rows {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            let painter = ui.painter();
            let kf = f_cn(11.2);
            let vf = f_cn(11.2);
            let kh = measure(painter, k, kf.clone(), p.text_muted).y;
            kit::vline(painter, rect.left() + 2.0, rect, k, kf, p.text_muted);
            let _ = kh;
            let v_el = elide(
                painter,
                &v,
                vf.clone(),
                p.text,
                (rect.width() - 122.0).max(60.0),
            );
            let vw = measure(painter, &v_el, vf.clone(), p.text);
            kit::vline(painter, rect.right() - 2.0 - vw.x, rect, &v_el, vf, p.text);
            kit::hline(
                painter,
                rect.left() + 2.0,
                rect.right() - 2.0,
                rect.bottom() - 1.0,
                p.line_soft,
            );
        }
    });
}

fn about_card(ui: &mut Ui, cx: &Ctx) {
    let p = pal();
    card(ui, |ui| {
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
        let painter = ui.painter().clone();
        let mark = Rect::from_min_size(header.min + vec2(0.0, 4.0), vec2(42.0, 42.0));
        painter.rect_filled(mark, r(11), p.accent);
        kit::centered_text(&painter, mark, "L", f_display_bold(25.0), p.on_accent);
        line(
            &painter,
            pos2(mark.right() + 12.0, header.top() + 3.0),
            "Lexideck",
            f_display_bold(24.0),
            p.text,
        );
        tracked(
            &painter,
            pos2(mark.right() + 13.5, header.top() + 34.0),
            "CONTROL DECK · v0.2.1",
            f_mono(8.5),
            p.text_muted,
            0.9,
        );
        ui.add_space(10.0);
        ui.add(
            Label::new(
                RichText::new(crate::lang::l("轻量显示，专注课堂。"))
                    .font(f_cn_bold(13.8))
                    .color(p.text),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.add(
            Label::new(
                RichText::new(crate::lang::tf(
                    "真实数据控制面板 · 主库 {lib} · {n} 条词条。所有设置、排期与勾选都来自本机文件。",
                    &[("lib", &cx.lib_label), ("n", &cx.total_entries)],
                ))
                .font(f_cn(11.2))
                .color(p.text_muted),
            )
            .wrap()
            .selectable(false),
        );
        ui.add_space(10.0);
        let specs = [
            ("RENDER", "eframe / egui 0.38.1 · glow"),
            ("COMPONENTS", "shadcn-egui 0.10.1 · nova"),
            (
                "TYPE",
                "Bahnschrift · Microsoft YaHei · Segoe UI · Consolas",
            ),
            (
                "ASSETS",
                crate::lang::l("Windows 系统字体；不打包字体、不联网"),
            ),
        ];
        for (k, v) in specs {
            let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
            let painter = ui.painter();
            tracked(
                painter,
                pos2(rr.left() + 1.0, rr.top() + 7.0),
                k,
                f_mono(8.2),
                p.accent_text,
                0.8,
            );
            let v_el = elide(
                painter,
                v,
                f_cn(10.5),
                p.text_muted,
                (rr.width() - 86.0).max(60.0),
            );
            let vw = measure(painter, &v_el, f_cn(10.5), p.text_muted);
            line(
                painter,
                pos2(rr.right() - 1.0 - vw.x, rr.top() + 5.0),
                &v_el,
                f_cn(10.5),
                p.text_muted,
            );
        }
        note(
            ui,
            crate::lang::l(
                "主题与轮廓即时应用于控制面板；浮窗词卡仍使用各自的主题配色与原有直角版式。",
            ),
        );
    });
}

fn diagnostics_card(ui: &mut Ui, cx: &Ctx) {
    let p = pal();
    card(ui, |ui| {
        card_title(ui, crate::lang::l("解析与校验"), "DIAGNOSTICS", None);
        let (line_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let painter = ui.painter().clone();
        let ok = cx.warns.is_empty();
        let (dot_col, text) = if ok {
            (
                p.success,
                crate::lang::l("词库读取正常 · 没有解析警告").to_string(),
            )
        } else {
            (
                p.warn,
                crate::lang::tf("有 {n} 条解析提示", &[("n", &cx.warns.len())]),
            )
        };
        kit::dot(
            &painter,
            pos2(line_rect.left() + 5.0, line_rect.top() + 12.0),
            3.2,
            dot_col,
        );
        line(
            &painter,
            pos2(line_rect.left() + 15.0, line_rect.top() + 4.0),
            &text,
            f_cn(11.2),
            if ok { p.text_secondary } else { p.warn },
        );
        let (tr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let painter = ui.painter();
        kit::dot(
            painter,
            pos2(tr.left() + 5.0, tr.top() + 11.0),
            3.0,
            if cx.tray_ready { p.success } else { p.warn },
        );
        let tray = if cx.tray_ready {
            crate::lang::l("托盘图标就绪 · 关闭窗口可按设定驻留或退出")
        } else {
            crate::lang::l("托盘图标尚未就绪 · 关闭行为见上方提示")
        };
        line(
            painter,
            pos2(tr.left() + 15.0, tr.top() + 3.0),
            tray,
            f_cn(10.8),
            p.text_muted,
        );
        for w in cx.warns.iter().take(6) {
            let s = elide(
                ui.painter(),
                w,
                f_cn(10.5),
                p.warn,
                ui.available_width() - 8.0,
            );
            ui.add(
                Label::new(
                    RichText::new(format!("· {s}"))
                        .font(f_cn(10.5))
                        .color(p.warn),
                )
                .wrap(),
            );
            ui.add_space(3.0);
        }
        if cx.warns.len() > 6 {
            note(
                ui,
                &crate::lang::tf("…还有 {n} 条提示", &[("n", &(cx.warns.len() - 6))]),
            );
        }
    });
}
