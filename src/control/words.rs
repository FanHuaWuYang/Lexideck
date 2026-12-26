//! 词表页：四枚数据磁贴 + 可搜索/筛选/勾选/展开的真实词库列表。

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Layout, Rect, ScrollArea, Sense, Ui, Vec2,
};
use shadcn_egui::components::button::{Button, ButtonVariant};
use shadcn_egui::components::checkbox::Checkbox;
use shadcn_egui::components::icon::Glyph;
use shadcn_egui::components::input::Input;
use shadcn_egui::components::tabs::Tabs;
use shadcn_egui::icons::lucide;

use super::appearance::{
    self, f_cn, f_cn_bold, f_display, f_display_bold, f_mono, pal, pill_corner, r, BTN_HERO,
    BTN_ICON, BTN_TOUCH, CHECK_DECK, INPUT_DECK, TABS_DECK,
};
use super::kit::{self, elide, line, measure, tracked};
use super::motion;
use super::shell;
use super::{ControlResult, Ctx, PanelState, PanelTab, WordFilter, WordRow};
use crate::deck;

const KPI_H: f32 = 92.0;
const KPI_GAP: f32 = 10.0;
const WORD_ROW_H: f32 = 54.0;
const DETAIL_LINE_H: f32 = 22.0;
const HIDDEN_LINE_H: f32 = 24.0;

/// 纯算术行高：虚拟化时“算的”与“画的”用同一份公式。
pub(super) fn row_height(row: &WordRow) -> f32 {
    if !row.expanded {
        WORD_ROW_H
    } else {
        WORD_ROW_H
            + 8.0
            + row.details.len() as f32 * DETAIL_LINE_H
            + if row.hidden.is_empty() {
                0.0
            } else {
                6.0 + HIDDEN_LINE_H
            }
            + 8.0
    }
}

pub(super) struct Kpi<'a> {
    pub index: &'static str,
    pub label: &'a str,
    pub value: String,
    pub unit: &'a str,
    pub helper: String,
    pub icon: &'a shadcn_egui::components::icon::Icon,
    pub dots: Option<(usize, usize)>,
}

/// 拆出 KPI 显示串开头的数字（允许千分位逗号）与单位后缀，供数字滚动使用。
fn split_leading_number(s: &str) -> Option<(u32, &str, bool)> {
    let mut digits = String::new();
    let mut end = 0usize;
    let mut comma = false;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() {
            digits.push(ch);
            end = idx + ch.len_utf8();
        } else if ch == ',' && !digits.is_empty() {
            comma = true;
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if digits.is_empty() {
        return None;
    }
    Some((digits.parse().ok()?, &s[end..], comma))
}

pub(super) fn draw_kpi_tile(ui: &mut Ui, rect: Rect, k: &Kpi<'_>) {
    let p = pal();
    let painter = ui.painter().clone();
    kit::rr(&painter, rect, 14, p.card, Some(p.card_line));
    let x0 = rect.left() + 14.0;
    let idx_color = p.accent_text;
    let iw = tracked(
        &painter,
        pos2(x0, rect.top() + 13.0),
        k.index,
        f_mono(8.8),
        idx_color,
        0.6,
    );
    line(
        &painter,
        pos2(x0 + iw.x + 7.0, rect.top() + 9.0),
        k.label,
        f_cn_bold(12.0),
        p.text_secondary,
    );
    // 右上角的小图标像 COMMAND DECK 的仪表键，但用 LATTICE 的柔和同色底。
    let ib = Rect::from_min_size(
        pos2(rect.right() - 12.0 - 26.0, rect.top() + 9.0),
        vec2(26.0, 26.0),
    );
    kit::round_icon_box(&painter, ib, p.accent_soft, k.icon, p.accent_text);

    // 数值变化时真实数字在 0.30s 内从旧值滚到新值，并轻抬一次；首次进入直接显示真值。
    let numeric = split_leading_number(&k.value);
    let (value_text, current_value, pop) = if let Some((target, suffix, comma)) = numeric {
        let shown = motion::roll_u32(
            ui,
            ui.id().with(("kpi-roll", k.index)),
            target,
            motion::ROLL,
        );
        let text = if comma {
            format!("{}{}", kit::fmt_count(shown as usize), suffix)
        } else {
            format!("{}{}", shown, suffix)
        };
        let pop = motion::change_pulse(
            ui,
            ui.id().with(("kpi-pop", k.index)),
            target as u64,
            motion::POP,
        );
        (text, Some(shown), pop)
    } else {
        (k.value.clone(), None, 0.0)
    };
    let val_font = f_display_bold(31.0);
    let val_y = rect.top() + 31.0 - 1.4 * pop;
    let val_color = motion::mix(p.text, p.accent_text, 0.58 * pop);
    let vw = line(&painter, pos2(x0, val_y), &value_text, val_font, val_color);
    let unit_h = measure(&painter, k.unit, f_cn(11.2), p.text_muted).y;
    line(
        &painter,
        pos2(x0 + vw.x + 6.0, val_y + vw.y - unit_h - 2.0),
        k.unit,
        f_cn(11.2),
        p.text_muted,
    );
    let dots_w = if k.dots.is_some() {
        8.0 * 9.0 + 4.0
    } else {
        0.0
    };
    let helper_max = (rect.width() - 28.0 - dots_w).max(24.0);
    let helper = elide(&painter, &k.helper, f_cn(10.4), p.text_muted, helper_max);
    line(
        &painter,
        pos2(x0, rect.top() + 69.0),
        &helper,
        f_cn(10.4),
        p.text_muted,
    );
    if let Some((lit, total)) = k.dots {
        let lit = current_value.map(|v| v as usize).unwrap_or(lit).min(total);
        kit::draw_dot_matrix(
            &painter,
            rect.right() - 13.0,
            rect.top() + 68.0,
            lit,
            total,
            &p,
        );
    }
}

pub(super) fn draw(
    ui: &mut Ui,
    content: Rect,
    panel: &mut PanelState,
    cx: &Ctx,
    rows: &[WordRow],
    out: &mut ControlResult,
) {
    let p = pal();
    let painter = ui.painter().clone();

    let has_modal = !cx.import.errors.is_empty() || cx.import.conflict.is_some();
    if !has_modal && !panel.search.is_empty() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        panel.search.clear();
        out.status_msg = Some(crate::lang::l("已清空搜索").into());
    }

    let labeled_secondary = content.width() >= 900.0;
    let english = crate::lang::current() == crate::lang::Lang::En;
    let reserved = if labeled_secondary {
        if english {
            680.0
        } else {
            542.0
        }
    } else if english {
        380.0
    } else {
        340.0
    };
    let mut body_y = shell::paint_header(ui, content, PanelTab::Words, reserved);
    // Header actions: replay / reload / import / primary. The right-to-left layout adds
    // the primary CTA first so it lands at the far right.
    shell::show_header_actions(ui, content, reserved, |ui| {
        let primary_label = crate::lang::tf("立即展示（{n}）", &[("n", &cx.selected)]);
        let primary = Button::new(primary_label)
            .variant(ButtonVariant::Default)
            .size(BTN_HERO)
            .icon(Glyph::Icon(lucide::MONITOR_PLAY));
        let primary_resp = ui.add(primary);
        if primary_resp.clicked() {
            out.show_selected = true;
            motion::start_burst(ui, ui.id().with("words-primary-sweep"));
        }
        if let Some(t) = motion::burst_t(ui, ui.id().with("words-primary-sweep"), motion::SWEEP) {
            motion::paint_sweep(
                ui.painter(),
                primary_resp.rect,
                appearance::r_u8(12),
                t,
                Color32::from_white_alpha(110),
            );
        }
        let import_label = if labeled_secondary {
            crate::lang::l("导入词表…").to_string()
        } else {
            crate::lang::l("导入").to_string()
        };
        let import = Button::new(import_label)
            .variant(ButtonVariant::Outline)
            .size(BTN_TOUCH)
            .icon(Glyph::Icon(lucide::UPLOAD));
        if ui.add(import).clicked() {
            out.pick_import = true;
        }
        let reload_label = crate::lang::l("重新读取");
        let reload = Button::new(reload_label)
            .variant(ButtonVariant::Outline)
            .size(if labeled_secondary {
                BTN_TOUCH
            } else {
                BTN_ICON
            })
            .icon(Glyph::Icon(lucide::REFRESH_CW));
        if ui.add(reload).clicked() {
            out.reload = true;
        }
        let replay_label = crate::lang::l("重播动画");
        let replay = Button::new(replay_label)
            .variant(ButtonVariant::Outline)
            .size(if labeled_secondary {
                BTN_TOUCH
            } else {
                BTN_ICON
            })
            .icon(Glyph::Icon(lucide::REPEAT));
        if ui.add_enabled(cx.shown > 0, replay).clicked() {
            out.replay_anim = true;
        }
    });
    body_y = body_y.min(content.bottom() - 1.0);

    // ── KPI bento ──
    let avail_w = content.width();
    let cols = if avail_w >= 760.0 { 4 } else { 2 };
    let tile_w = (avail_w - KPI_GAP * (cols as f32 - 1.0)) / cols as f32;
    let active_enabled = cx
        .plan_rows
        .iter()
        .filter(|p| p.state == crate::schedule::RangeState::Active && !p.off)
        .count();
    let share = if cx.total_entries > 0 {
        cx.selected as f32 / cx.total_entries as f32 * 100.0
    } else {
        0.0
    };
    let share_text = format!("{share:.1}%");
    let kpis = [
        (
            "01",
            crate::lang::l("词库总量"),
            kit::fmt_count(cx.total_entries),
            crate::lang::l("条"),
            crate::lang::tf("主库 · {lib}", &[("lib", &cx.lib_label)]),
            &lucide::LIBRARY,
            None,
        ),
        (
            "02",
            crate::lang::l("已选入词表"),
            kit::fmt_count(cx.selected),
            crate::lang::l("条"),
            crate::lang::tf("占词库 {pct}", &[("pct", &share_text)]),
            &lucide::LIST_CHECKS,
            None,
        ),
        (
            "03",
            crate::lang::l("今日生效"),
            kit::fmt_count(cx.effective),
            crate::lang::l("条"),
            crate::lang::tf("{n} 条排期今日生效", &[("n", &active_enabled)]),
            &lucide::CALENDAR_CHECK,
            None,
        ),
        (
            "04",
            crate::lang::l("已上屏"),
            kit::fmt_count(cx.shown),
            crate::lang::l("张"),
            if cx.screen_auto {
                crate::lang::l("自动 · 按今日展示").to_string()
            } else {
                crate::lang::l("手动 · 已发送").to_string()
            },
            &lucide::MONITOR_PLAY,
            Some((cx.shown.min(16), 16)),
        ),
    ];
    let mut y = body_y;
    for (i, k) in kpis.iter().enumerate() {
        let row = i / cols;
        let col = i % cols;
        let rect = Rect::from_min_size(
            pos2(
                content.left() + col as f32 * (tile_w + KPI_GAP),
                y + row as f32 * (KPI_H + KPI_GAP),
            ),
            vec2(tile_w, KPI_H),
        );
        let kpi = Kpi {
            index: k.0,
            label: k.1,
            value: k.2.clone(),
            unit: k.3,
            helper: k.4.clone(),
            icon: k.5,
            dots: k.6,
        };
        draw_kpi_tile(ui, rect, &kpi);
    }
    let kpi_rows = kpis.len().div_ceil(cols);
    let list_top =
        body_y + kpi_rows as f32 * KPI_H + (kpi_rows.saturating_sub(1)) as f32 * KPI_GAP + 12.0;
    let list_rect = Rect::from_min_max(
        pos2(content.left(), list_top),
        pos2(content.right(), content.bottom()),
    );
    if list_rect.height() < 40.0 {
        return;
    }
    kit::paint_card(&painter, list_rect, 16);

    let pad = 14.0;
    let inner_x = list_rect.left() + pad;
    let inner_w = list_rect.width() - pad * 2.0;
    let toolbar = Rect::from_min_size(pos2(inner_x, list_rect.top() + 11.0), vec2(inner_w, 44.0));
    let tabs_w = if inner_w < 620.0 { 246.0 } else { 290.0 };
    let left_total = (inner_w - tabs_w - 14.0).max(160.0);
    let query_nonempty = !panel.search.is_empty();
    let clear_w = if query_nonempty { 44.0 + 6.0 } else { 0.0 };
    let kb_w = 44.0 + 8.0;
    let search_w = (left_total.min(520.0) - clear_w - kb_w).max(110.0);
    let search_rect = Rect::from_min_size(toolbar.min, vec2(search_w, 44.0));
    kit::child(ui, search_rect, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add(
            Input::new(&mut panel.search)
                .variant(INPUT_DECK)
                .hint(crate::lang::l("搜索单词或释义…"))
                .id_salt("lexideck-words-search")
                .max_width(search_w - 1.0),
        );
    });
    let mut next_x = search_rect.right() + 6.0;
    if query_nonempty {
        let clear = Rect::from_min_size(pos2(next_x, toolbar.top()), vec2(44.0, 44.0));
        let clicked = kit::child(
            ui,
            clear,
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.add(
                    Button::new(crate::lang::l("清空搜索"))
                        .variant(ButtonVariant::Ghost)
                        .size(BTN_ICON)
                        .icon(Glyph::Icon(lucide::X)),
                )
                .clicked()
            },
        );
        if clicked {
            panel.search.clear();
            out.status_msg = Some(crate::lang::l("已清空搜索").into());
        }
        next_x += 44.0 + 6.0;
    }
    let kb_rect = Rect::from_min_size(pos2(next_x, toolbar.top()), vec2(44.0, 44.0));
    let kb_clicked = kit::child(
        ui,
        kb_rect,
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.add(
                Button::new(crate::lang::l("键盘"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_ICON)
                    .icon(Glyph::Icon(lucide::KEYBOARD)),
            )
            .on_hover_text(crate::lang::l(
                "弹出 Windows 触摸键盘（一体机没有实体键盘时用）",
            ))
            .clicked()
        },
    );
    if kb_clicked {
        out.show_keyboard = true;
    }

    // Tabs are added after the surrounding controls so a click is resolved in the same pass.
    let tabs_rect = Rect::from_min_size(
        pos2(toolbar.right() - tabs_w, toolbar.top()),
        vec2(tabs_w, 44.0),
    );
    let labels = [
        crate::lang::l("全部").to_string(),
        crate::lang::l("已选").to_string(),
        crate::lang::l("未选").to_string(),
    ];
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut idx = match panel.filter {
        WordFilter::All => 0usize,
        WordFilter::Selected => 1,
        WordFilter::Unselected => 2,
    };
    kit::child(ui, tabs_rect, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let resp = ui.add(
            Tabs::new(&mut idx, &label_refs)
                .variant(TABS_DECK)
                .width(tabs_w),
        );
        if resp.changed() {
            panel.filter = match idx {
                1 => WordFilter::Selected,
                2 => WordFilter::Unselected,
                _ => WordFilter::All,
            };
        }
    });

    // Column header strip.
    let header_y = toolbar.bottom() + 7.0;
    let header_rect = Rect::from_min_size(pos2(inner_x, header_y), vec2(inner_w, 24.0));
    tracked(
        &painter,
        pos2(header_rect.left() + 9.0, header_rect.top() + 6.0),
        "ENTRY INDEX",
        f_display(9.5),
        p.text_faint,
        1.55,
    );
    let summary = crate::lang::tf(
        "显示 {n} 条 · 已选 {sel} / {total}",
        &[
            ("n", &rows.len()),
            ("sel", &cx.selected),
            ("total", &cx.total_entries),
        ],
    );
    kit::right_text(
        &painter,
        header_rect.right() - 8.0,
        header_rect.top() + 4.0,
        &summary,
        f_cn(10.8),
        p.text_muted,
    );
    kit::hline(
        &painter,
        inner_x + 2.0,
        inner_x + inner_w - 2.0,
        header_rect.bottom(),
        p.line_soft,
    );

    let rows_rect = Rect::from_min_max(
        pos2(list_rect.left() + 6.0, header_rect.bottom() + 3.0),
        pos2(list_rect.right() - 6.0, list_rect.bottom() - 5.0),
    );
    if rows.is_empty() {
        draw_empty(ui, rows_rect, panel, cx, out);
        return;
    }

    kit::child(ui, rows_rect, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let sp = &mut ui.style_mut().spacing.scroll;
        sp.floating = false;
        sp.bar_width = 6.0;
        sp.bar_inner_margin = 8.0;
        sp.bar_outer_margin = 4.0;
        sp.handle_min_length = 28.0;
        ScrollArea::vertical()
            .id_salt("lexideck-words-list")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = ui.available_width();
                let total: f32 = rows.iter().map(row_height).sum();
                let base_y = ui.next_widget_position().y;
                let mut y = 0.0f32;
                for row in rows {
                    let h = row_height(row);
                    let (top, bottom) = (y, y + h);
                    y = bottom;
                    if bottom <= viewport.min.y {
                        continue;
                    }
                    if top >= viewport.max.y {
                        break;
                    }
                    let want_y = base_y + top;
                    let cur = ui.next_widget_position().y;
                    if want_y > cur {
                        ui.add_space(want_y - cur);
                    }
                    word_row(ui, row, width, out);
                }
                let used = ui.next_widget_position().y - base_y;
                if total > used {
                    ui.add_space(total - used);
                }
            });
    });
}

fn draw_empty(ui: &mut Ui, rect: Rect, panel: &mut PanelState, cx: &Ctx, out: &mut ControlResult) {
    let p = pal();
    let painter = ui.painter().clone();
    let cx0 = rect.center().x;
    let cy0 = rect.center().y;
    if rect.height() < 120.0 {
        kit::centered_text(
            &painter,
            rect,
            if cx.total_entries == 0 {
                crate::lang::l("词库为空，请导入词表")
            } else {
                crate::lang::l("没有符合条件的词条")
            },
            f_cn(13.0),
            p.text_muted,
        );
        return;
    }
    let empty_lib = cx.total_entries == 0;
    let title = if empty_lib {
        crate::lang::l("词库为空")
    } else {
        crate::lang::l("没有找到匹配的词条")
    };
    let body = if empty_lib {
        crate::lang::l("导入一份词表 JSON 开始使用；格式有错时整份拒绝，主库保持原样。")
    } else {
        crate::lang::l("换个关键词，或调整筛选条件后再试。")
    };
    // Icon in a soft square.
    let ib = Rect::from_center_size(pos2(cx0, cy0 - 66.0), vec2(46.0, 46.0));
    painter.rect_filled(ib, r(12), p.accent_soft);
    kit::icon_centered(&painter, ib.center(), 22.0, &lucide::LIBRARY, p.accent_text);
    kit::centered_text(
        &painter,
        Rect::from_center_size(pos2(cx0, cy0 - 24.0), vec2(rect.width(), 26.0)),
        title,
        f_cn_bold(16.5),
        p.text,
    );
    kit::centered_text(
        &painter,
        Rect::from_center_size(pos2(cx0, cy0 + 4.0), vec2(rect.width(), 22.0)),
        &elide(
            &painter,
            body,
            f_cn(12.0),
            p.text_muted,
            rect.width() - 80.0,
        ),
        f_cn(12.0),
        p.text_muted,
    );
    let actions_y = cy0 + 26.0;
    let mut x = cx0 - 170.0;
    if empty_lib {
        if kit::child(
            ui,
            Rect::from_min_size(pos2(cx0 - 70.0, actions_y), vec2(150.0, 44.0)),
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(
                    Button::new(crate::lang::l("导入词表…"))
                        .variant(ButtonVariant::Default)
                        .size(BTN_TOUCH)
                        .icon(Glyph::Icon(lucide::UPLOAD)),
                )
                .clicked()
            },
        ) {
            out.pick_import = true;
        }
        return;
    }
    let query = !panel.search.is_empty();
    let filter_not_all = panel.filter != WordFilter::All;
    if query {
        if kit::child(
            ui,
            Rect::from_min_size(pos2(x, actions_y), vec2(132.0, 44.0)),
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(
                    Button::new(crate::lang::l("清空搜索"))
                        .variant(ButtonVariant::Outline)
                        .size(BTN_TOUCH)
                        .icon(Glyph::Icon(lucide::X)),
                )
                .clicked()
            },
        ) {
            panel.search.clear();
            out.status_msg = Some(crate::lang::l("已清空搜索").into());
        }
        x += 142.0;
    }
    if query || filter_not_all {
        let label = if query && filter_not_all {
            crate::lang::l("重置全部筛选")
        } else if filter_not_all {
            crate::lang::l("查看全部词条")
        } else {
            crate::lang::l("查看全部词条")
        };
        let w = measure(&painter, label, f_cn_bold(12.0), p.text).x + 58.0;
        if kit::child(
            ui,
            Rect::from_min_size(pos2(x, actions_y), vec2(w, 44.0)),
            Layout::top_down(Align::Min),
            |ui| {
                ui.add(
                    Button::new(label)
                        .variant(if query {
                            ButtonVariant::Default
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(BTN_TOUCH)
                        .icon(Glyph::Icon(lucide::LIST)),
                )
                .clicked()
            },
        ) {
            panel.search.clear();
            panel.filter = WordFilter::All;
            out.status_msg = Some(crate::lang::l("已重置全部筛选").into());
        }
    }
}

fn word_row(ui: &mut Ui, row: &WordRow, width: f32, out: &mut ControlResult) {
    let p = pal();
    let h = row_height(row);
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let row_id = ui.id().with(("word-row", row.key.clone()));
    let resp = ui
        .interact(rect, row_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hov = motion::tween(
        ui,
        row_id.with("hov"),
        if resp.hovered() { 1.0 } else { 0.0 },
        motion::HOVER,
    );
    let sel = motion::tween(
        ui,
        row_id.with("sel"),
        if row.selected { 1.0 } else { 0.0 },
        motion::STATE,
    );
    let press_level = motion::press(ui, row_id.with("press"), motion::held(ui, &resp, rect));
    let painter = ui.painter().clone();

    let inset = rect.shrink2(vec2(4.0, 2.0));
    let hover_fill = motion::fade(p.card_alt, hov);
    let fill = if sel > 0.002 {
        motion::mix(hover_fill, p.accent_soft, sel)
    } else {
        hover_fill
    };
    if fill.a() > 0 {
        painter.rect_filled(inset, r(10), fill);
    }
    kit::hline(
        &painter,
        rect.left() + 16.0,
        rect.right() - 16.0,
        rect.bottom(),
        p.line_soft,
    );
    if sel > 0.002 {
        let tick_h = (22.0 * sel).max(1.0);
        let tick = Rect::from_center_size(
            pos2(rect.left() + 4.5, rect.top() + 27.0),
            vec2(3.0, tick_h),
        );
        painter.rect_filled(tick, pill_corner(tick_h), motion::fade(p.accent, sel));
    }

    let cy = rect.top() + WORD_ROW_H / 2.0;
    let cb_slot = Rect::from_center_size(pos2(rect.left() + 26.0, cy), vec2(44.0, 44.0));
    let mut checked = row.selected;
    let cb_changed = kit::child(
        ui,
        cb_slot,
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.add(Checkbox::new(&mut checked).variant(CHECK_DECK))
                .changed()
        },
    );
    let over_cb = ui.rect_contains_pointer(cb_slot.expand2(vec2(3.0, 3.0)));

    let word_x = rect.left() + 54.0;
    let word_w = ((width * 0.265).clamp(118.0, 246.0)).min((width * 0.40).max(94.0));
    let arrow_x = rect.right() - 20.0;
    let text_right = rect.right() - 42.0;
    let word_color = motion::mix(p.text_secondary, p.text, sel);
    let wg = elide(
        &painter,
        &row.word,
        f_display_bold(19.0),
        word_color,
        word_w,
    );
    let ww = line(
        &painter,
        pos2(word_x, rect.top() + 16.0),
        &wg,
        f_display_bold(19.0),
        word_color,
    );
    let _ = ww;

    let mean_x = word_x + word_w + 16.0;
    let mean_max = (text_right - mean_x).max(40.0);
    let mean_color = motion::mix(p.text_muted, p.text_secondary, sel);
    let mg = elide(&painter, &row.meaning, f_cn(13.2), mean_color, mean_max);
    line(
        &painter,
        pos2(mean_x, rect.top() + 19.0),
        &mg,
        f_cn(13.2),
        mean_color,
    );
    let chev = if row.expanded {
        &lucide::CHEVRON_UP
    } else {
        &lucide::CHEVRON_DOWN
    };
    kit::icon_centered(&painter, pos2(arrow_x, cy), 15.0, chev, p.text_muted);

    if row.expanded {
        let mut y = rect.top() + WORD_ROW_H + 8.0;
        for (label, value) in &row.details {
            let ly = y + DETAIL_LINE_H / 2.0;
            let lx = word_x;
            line(
                &painter,
                pos2(lx, ly - 8.0),
                crate::lang::l(label),
                f_cn(10.8),
                p.text_muted,
            );
            let vx = word_x + 70.0;
            let vg = elide(
                &painter,
                value,
                f_cn(11.8),
                p.text_secondary,
                (rect.right() - 24.0 - vx).max(40.0),
            );
            line(
                &painter,
                pos2(vx, ly - 9.0),
                &vg,
                f_cn(11.8),
                p.text_secondary,
            );
            y += DETAIL_LINE_H;
        }
        if !row.hidden.is_empty() {
            y += 6.0;
            let mut x = word_x;
            for key in &row.hidden {
                let label = crate::lang::tf("{n} 已关闭展示", &[("n", &deck::hide_label(key))]);
                let f = f_cn(10.4);
                let tw = measure(&painter, &label, f.clone(), p.text_secondary).x;
                let chip = Rect::from_min_size(pos2(x, y), vec2(tw + 16.0, HIDDEN_LINE_H));
                kit::paint_pill(
                    &painter,
                    chip,
                    p.card_alt,
                    Some(p.card_line),
                    p.text_secondary,
                    &label,
                );
                x += tw + 16.0 + 6.0;
                if x > rect.right() - 30.0 {
                    break;
                }
            }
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
        format!("{} · {}", row.word, row.meaning),
        Some(row.selected),
    );
    if resp.clicked() && !over_cb {
        resp.request_focus();
    }
    // 可点区域约定：与 shadcn Checkbox 重叠的点击只归勾选；行其余部分展开明细。
    if cb_changed {
        out.toggle_select = Some(row.key.clone());
    } else if resp.clicked() && !over_cb {
        out.toggle_expand = Some(row.key.clone());
    } else if resp.has_focus()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
    {
        out.toggle_expand = Some(row.key.clone());
    }
}
