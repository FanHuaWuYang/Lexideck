//! 排期页：今日/未来/已结束三组真实展示时间，整行展开明细与 shadcn Switch 启停。

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Layout, Rect, ScrollArea, Sense, Ui,
};
use shadcn_egui::components::button::{Button, ButtonVariant};
use shadcn_egui::components::icon::Glyph;
use shadcn_egui::components::switch::Switch;
use shadcn_egui::icons::lucide;

use super::appearance::{
    self, f_cn, f_cn_bold, f_display, f_display_bold, f_mono, pal, r, BTN_TOUCH,
};
use super::kit::{self, elide, line, measure, tracked, PillKind};
use super::motion;
use super::shell;
use super::words::{draw_kpi_tile, Kpi};
use super::{plan_counts, ControlResult, Ctx, PanelState, PanelTab, PlanRow};
use crate::deck;
use crate::schedule::RangeState;

const KPI_H: f32 = 92.0;
const KPI_GAP: f32 = 10.0;
const ROW_H: f32 = 68.0;
const DETAIL_BLOCK_H: f32 = 98.0;
const GROUP_HEAD_H: f32 = 46.0;
const EMPTY_GROUP_H: f32 = 52.0;

fn plan_row_height(row: &PlanRow) -> f32 {
    ROW_H + if row.expanded { DETAIL_BLOCK_H } else { 0.0 }
}

pub(super) fn draw(
    ui: &mut Ui,
    content: Rect,
    panel: &mut PanelState,
    cx: &Ctx,
    r_out: &mut ControlResult,
) {
    let painter = ui.painter().clone();
    let reserved = if crate::lang::current() == crate::lang::Lang::En {
        232.0
    } else {
        174.0
    };
    let body_y = shell::paint_header(ui, content, PanelTab::Plans, reserved);
    shell::show_header_actions(ui, content, reserved, |ui| {
        let b = Button::new(crate::lang::l("按今日展示"))
            .variant(if cx.screen_auto {
                ButtonVariant::Outline
            } else {
                ButtonVariant::Default
            })
            .size(BTN_TOUCH)
            .icon(Glyph::Icon(lucide::CALENDAR_CHECK));
        let resp = ui.add(b);
        if resp.clicked() {
            r_out.set_screen_auto = Some(true);
            motion::start_burst(ui, ui.id().with("plans-auto-sweep"));
        }
        if let Some(t) = motion::burst_t(ui, ui.id().with("plans-auto-sweep"), motion::SWEEP) {
            motion::paint_sweep(
                ui.painter(),
                resp.rect,
                appearance::r_u8(12),
                t,
                Color32::from_white_alpha(110),
            );
        }
    });
    let body_top = body_y.min(content.bottom());
    let body = Rect::from_min_max(pos2(content.left(), body_top), content.max);
    if body.height() < 80.0 {
        return;
    }

    let (n_now, n_off, n_future) = plan_counts(cx.plan_rows);
    let cols = if body.width() >= 760.0 { 4 } else { 2 };
    let tile_w = (body.width() - KPI_GAP * (cols as f32 - 1.0)) / cols as f32;
    let kpis = [
        (
            "01",
            crate::lang::l("今日生效"),
            crate::lang::tf("{n} 条", &[("n", &n_now)]),
            crate::lang::l("未关闭的今日排期").to_string(),
            &lucide::CALENDAR_CHECK,
        ),
        (
            "02",
            crate::lang::l("今天上屏"),
            crate::lang::tf("{n} 张", &[("n", &cx.shown)]),
            if cx.screen_auto {
                crate::lang::l("自动 · 按今日排期").to_string()
            } else {
                crate::lang::l("手动 · 排期开关不改当前上屏").to_string()
            },
            &lucide::MONITOR_PLAY,
        ),
        (
            "03",
            crate::lang::l("被永久关闭"),
            crate::lang::tf("{n} 条", &[("n", &n_off)]),
            if n_off > 0 {
                crate::lang::l("可在下方重新开启").to_string()
            } else {
                crate::lang::l("没有关闭的排期").to_string()
            },
            &lucide::CIRCLE_X,
        ),
        (
            "04",
            crate::lang::l("未来排期"),
            crate::lang::tf("{n} 条", &[("n", &n_future)]),
            crate::lang::l("到期自动生效").to_string(),
            &lucide::CALENDAR_DAYS,
        ),
    ];
    for (i, k) in kpis.iter().enumerate() {
        let row = i / cols;
        let col = i % cols;
        let rect = Rect::from_min_size(
            pos2(
                body.left() + col as f32 * (tile_w + KPI_GAP),
                body.top() + row as f32 * (KPI_H + KPI_GAP),
            ),
            vec2(tile_w, KPI_H),
        );
        let kpi = Kpi {
            index: k.0,
            label: k.1,
            value: k.2.clone(),
            unit: "",
            helper: k.3.clone(),
            icon: k.4,
            dots: None,
        };
        draw_kpi_tile(ui, rect, &kpi);
    }
    let kpi_rows = kpis.len().div_ceil(cols);
    let list_top =
        body.top() + kpi_rows as f32 * KPI_H + (kpi_rows.saturating_sub(1)) as f32 * KPI_GAP + 12.0;
    let list = Rect::from_min_max(pos2(body.left(), list_top), body.max);
    if list.height() < 44.0 {
        return;
    }
    let _ = painter;
    kit::child(ui, list, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical()
            .id_salt("lexideck-plans-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(list.width());
                ui.spacing_mut().item_spacing.y = 0.0;
                let active: Vec<&PlanRow> = cx
                    .plan_rows
                    .iter()
                    .filter(|p| p.state == RangeState::Active)
                    .collect();
                let future: Vec<&PlanRow> = cx
                    .plan_rows
                    .iter()
                    .filter(|p| p.state == RangeState::Future)
                    .collect();
                let past: Vec<&PlanRow> = cx
                    .plan_rows
                    .iter()
                    .filter(|p| p.state == RangeState::Past)
                    .collect();

                draw_group(
                    ui,
                    "正在生效",
                    "ACTIVE TODAY",
                    &active,
                    Kind::Active,
                    false,
                    "今日无生效排期",
                    panel,
                    r_out,
                );
                ui.add_space(10.0);
                draw_group(
                    ui,
                    "还没开始",
                    "UPCOMING",
                    &future,
                    Kind::Future,
                    false,
                    "未来无排期；可在词表 JSON 中添加 display_time",
                    panel,
                    r_out,
                );
                ui.add_space(10.0);
                draw_group(
                    ui,
                    "已经结束",
                    "ENDED",
                    &past,
                    Kind::Past,
                    true,
                    "暂无已结束排期",
                    panel,
                    r_out,
                );
                ui.add_space(6.0);
            });
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Active,
    Future,
    Past,
}

fn draw_group(
    ui: &mut Ui,
    title: &str,
    code: &str,
    rows: &[&PlanRow],
    kind: Kind,
    collapsible: bool,
    empty_msg: &str,
    panel: &mut PanelState,
    r_out: &mut ControlResult,
) {
    let p = pal();
    let width = ui.available_width();
    let open = !collapsible || panel.past_open;
    let body_h: f32 = if rows.is_empty() {
        if open {
            EMPTY_GROUP_H
        } else {
            0.0
        }
    } else if open {
        let mut h = 0.0;
        for row in rows {
            h += plan_row_height(row);
        }
        h + 2.0
    } else {
        0.0
    };
    let head_h = if rows.is_empty() && !open {
        46.0
    } else {
        GROUP_HEAD_H
    };
    let total_h = head_h + body_h;
    let (rect, _) = ui.allocate_exact_size(vec2(width, total_h), Sense::hover());
    let painter = ui.painter().clone();
    kit::paint_card(&painter, rect, 16);
    let x0 = rect.left() + 15.0;
    let right = rect.right() - 15.0;
    let tint = match kind {
        Kind::Active => p.accent,
        Kind::Future => p.info,
        Kind::Past => p.text_muted,
    };
    painter.rect_filled(
        Rect::from_min_size(pos2(x0, rect.top() + 15.0), vec2(3.0, 16.0)),
        r(1),
        tint,
    );
    let tw = line(
        &painter,
        pos2(x0 + 10.0, rect.top() + 13.0),
        crate::lang::l(title),
        f_cn_bold(14.2),
        p.text,
    )
    .x;
    let count = crate::lang::tf("{n} 条", &[("n", &rows.len())]);
    let cw = measure(&painter, &count, f_cn_bold(10.4), p.text_secondary).x + 14.0;
    let chip = Rect::from_min_size(
        pos2(x0 + 10.0 + tw + 9.0, rect.top() + 12.0),
        vec2(cw, 21.0),
    );
    kit::paint_pill(
        &painter,
        chip,
        p.card_alt,
        Some(p.card_line),
        p.text_secondary,
        &count,
    );
    let code_w = kit::tracked_size(&painter, code, f_display(8.4), p.text_faint, 1.15).x;
    tracked(
        &painter,
        pos2(x0 + 10.0 + tw + 9.0 + cw + 10.0, rect.top() + 17.0),
        code,
        f_display(8.4),
        p.text_faint,
        1.15,
    );
    // Right helper / collapse cue.
    if collapsible {
        let hint = if open {
            crate::lang::l("点击收起")
        } else {
            crate::lang::l("点击展开")
        };
        let hw = measure(&painter, hint, f_cn(10.4), p.text_muted).x;
        let hx = right - 22.0 - hw;
        line(
            &painter,
            pos2(hx, rect.top() + 15.0),
            hint,
            f_cn(10.4),
            p.text_muted,
        );
        let chev = if open {
            &lucide::CHEVRON_UP
        } else {
            &lucide::CHEVRON_DOWN
        };
        kit::icon_centered(
            &painter,
            pos2(right - 8.0, rect.top() + 23.0),
            15.0,
            chev,
            p.text_muted,
        );
    } else if !rows.is_empty() {
        let helper = match kind {
            Kind::Active => crate::lang::l("今日生效"),
            Kind::Future => crate::lang::l("到期自动生效"),
            Kind::Past => "",
        };
        kit::right_text(
            &painter,
            right - 2.0,
            rect.top() + 15.0,
            helper,
            f_cn(10.4),
            p.text_muted,
        );
    }
    let _ = code_w;

    let mut header_resp = None;
    if collapsible {
        let h_rect = Rect::from_min_size(rect.min, vec2(rect.width(), head_h));
        let resp = kit::hit(
            ui,
            h_rect,
            ui.id().with(("plan-group-toggle", title)),
            egui::Role::Button,
            &format!("{} {}", title, count),
            Some(open),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
        if resp.has_focus() {
            kit::focus_ring(
                &painter,
                h_rect.shrink(2.0),
                14,
                appearance::focus_color(&p),
            );
        }
        header_resp = Some(resp);
    }
    if rows.is_empty() {
        if open {
            kit::hline(
                &painter,
                rect.left() + 12.0,
                rect.right() - 12.0,
                rect.top() + head_h,
                p.line_soft,
            );
            let dy = rect.top() + head_h + EMPTY_GROUP_H / 2.0;
            kit::centered_text(
                &painter,
                Rect::from_center_size(pos2(rect.center().x, dy), vec2(rect.width(), 24.0)),
                crate::lang::l(empty_msg),
                f_cn(12.0),
                p.text_muted,
            );
        }
    } else if open {
        kit::hline(
            &painter,
            rect.left() + 12.0,
            rect.right() - 12.0,
            rect.top() + head_h,
            p.line_soft,
        );
        let area = Rect::from_min_size(
            pos2(rect.left(), rect.top() + head_h),
            vec2(rect.width(), body_h),
        );
        kit::child(ui, area, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            for row in rows {
                plan_row(ui, row, width, panel, r_out);
            }
        });
    }
    if let Some(resp) = header_resp {
        if kit::activate(ui, &resp) {
            resp.request_focus();
            panel.past_open = !panel.past_open;
        }
    }
}

fn plan_row(
    ui: &mut Ui,
    row: &PlanRow,
    width: f32,
    panel: &mut PanelState,
    r_out: &mut ControlResult,
) {
    let p = pal();
    let key = row.key();
    let h = plan_row_height(row);
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let row_id = ui.id().with(("plan-row", key.clone()));
    let resp = ui
        .interact(rect, row_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hov = motion::tween(
        ui,
        row_id.with("hov"),
        if resp.hovered() { 1.0 } else { 0.0 },
        motion::HOVER,
    );
    let press_level = motion::press(ui, row_id.with("press"), motion::held(ui, &resp, rect));
    let painter = ui.painter().clone();
    let inset = rect.shrink2(vec2(4.0, 2.0));
    if row.off {
        painter.rect_filled(inset, r(10), p.card_alt);
    } else if hov > 0.002 {
        painter.rect_filled(inset, r(10), motion::fade(p.card_hover, hov));
    }
    if rect.bottom() < ui.max_rect().bottom() || row.expanded {
        kit::hline(
            &painter,
            rect.left() + 14.0,
            rect.right() - 14.0,
            rect.bottom(),
            p.line_soft,
        );
    } else {
        kit::hline(
            &painter,
            rect.left() + 14.0,
            rect.right() - 14.0,
            rect.bottom(),
            p.line_soft,
        );
    }

    // Right-side controls: shadcn Switch + chevron.
    let sw_w = 44.0;
    let sw_slot = Rect::from_min_size(
        pos2(
            rect.right() - 16.0 - sw_w,
            rect.top() + (ROW_H - 44.0) / 2.0,
        ),
        vec2(sw_w, 44.0),
    );
    let chev_x = sw_slot.left() - 22.0;
    let mut enabled = !row.off;
    let sw_resp = kit::child(
        ui,
        sw_slot,
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| ui.add(Switch::new(&mut enabled)).changed(),
    );
    if sw_resp {
        r_out.toggle_off = Some((row.word.clone(), row.range.clone()));
    }
    let over_sw = ui.rect_contains_pointer(sw_slot.expand2(vec2(3.0, 3.0)));
    let chev = if row.expanded {
        &lucide::CHEVRON_UP
    } else {
        &lucide::CHEVRON_DOWN
    };
    kit::icon_centered(
        &painter,
        pos2(chev_x, rect.top() + ROW_H / 2.0),
        16.0,
        chev,
        p.text_muted,
    );

    let text_x = rect.left() + 16.0;
    let text_right = chev_x - 18.0;
    let available = (text_right - text_x).max(36.0);
    let date_full = row.range.label();
    let date_font = f_cn(11.2);
    let date_max = (available * 0.62).max(50.0);
    let date_label = elide(
        &painter,
        &date_full,
        date_font.clone(),
        p.text_secondary,
        date_max - 14.0,
    );
    let date_w = measure(&painter, &date_label, date_font.clone(), p.text_secondary).x + 14.0;
    let (status_text, pill_kind) = if row.off {
        (crate::lang::l("已关闭"), PillKind::Danger)
    } else {
        match row.state {
            RangeState::Active => (crate::lang::l("生效中"), PillKind::Accent),
            RangeState::Future => (crate::lang::l("待开始"), PillKind::Warn),
            RangeState::Past => (crate::lang::l("已结束"), PillKind::Neutral),
        }
    };
    let status_w = measure(&painter, status_text, f_cn(10.4), p.text).x + 16.0;
    let show_status = available >= 110.0 + date_w + status_w + 20.0;
    let word_max = if show_status {
        (available - date_w - status_w - 18.0).max(40.0)
    } else {
        (available - date_w - 10.0).max(36.0)
    };
    let word_font = f_display_bold(16.0);
    let word_color = if row.off { p.text_muted } else { p.text };
    let word_txt = elide(&painter, &row.word, word_font.clone(), word_color, word_max);
    let ww = line(
        &painter,
        pos2(text_x, rect.top() + 14.0),
        &word_txt,
        word_font,
        word_color,
    );
    if row.off {
        let y = rect.top() + 14.0 + ww.y * 0.55;
        painter.line_segment(
            [pos2(text_x, y), pos2(text_x + ww.x, y)],
            egui::Stroke::new(1.0, p.text_muted),
        );
    }
    let chip_x = text_x + ww.x + 9.0;
    let date_rect = Rect::from_min_size(pos2(chip_x, rect.top() + 12.0), vec2(date_w, 22.0));
    kit::paint_pill(
        &painter,
        date_rect,
        p.card_alt,
        Some(p.card_line),
        p.text_secondary,
        &date_label,
    );
    if show_status {
        let (bg, fg, _) = kit::pill_bg(&p, pill_kind);
        let sr = Rect::from_min_size(
            pos2(date_rect.right() + 6.0, rect.top() + 12.0),
            vec2(status_w, 22.0),
        );
        kit::paint_pill(&painter, sr, bg, None, fg, status_text);
    }

    // Second line: source + effective hides.
    let src = if row.source.is_empty() {
        crate::lang::l("（没记来源）").to_string()
    } else {
        row.source.clone()
    };
    let mut second = src;
    if !row.hide.is_empty() {
        let names = row
            .hide
            .iter()
            .map(|h| deck::hide_label(h))
            .collect::<Vec<_>>()
            .join(" / ");
        second.push_str("  ·  ");
        second.push_str(&crate::lang::tf("这段隐藏 {names}", &[("names", &names)]));
    }
    let second = elide(
        &painter,
        &second,
        f_cn(10.4),
        p.text_muted,
        (text_right - text_x).max(40.0),
    );
    line(
        &painter,
        pos2(text_x, rect.top() + 45.0),
        &second,
        f_cn(10.4),
        p.text_muted,
    );

    // Expanded details.
    if row.expanded {
        let top = rect.top() + ROW_H;
        let d = Rect::from_min_max(
            pos2(rect.left() + 14.0, top + 4.0),
            pos2(rect.right() - 14.0, rect.bottom() - 8.0),
        );
        painter.rect_filled(d, r(9), p.card_alt);
        let src_long = if row.source.is_empty() {
            crate::lang::l("（没记来源）").to_string()
        } else {
            row.source.clone()
        };
        let hide_txt = if row.hide.is_empty() {
            crate::lang::l("无，按词条自己的显隐来").to_string()
        } else {
            format!(
                "{}{}",
                row.hide
                    .iter()
                    .map(|h| deck::hide_label(h))
                    .collect::<Vec<_>>()
                    .join("、"),
                crate::lang::l("（只在这段时间里生效，不改词条本身）")
            )
        };
        let lines = [
            ("来源文件", src_long),
            ("日期段", format!("{}  ·  {}", row.range.label(), row.why)),
            ("这段隐藏", hide_txt),
            (
                "操作",
                if row.off {
                    crate::lang::l("该排期已永久关闭").to_string()
                } else {
                    crate::lang::l("点右侧开关可永久关闭这条排期的卡片").to_string()
                },
            ),
        ];
        let lx = d.left() + 11.0;
        let vx = lx + 68.0;
        let mut y = d.top() + 9.0;
        for (k, v) in lines {
            line(
                &painter,
                pos2(lx, y),
                crate::lang::l(k),
                f_cn(10.6),
                p.text_muted,
            );
            let val = elide(
                &painter,
                &v,
                f_cn(11.0),
                p.text_secondary,
                (d.right() - 10.0 - vx).max(30.0),
            );
            line(
                &painter,
                pos2(vx, y - 1.0),
                &val,
                f_cn(11.0),
                p.text_secondary,
            );
            y += 20.0;
        }
    }
    if press_level > 0.002 {
        motion::press_wash(&painter, inset, appearance::r_u8(10), press_level, &p);
    }
    if resp.has_focus() {
        kit::focus_ring(&painter, inset, 10, appearance::focus_color(&p));
    }
    kit::report(
        &resp,
        egui::Role::Button,
        format!("{} · {}", row.word, row.range.label()),
        Some(row.expanded),
    );
    if resp.clicked() && !over_sw {
        resp.request_focus();
        toggle_open(panel, &key);
    } else if resp.has_focus()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
    {
        toggle_open(panel, &key);
    }
}

fn toggle_open(panel: &mut PanelState, key: &str) {
    if !panel.plans_open.remove(key) {
        panel.plans_open.insert(key.to_string());
    }
}
