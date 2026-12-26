//! 卡片页：真实上屏队列 + 第一张上屏卡片的实时预览 + 内容来源/字号控制。

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, Label, Layout, Rect, RichText, ScrollArea,
    Sense, Stroke, Ui, Vec2,
};
use shadcn_egui::components::button::{Button, ButtonVariant};
use shadcn_egui::components::icon::Glyph;
use shadcn_egui::components::slider::Slider;
use shadcn_egui::components::tabs::Tabs;
use shadcn_egui::icons::lucide;

use super::appearance::{
    self, f_cn, f_cn_bold, f_display, f_display_bold, f_mono, f_ui, f_ui_bold, pal, r, BTN_ICON,
    BTN_TOUCH, SLIDER_DECK, TABS_DECK,
};
use super::kit::{self, elide, line, measure, tracked};
use super::motion;
use super::shell;
use super::{CardRow, ControlResult, Ctx, PanelTab, PreviewCard};
use crate::config::Config;

pub(super) const FONT_MIN: f32 = 0.5;
pub(super) const FONT_MAX: f32 = 1.4;
pub(super) const FONT_DEF: f32 = 0.70;
pub(super) const FONT_STEP: f32 = 0.05;
const CONTROLS_H: f32 = 260.0;
const QUEUE_ROW_H: f32 = 48.0;

/// 字号步进：0.05 一档、两位小数、范围内钳位；超范围只做邻近步进（不瞬移回边界）。
pub(super) fn font_step(cur: f32, dir: i32) -> f32 {
    let next = ((cur + dir as f32 * FONT_STEP) * 20.0).round() / 20.0;
    next.clamp(FONT_MIN, FONT_MAX)
}

pub(super) fn draw(
    ui: &mut Ui,
    content: Rect,
    cfg: &mut Config,
    cx: &Ctx,
    r_out: &mut ControlResult,
) {
    let painter = ui.painter().clone();
    let p = pal();
    // Header and its primary action.
    let reserved = if crate::lang::current() == crate::lang::Lang::En {
        232.0
    } else {
        174.0
    };
    let body_y = shell::paint_header(ui, content, PanelTab::Cards, reserved);
    shell::show_header_actions(ui, content, reserved, |ui| {
        let b = Button::new(crate::lang::l("按今日展示"))
            .variant(ButtonVariant::Default)
            .size(BTN_TOUCH)
            .icon(Glyph::Icon(lucide::CALENDAR_CHECK));
        let resp = ui.add(b);
        if resp.clicked() {
            r_out.set_screen_auto = Some(true);
            motion::start_burst(ui, ui.id().with("cards-apply-sweep"));
        }
        if let Some(t) = motion::burst_t(ui, ui.id().with("cards-apply-sweep"), motion::SWEEP) {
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
    let _ = painter;

    if body.width() >= 720.0 {
        let gap = 14.0;
        let right_w = (body.width() * 0.36).clamp(300.0, 392.0);
        let left_w = body.width() - right_w - gap;
        let left = Rect::from_min_size(body.min, vec2(left_w, body.height()));
        let right = Rect::from_min_max(pos2(body.right() - right_w, body.top()), body.max);
        draw_stage(ui, left, cfg, cx);
        draw_controls(
            ui,
            Rect::from_min_size(right.min, vec2(right.width(), CONTROLS_H)),
            cfg,
            cx,
            r_out,
        );
        let queue = Rect::from_min_max(
            pos2(right.left(), right.top() + CONTROLS_H + 12.0),
            right.max,
        );
        if queue.height() >= 70.0 {
            draw_queue(ui, queue, cx, None);
        }
    } else {
        // 极窄/较低窗口：单列整页滚动，预览不挤压控制项。
        kit::child(ui, body, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical()
                .id_salt("lexideck-cards-page-column")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(body.width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let stage_h = (body.width() * 0.62).clamp(280.0, 430.0);
                    let (stage, _) =
                        ui.allocate_exact_size(vec2(body.width(), stage_h), Sense::hover());
                    draw_stage(ui, stage, cfg, cx);
                    ui.add_space(12.0);
                    let (controls, _) =
                        ui.allocate_exact_size(vec2(body.width(), CONTROLS_H), Sense::hover());
                    draw_controls(ui, controls, cfg, cx, r_out);
                    ui.add_space(12.0);
                    let rows = cx.card_rows.len();
                    let queue_h = (52.0 + rows.max(1) as f32 * QUEUE_ROW_H + 12.0).min(520.0);
                    let (queue, _) =
                        ui.allocate_exact_size(vec2(body.width(), queue_h), Sense::hover());
                    draw_queue(ui, queue, cx, Some(queue_h));
                    ui.add_space(8.0);
                });
        });
    }
}

// ───────────────────────── Stage / preview ─────────────────────────

fn corner_marks(painter: &egui::Painter, rect: Rect, color: Color32) {
    let len = 12.0;
    let stroke = Stroke::new(1.0, color);
    let r = rect.shrink(10.0);
    for (cx, cy, sx, sy) in [
        (r.left(), r.top(), 1.0, 1.0),
        (r.right(), r.top(), -1.0, 1.0),
        (r.left(), r.bottom(), 1.0, -1.0),
        (r.right(), r.bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([pos2(cx, cy), pos2(cx + sx * len, cy)], stroke);
        painter.line_segment([pos2(cx, cy), pos2(cx, cy + sy * len)], stroke);
    }
}

fn draw_stage(ui: &mut Ui, rect: Rect, cfg: &Config, cx: &Ctx) {
    let p = pal();
    let painter = ui.painter().clone();
    painter.rect_filled(rect, r(18), p.stage);
    painter.rect_stroke(
        rect,
        r(18),
        Stroke::new(1.0, p.stage_line),
        egui::StrokeKind::Inside,
    );
    // Low-contrast blueprint dots: COMMAND DECK's grid, softened for LATTICE.
    let mut x = rect.left() + 22.0;
    while x < rect.right() - 16.0 {
        let mut y = rect.top() + 46.0;
        while y < rect.bottom() - 14.0 {
            painter.circle_filled(pos2(x, y), 0.8, p.stage_grid);
            y += 24.0;
        }
        x += 24.0;
    }
    corner_marks(&painter, rect, p.stage_line);

    let hx = rect.left() + 22.0;
    let hy = rect.top() + 17.0;
    let preview_pulse = motion::change_pulse(
        ui,
        ui.id().with("cards-live-pulse"),
        motion::text_key(cx.preview.map(|pv| pv.word.as_str()).unwrap_or("")),
        motion::POP,
    );
    if preview_pulse > 0.002 {
        painter.circle_filled(
            pos2(hx + 3.0, hy + 7.0),
            3.0 + 8.0 * preview_pulse,
            motion::fade(p.accent, 0.24 * (1.0 - preview_pulse)),
        );
    }
    kit::dot(
        &painter,
        pos2(hx + 3.0, hy + 7.0),
        3.0 + 0.4 * preview_pulse,
        p.accent,
    );
    let en = tracked(
        &painter,
        pos2(hx + 14.0, hy + 1.0),
        "LIVE PREVIEW",
        f_display(9.5),
        p.accent_text,
        1.45,
    );
    line(
        &painter,
        pos2(hx + 14.0 + en.x + 9.0, hy - 1.0),
        crate::lang::l("实时预览"),
        f_cn(11.6),
        p.text_secondary,
    );
    let preview = cx.preview;
    let info = if let Some(pv) = preview {
        format!(
            "{:.2}× · {}/{} {}",
            cfg.font_scale,
            pv.visible_sections(),
            pv.present_sections().max(1),
            crate::lang::l("区块")
        )
    } else {
        format!("{:.2}× · {}", cfg.font_scale, crate::lang::l("等待上屏"))
    };
    let iw = kit::tracked_size(&painter, &info, f_mono(9.2), p.text_secondary, 0.15);
    tracked(
        &painter,
        pos2(rect.right() - 22.0 - iw.x, hy + 1.0),
        &info,
        f_mono(9.2),
        p.text_secondary,
        0.15,
    );

    let Some(pv) = preview else {
        draw_empty_preview(&painter, rect, p);
        return;
    };
    let avail = Rect::from_min_max(
        pos2(rect.left() + 22.0, rect.top() + 48.0),
        pos2(rect.right() - 22.0, rect.bottom() - 18.0),
    );
    if avail.width() < 80.0 || avail.height() < 80.0 {
        return;
    }
    let card_w = (avail.width() * 0.88)
        .clamp(260.0, 700.0)
        .min(avail.width());
    let card = Rect::from_min_size(
        pos2(avail.center().x - card_w / 2.0, avail.top()),
        vec2(card_w, avail.height()),
    );
    // Slight lift without a blur pass: two low-alpha outlines, then the card itself.
    painter.rect_filled(
        card.translate(vec2(0.0, 2.0)),
        CornerRadius::same(2),
        Color32::from_black_alpha(20),
    );
    painter.rect_filled(card, CornerRadius::same(2), p.preview_card);
    painter.rect_stroke(
        card,
        CornerRadius::same(2),
        Stroke::new(1.0, p.preview_line),
        egui::StrokeKind::Inside,
    );
    let bar_w = 9.0_f32.min((card.width() * 0.035).max(5.0));
    let bar = Rect::from_min_max(pos2(card.right() - bar_w, card.top()), card.max);
    let (bar_color, bar_fg) = appearance::preview_bar_colors(&p);
    painter.rect_filled(bar, CornerRadius::ZERO, bar_color);
    // tiny card ticks near the bar (echoes the real float card's little markers)
    painter.rect_filled(
        Rect::from_min_size(
            pos2(card.right() - bar_w + 2.0, card.top() + 14.0),
            vec2(5.0, 2.0),
        ),
        CornerRadius::ZERO,
        bar_fg.gamma_multiply(0.75),
    );

    let pad_l = 27.0_f32.min(card.width() * 0.07).max(15.0);
    let pad_r = bar_w + 18.0_f32.min(card.width() * 0.05);
    let inner = Rect::from_min_max(
        pos2(card.left() + pad_l, card.top() + 18.0),
        pos2(card.right() - pad_r - 10.0, card.bottom() - 12.0),
    );
    if inner.width() < 60.0 || inner.height() < 40.0 {
        return;
    }
    let z = (cfg.font_scale / FONT_DEF).clamp(0.62, 2.1);
    let word_enter = motion::keyed_enter(
        ui,
        ui.id().with("cards-preview-enter"),
        motion::text_key(&pv.word),
        motion::STATE,
    );
    kit::child(ui, inner, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ScrollArea::vertical()
            .id_salt("lexideck-card-preview-scroll")
            .auto_shrink([false, false])
            .max_height(inner.height())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                if word_enter < 0.999 {
                    ui.multiply_opacity((0.40 + 0.60 * word_enter).clamp(0.05, 1.0));
                }
                preview_body(ui, pv, z, p);
            });
    });
}

fn draw_empty_preview(painter: &egui::Painter, rect: Rect, p: super::appearance::DeckPalette) {
    let center = pos2(rect.center().x, rect.center().y + 16.0);
    let box_rect = Rect::from_center_size(pos2(center.x, center.y - 44.0), vec2(48.0, 48.0));
    painter.rect_filled(box_rect, r(13), p.preview_soft);
    kit::icon_centered(
        painter,
        box_rect.center(),
        23.0,
        &lucide::WALLET_CARDS,
        p.preview_accent,
    );
    kit::centered_text(
        painter,
        Rect::from_center_size(pos2(center.x, center.y + 4.0), vec2(rect.width(), 26.0)),
        crate::lang::l("暂无上屏卡片"),
        f_cn_bold(16.5),
        p.text,
    );
    let body = crate::lang::l("在词表勾选词条并立即展示，或等待今日排期自动上屏。");
    kit::centered_text(
        painter,
        Rect::from_center_size(pos2(center.x, center.y + 30.0), vec2(rect.width(), 22.0)),
        &elide(
            painter,
            body,
            f_cn(12.0),
            p.text_secondary,
            rect.width() - 56.0,
        ),
        f_cn(12.0),
        p.text_secondary,
    );
}

fn preview_kicker(ui: &mut Ui, en: &str, cn: &str, p: &super::appearance::DeckPalette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter();
    let y = rect.top() + 4.0;
    painter.rect_filled(
        Rect::from_min_size(pos2(rect.left(), y + 2.0), vec2(2.0, 9.0)),
        r(1),
        p.preview_accent,
    );
    let en_w = tracked(
        painter,
        pos2(rect.left() + 7.0, y),
        en,
        f_display(8.8),
        p.preview_accent,
        1.15,
    );
    line(
        painter,
        pos2(rect.left() + 7.0 + en_w.x + 7.0, y - 1.0),
        cn,
        f_cn(10.2),
        p.preview_muted,
    );
}

fn preview_body(ui: &mut Ui, pv: &PreviewCard, z: f32, p: super::appearance::DeckPalette) {
    // Tiny header overline.
    let head_h = (16.0 * z.clamp(0.85, 1.35)).max(16.0);
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), head_h), Sense::hover());
    let painter = ui.painter();
    tracked(
        painter,
        pos2(head.left(), head.top()),
        "LEXIDECK · VOCAB CARD",
        f_mono(8.2),
        p.preview_muted,
        0.9,
    );
    let right = format!("CARD 01 / {}", pv.source);
    let rw = measure(painter, &right, f_mono(8.2), p.preview_muted).x;
    let shown = elide(
        painter,
        &right,
        f_mono(8.2),
        p.preview_muted,
        (head.width() * 0.46).max(80.0),
    );
    let sw = measure(painter, &shown, f_mono(8.2), p.preview_muted).x;
    let _ = rw;
    line(
        painter,
        pos2(head.right() - sw, head.top()),
        &shown,
        f_mono(8.2),
        p.preview_muted,
    );
    ui.add_space(9.0 * z.clamp(0.85, 1.25));

    // Word title.
    ui.add(
        Label::new(
            RichText::new(&pv.word)
                .font(f_display_bold(42.0 * z))
                .color(p.preview_fg),
        )
        .wrap(),
    );
    if !pv.range_label.is_empty() || !pv.source.is_empty() {
        let meta = if pv.range_label.is_empty() {
            pv.source.clone()
        } else {
            format!("{} · {}", pv.range_label, pv.source)
        };
        ui.add_space(2.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        let shown = elide(ui.painter(), &meta, f_cn(10.0), p.preview_muted, r.width());
        line(
            ui.painter(),
            pos2(r.left(), r.top()),
            &shown,
            f_cn(10.0),
            p.preview_muted,
        );
    }
    ui.add_space(12.0 * z.clamp(0.85, 1.2));

    let hidden = |k: &str| pv.is_hidden(k);
    if !pv.senses.is_empty() && !hidden("senses") {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(7.0, 3.0);
            for (i, (pos, meaning)) in pv.senses.iter().enumerate() {
                if !pos.is_empty() {
                    ui.label(
                        RichText::new(pos)
                            .font(f_ui_bold(15.0 * z))
                            .color(p.preview_accent),
                    );
                }
                let size = if i == 0 { 16.2 * z } else { 14.5 * z };
                let col = if i == 0 { p.preview_fg } else { p.preview_fg };
                ui.label(RichText::new(meaning).font(f_cn(size)).color(col));
            }
        });
        ui.add_space(14.0 * z.clamp(0.85, 1.15));
    }

    // Forms
    if let Some(forms) = &pv.forms {
        if !hidden("forms") {
            preview_kicker(ui, "FORMS", crate::lang::l("变形"), &p);
            ui.add(
                Label::new(
                    RichText::new(forms)
                        .font(f_ui(13.4 * z))
                        .color(p.preview_fg),
                )
                .wrap(),
            );
            ui.add_space(10.0 * z.clamp(0.85, 1.2));
        }
    }
    // Derivations
    if !pv.derivations.is_empty() && !hidden("derivations") {
        preview_kicker(ui, "RELATED WORDS", crate::lang::l("同根词"), &p);
        for (word, meaning) in &pv.derivations {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
                ui.label(
                    RichText::new(word)
                        .font(f_ui_bold(12.8 * z))
                        .color(p.preview_accent),
                );
                if !meaning.is_empty() {
                    ui.label(
                        RichText::new(meaning)
                            .font(f_cn(12.6 * z))
                            .color(p.preview_fg),
                    );
                }
            });
            ui.add_space(3.0);
        }
        ui.add_space(9.0 * z.clamp(0.85, 1.2));
    }
    // Phrases
    if !pv.phrases.is_empty() && !hidden("phrases") {
        preview_kicker(ui, "COLLOCATIONS", crate::lang::l("短语"), &p);
        for (text, meaning) in &pv.phrases {
            let mut s = text.clone();
            if !meaning.is_empty() {
                s.push_str("  ·  ");
                s.push_str(meaning);
            }
            ui.add(Label::new(RichText::new(s).font(f_cn(12.8 * z)).color(p.preview_fg)).wrap());
            ui.add_space(3.5);
        }
        ui.add_space(8.0 * z.clamp(0.85, 1.2));
    }
    // Sentences
    if !pv.sentences.is_empty() && !hidden("sentences") {
        preview_kicker(ui, "EXAMPLES", crate::lang::l("例句"), &p);
        for (en, zh) in &pv.sentences {
            ui.add(Label::new(RichText::new(en).font(f_ui(13.4 * z)).color(p.preview_fg)).wrap());
            if !zh.is_empty() {
                ui.add_space(2.0);
                ui.add(
                    Label::new(
                        RichText::new(zh)
                            .font(f_cn(12.2 * z))
                            .color(p.preview_muted),
                    )
                    .wrap(),
                );
            }
            ui.add_space(7.0);
        }
        ui.add_space(5.0 * z.clamp(0.85, 1.2));
    }
    // Note
    if !pv.note.is_empty() && !hidden("note") {
        preview_kicker(ui, "TEACHER'S NOTE", crate::lang::l("备注"), &p);
        let w = ui.available_width().max(80.0);
        let g = ui.painter().layout(
            pv.note.clone(),
            f_cn(12.2 * z),
            p.preview_muted,
            (w - 28.0).max(60.0),
        );
        let h = g.size().y + 16.0;
        let (rct, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rct, r(5), p.preview_soft);
        painter.rect_filled(
            Rect::from_min_size(pos2(rct.left(), rct.top()), vec2(3.0, h)),
            r(1),
            p.preview_accent,
        );
        painter.galley(pos2(rct.left() + 13.0, rct.top() + 8.0), g, p.preview_muted);
        ui.add_space(8.0);
    }
    ui.add_space(4.0);
}

// ───────────────────────── Controls ─────────────────────────

fn draw_controls(ui: &mut Ui, rect: Rect, cfg: &mut Config, cx: &Ctx, r_out: &mut ControlResult) {
    let p = pal();
    let painter = ui.painter().clone();
    let x0 = rect.left() + 16.0;
    let right = rect.right() - 16.0;
    let top = rect.top();
    kit::paint_card(&painter, rect, 16);

    // Source selector: title + caption on one row, then a full-width segmented control.
    let source_title = crate::lang::l("内容来源");
    let source_tw = line(
        &painter,
        pos2(x0, top + 14.0),
        source_title,
        f_cn_bold(14.2),
        p.text,
    );
    if rect.width() >= 340.0 {
        let helper = if cx.screen_auto {
            crate::lang::l("按今日排期自动匹配")
        } else {
            crate::lang::l("当前展示上屏批次")
        };
        let hx = x0 + source_tw.x + 10.0;
        let helper = elide(
            &painter,
            helper,
            f_cn(10.5),
            p.text_muted,
            (right - hx).max(0.0),
        );
        line(
            &painter,
            pos2(hx, top + 18.0),
            &helper,
            f_cn(10.5),
            p.text_muted,
        );
    }
    let narrow = rect.width() < 340.0;
    let tabs_w = (right - x0).max(140.0);
    let tabs_rect = Rect::from_min_size(pos2(x0, top + 39.0), vec2(tabs_w, 44.0));
    let labels = [
        crate::lang::l("今日排期").to_string(),
        crate::lang::l("手动调试").to_string(),
    ];
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut idx = if cx.screen_auto { 0usize } else { 1usize };
    let before = idx;
    kit::child(ui, tabs_rect, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add(
            Tabs::new(&mut idx, &label_refs)
                .variant(TABS_DECK)
                .width(tabs_w),
        );
    });
    if idx != before {
        r_out.set_screen_auto = Some(idx == 0);
    }
    kit::hline(&painter, x0, right, top + 96.0, p.line_soft);

    // Font size heading + live readout.
    let fs_title = crate::lang::l("字号");
    let fs_tw = line(
        &painter,
        pos2(x0, top + 108.0),
        fs_title,
        f_cn_bold(14.2),
        p.text,
    );
    // 点 A−/A+ 或拖动 Slider 时，读数以短缓动追上真实字号；预览始终按真实字号立即排版。
    let live_scale = motion::tween(
        ui,
        ui.id().with("cards-scale-readout"),
        cfg.font_scale,
        motion::HOVER,
    );
    let pop = motion::change_pulse(
        ui,
        ui.id().with("cards-scale-pop"),
        (cfg.font_scale * 20.0).round() as u64,
        motion::POP,
    );
    let val = format!("{:.2}×", live_scale);
    let val_color = motion::mix(p.text, p.accent_text, 0.50 * pop);
    let vw = measure(&painter, &val, f_display_bold(32.0), val_color);
    line(
        &painter,
        pos2(right - vw.x, top + 100.0 - 1.4 * pop),
        &val,
        f_display_bold(32.0),
        val_color,
    );
    let sub_x = x0 + fs_tw.x + 10.0;
    let sub_max = right - vw.x - 8.0 - sub_x;
    if sub_max > 42.0 {
        let sub = elide(
            &painter,
            crate::lang::l("统一作用于所有浮窗词卡"),
            f_cn(10.5),
            p.text_muted,
            sub_max,
        );
        line(
            &painter,
            pos2(sub_x, top + 113.0),
            &sub,
            f_cn(10.5),
            p.text_muted,
        );
    }

    // A− / Slider / A+.
    let ctrl_y = top + 146.0;
    let minus = Rect::from_min_size(pos2(x0, ctrl_y), vec2(56.0, 44.0));
    let plus = Rect::from_min_size(pos2(right - 56.0, ctrl_y), vec2(56.0, 44.0));
    let slider = Rect::from_min_max(
        pos2(minus.right() + 8.0, ctrl_y),
        pos2(plus.left() - 8.0, ctrl_y + 44.0),
    );
    let can_minus = cfg.font_scale > FONT_MIN + 1e-4;
    let can_plus = cfg.font_scale < FONT_MAX - 1e-4;
    let minus_clicked = kit::child(ui, minus, Layout::top_down_justified(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_enabled(
            can_minus,
            Button::new("A−")
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH),
        )
        .clicked()
    });
    let plus_clicked = kit::child(ui, plus, Layout::top_down_justified(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_enabled(
            can_plus,
            Button::new("A+")
                .variant(ButtonVariant::Outline)
                .size(BTN_TOUCH),
        )
        .clicked()
    });
    if minus_clicked {
        cfg.font_scale = font_step(cfg.font_scale, -1);
        r_out.changed = true;
    }
    if plus_clicked {
        cfg.font_scale = font_step(cfg.font_scale, 1);
        r_out.changed = true;
    }
    let slider_w = slider.width();
    if slider_w > 60.0 {
        let mut v = cfg.font_scale;
        let changed = kit::child(ui, slider, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.add(
                Slider::new(&mut v, FONT_MIN..=FONT_MAX)
                    .step(FONT_STEP)
                    .label(crate::lang::l("卡片字号"))
                    .variant(SLIDER_DECK),
            )
            .changed()
        });
        if changed && (v - cfg.font_scale).abs() > 1e-4 {
            cfg.font_scale = ((v * 20.0).round() / 20.0).clamp(FONT_MIN, FONT_MAX);
            r_out.changed = true;
        }
    }

    // Footer: range hint + reset ghost button.
    let hint = crate::lang::l("步进 0.05× · 范围 0.50–1.40×");
    line(
        &painter,
        pos2(x0, top + 212.0),
        hint,
        f_cn(10.5),
        p.text_muted,
    );
    let reset_w = (if narrow { 44.0_f32 } else { 142.0_f32 }).min(rect.width() - 32.0);
    let reset = Rect::from_min_size(pos2(right - reset_w, top + 202.0), vec2(reset_w, 44.0));
    let can_reset = (cfg.font_scale - FONT_DEF).abs() > 1e-3;
    let reset_clicked = kit::child(ui, reset, Layout::top_down_justified(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let resp = ui.add_enabled(
            can_reset,
            Button::new(crate::lang::l("复位 0.70×"))
                .variant(ButtonVariant::Ghost)
                .size(if narrow { BTN_ICON } else { BTN_TOUCH })
                .icon(Glyph::Icon(lucide::ROTATE_CCW)),
        );
        resp.on_hover_text(crate::lang::l("复位 0.70×")).clicked()
    });
    if reset_clicked {
        cfg.font_scale = FONT_DEF;
        r_out.changed = true;
    }
}

// ───────────────────────── On-air queue ─────────────────────────

fn draw_queue(ui: &mut Ui, rect: Rect, cx: &Ctx, fixed_height: Option<f32>) {
    let p = pal();
    let painter = ui.painter().clone();
    kit::paint_card(&painter, rect, 16);
    let x0 = rect.left() + 16.0;
    let right = rect.right() - 16.0;
    line(
        &painter,
        pos2(x0, rect.top() + 13.0),
        crate::lang::l("上屏队列"),
        f_cn_bold(14.2),
        p.text,
    );
    let en = "ON AIR QUEUE";
    let ew = kit::tracked_size(&painter, en, f_display(8.6), p.text_faint, 1.25);
    tracked(
        &painter,
        pos2(right - ew.x, rect.top() + 17.0),
        en,
        f_display(8.6),
        p.text_faint,
        1.25,
    );
    let count = format!("{} {}", cx.card_rows.len(), crate::lang::l("张"));
    let cw = measure(&painter, &count, f_cn_bold(10.8), p.accent_text).x;
    let chip = Rect::from_min_size(
        pos2(right - ew.x - 10.0 - cw - 14.0, rect.top() + 10.0),
        vec2(cw + 14.0, 22.0),
    );
    kit::paint_pill(&painter, chip, p.accent_soft, None, p.accent_text, &count);
    kit::hline(
        &painter,
        rect.left() + 10.0,
        rect.right() - 10.0,
        rect.top() + 42.0,
        p.line_soft,
    );

    let list = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top() + 45.0),
        pos2(rect.right() - 6.0, rect.bottom() - 4.0),
    );
    if list.height() < 20.0 {
        return;
    }
    if cx.card_rows.is_empty() {
        kit::centered_text(
            &painter,
            list,
            crate::lang::l("暂无上屏卡片"),
            f_cn(12.0),
            p.text_muted,
        );
        return;
    }
    let max_h = fixed_height.unwrap_or(list.height());
    let _ = max_h;
    kit::child(ui, list, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt("lexideck-card-queue-scroll")
            .auto_shrink([false, false])
            .max_height(list.height())
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let width = ui.available_width();
                for (i, row) in cx.card_rows.iter().enumerate() {
                    queue_row(ui, row, i + 1, width);
                }
            });
    });
}

fn queue_row(ui: &mut Ui, row: &CardRow, pos: usize, width: f32) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(width, QUEUE_ROW_H), Sense::hover());
    let painter = ui.painter();
    if pos == 1 {
        // The first item is the one shown in the live preview.
        painter.rect_filled(
            rect.shrink2(vec2(0.0, 2.0)),
            r(9),
            p.accent_soft.gamma_multiply(0.55),
        );
    }
    if pos > 1 {
        kit::hline(
            painter,
            rect.left() + 12.0,
            rect.right() - 10.0,
            rect.top(),
            p.line_soft,
        );
    }
    let cy = rect.top() + 16.0;
    let idx = format!("{pos:02}");
    tracked(
        painter,
        pos2(rect.left() + 12.0, cy - 5.0),
        &idx,
        f_mono(8.8),
        if pos == 1 {
            p.accent_text
        } else {
            p.text_faint
        },
        0.35,
    );
    let tail = if row.hide.is_empty() {
        crate::lang::l("完整").to_string()
    } else {
        crate::lang::tf("隐藏 {n}", &[("n", &row.hide.len())])
    };
    let tail_w = measure(painter, &tail, f_cn(10.2), p.text_secondary).x + 14.0;
    let chip = Rect::from_min_size(
        pos2(rect.right() - 10.0 - tail_w, rect.top() + 7.0),
        vec2(tail_w, 20.0),
    );
    kit::paint_pill(
        painter,
        chip,
        p.card_alt,
        Some(p.card_line),
        p.text_secondary,
        &tail,
    );
    let word_x = rect.left() + 38.0;
    let max_word = (chip.left() - 8.0 - word_x).max(40.0);
    let word = elide(painter, &row.word, f_display_bold(14.2), p.text, max_word);
    line(
        painter,
        pos2(word_x, rect.top() + 5.0),
        &word,
        f_display_bold(14.2),
        p.text,
    );
    let range = if row.range_label.is_empty() {
        crate::lang::l("手动展示").to_string()
    } else {
        row.range_label.clone()
    };
    let meta = format!("{} · {}", row.source, range);
    let ms = elide(
        painter,
        &meta,
        f_cn(9.8),
        p.text_muted,
        (rect.right() - 12.0 - word_x).max(60.0),
    );
    line(
        painter,
        pos2(word_x, rect.top() + 26.0),
        &ms,
        f_cn(9.8),
        p.text_muted,
    );
}
