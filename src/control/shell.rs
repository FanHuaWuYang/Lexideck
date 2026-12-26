//! 实装控制面板的外壳：左侧编号轨道、顶栏、状态底栏、可拖动标题栏与窗口按钮。
//!
//! 视觉上把 COMMAND DECK 的深色侧轨/编号/等宽标注与 LATTICE 的轻透卡片、
//! 圆形状态灯、触控尺度揉在一起；两种轮廓（圆角/直角）由当前外观统一驱动。

use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Layout, Rect, Sense, Stroke};
use shadcn_egui::icons::lucide;

use super::appearance::{self, pal, pill_corner, r};
use super::kit::{self, elide, line, measure, tracked};
use super::motion;
use super::{ControlResult, Ctx, PanelState, PanelTab};
use crate::config::Config;
use crate::theme::ThemeKind;

pub const TOPBAR_H: f32 = 54.0;
pub const FOOTER_H: f32 = 36.0;
pub const HEADER_H: f32 = 82.0;
pub const RAIL_EXPANDED: f32 = 196.0;
pub const RAIL_COMPACT: f32 = 84.0;

pub struct ShellLayout {
    pub full: Rect,
    pub rail: Rect,
    pub main: Rect,
    pub topbar: Rect,
    pub footer: Rect,
    pub content: Rect,
    pub rail_expanded: bool,
    pub pad_x: f32,
}

pub fn layout(full: Rect) -> ShellLayout {
    let rail_expanded = full.width() >= 960.0;
    let rail_w = if rail_expanded {
        RAIL_EXPANDED
    } else {
        RAIL_COMPACT
    };
    let rail = Rect::from_min_size(full.min, vec2(rail_w, full.height()));
    let main = Rect::from_min_max(pos2(full.left() + rail_w, full.top()), full.max);
    let topbar = Rect::from_min_size(main.min, vec2(main.width(), TOPBAR_H));
    let footer = Rect::from_min_max(
        pos2(main.left(), (full.bottom() - FOOTER_H).max(topbar.bottom())),
        main.max,
    );
    let pad_x = if main.width() >= 1160.0 {
        28.0
    } else if main.width() >= 820.0 {
        24.0
    } else {
        18.0
    };
    let content = Rect::from_min_max(
        pos2(main.left() + pad_x, topbar.bottom() + 12.0),
        pos2(
            (main.right() - pad_x).max(main.left() + pad_x + 1.0),
            (footer.top() - 8.0).max(topbar.bottom() + 13.0),
        ),
    );
    ShellLayout {
        full,
        rail,
        main,
        topbar,
        footer,
        content,
        rail_expanded,
        pad_x,
    }
}

pub fn theme_label(kind: ThemeKind) -> String {
    crate::lang::l(kind.label()).to_string()
}

fn pretty_date(today: &str) -> String {
    let mut it = today.split('-');
    let (Some(y), Some(m), Some(d)) = (it.next(), it.next(), it.next()) else {
        return today.to_string();
    };
    let y: i32 = match y.parse() {
        Ok(v) => v,
        Err(_) => return today.to_string(),
    };
    let m: u32 = match m.parse() {
        Ok(v) => v,
        Err(_) => return today.to_string(),
    };
    let d: u32 = match d.parse() {
        Ok(v) => v,
        Err(_) => return today.to_string(),
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return today.to_string();
    }
    // Sakamoto：0 = Sunday。
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let wd = (yy + yy / 4 - yy / 100 + yy / 400 + t[m as usize - 1] + d as i32).rem_euclid(7);
    let cn = crate::lang::l(["周日", "周一", "周二", "周三", "周四", "周五", "周六"][wd as usize]);
    format!("{y:04}.{m:02}.{d:02} · {cn}")
}

/// 整块面板：先铺背景，再画轨道/顶栏/底栏，最后进入当前页的内容矩形。
pub fn draw(
    ui: &mut egui::Ui,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    rows: &[super::WordRow],
    out: &mut ControlResult,
) {
    let full = ui.max_rect();
    let l = layout(full);
    let p = pal();
    let painter = ui.painter().clone();
    painter.rect_filled(full, 0.0, p.bg);
    // 极淡制图网格只留在主区的页面背景上；rail、顶栏和底栏都是实色。
    let grid = Rect::from_min_max(
        pos2(l.main.left(), l.topbar.bottom()),
        pos2(l.main.right(), l.footer.top()),
    );
    if grid.height() > 1.0 {
        kit::paint_canvas_grid(&painter, grid, 32.0);
    }
    painter.rect_filled(l.rail, 0.0, p.rail);
    painter.vline(
        l.rail.right() - 0.5,
        l.rail.y_range(),
        Stroke::new(1.0, p.rail_line),
    );
    painter.rect_filled(l.topbar, 0.0, p.topbar);
    kit::hline(
        &painter,
        l.topbar.left(),
        l.topbar.right(),
        l.topbar.bottom() - 1.0,
        p.line,
    );
    painter.rect_filled(l.footer, 0.0, p.status_bg);
    kit::hline(
        &painter,
        l.footer.left(),
        l.footer.right(),
        l.footer.top(),
        p.line,
    );

    // 触摸钩子：幂等确保；面板自身永不穿透。
    let top_hwnd = crate::window::find_window_by_title(crate::window::MAIN_TITLE);
    crate::window::ensure_touch_hook(top_hwnd);
    crate::window::ensure_touch_state_hwnd(top_hwnd, false);

    draw_rail(ui, &l, panel, cx, out);
    draw_topbar(ui, &l, cfg, panel, cx, out);
    draw_footer(ui, &l, cx);
    if out.exit && !cx.confirm_exit {
        out.exit = false;
        out.confirm_arm = true;
    }

    // 切页：旧页立即替换，新页按导航方向轻滑 14px 并淡入。位移只作用于页面绘制层，
    // 侧轨、顶栏、底栏保持稳定；0.24s 后完全回到原坐标，不留残影或偏移。
    let (dx, alpha) = motion::page_enter(ui, panel.tab.index() as u8);
    let page_rect = l.content.translate(vec2(dx, 0.0));
    kit::child(ui, page_rect, Layout::top_down(egui::Align::Min), |ui| {
        if alpha < 0.999 {
            ui.multiply_opacity(alpha.clamp(0.05, 1.0));
        }
        match panel.tab {
            PanelTab::Words => super::words::draw(ui, page_rect, panel, cx, rows, out),
            PanelTab::Cards => super::cards::draw(ui, page_rect, cfg, cx, out),
            PanelTab::Plans => super::plans::draw(ui, page_rect, panel, cx, out),
            PanelTab::Settings => super::settings::draw(ui, page_rect, cfg, panel, cx, out),
        }
    });
}

fn draw_rail(
    ui: &mut egui::Ui,
    l: &ShellLayout,
    panel: &mut PanelState,
    cx: &Ctx,
    out: &mut ControlResult,
) {
    let p = pal();
    let painter = ui.painter().clone();
    let expanded = l.rail_expanded;
    let rail = l.rail;

    // Brand mark: rounded square with a geometric L; wordmark in Bahnschrift.
    let mark_side = 38.0;
    let mark = Rect::from_min_size(
        pos2(
            if expanded {
                rail.left() + 18.0
            } else {
                rail.center().x - mark_side / 2.0
            },
            rail.top() + 22.0,
        ),
        vec2(mark_side, mark_side),
    );
    painter.rect_filled(mark, r(11), p.rail_mark_bg);
    kit::centered_text(
        &painter,
        mark,
        "L",
        appearance::f_display_bold(23.0),
        p.rail_mark_fg,
    );
    // 小小的角标让字标在两种轮廓下都保留一点仪表感。
    let notch = Rect::from_min_size(mark.min + vec2(mark.width() - 12.0, 6.0), vec2(4.0, 4.0));
    painter.rect_filled(notch, r(1), p.rail_mark_fg.gamma_multiply(0.70));
    if expanded {
        let x = mark.right() + 12.0;
        line(
            &painter,
            pos2(x, 20.0),
            "Lexideck",
            appearance::f_display_bold(21.5),
            p.rail_fg_strong,
        );
        tracked(
            &painter,
            pos2(x + 0.5, 45.0),
            "CONTROL DECK",
            appearance::f_display(9.2),
            p.rail_fg,
            1.65,
        );
        kit::hline(&painter, 18.0, rail.right() - 18.0, 84.0, p.rail_line);
        let y = 102.0;
        line(
            &painter,
            pos2(18.0, y),
            crate::lang::l("模块索引"),
            appearance::f_cn(10.8),
            p.rail_fg,
        );
        let right = format!("INDEX / 01–04");
        let rw = kit::tracked_size(&painter, &right, appearance::f_mono(8.4), p.rail_fg, 0.9);
        tracked(
            &painter,
            pos2(rail.right() - 18.0 - rw.x, y + 3.0),
            &right,
            appearance::f_mono(8.4),
            p.rail_fg,
            0.9,
        );
    } else {
        kit::hline(&painter, 16.0, rail.right() - 16.0, 84.0, p.rail_line);
    }

    let icons = [
        lucide::LIBRARY,
        lucide::WALLET_CARDS,
        lucide::CALENDAR_DAYS,
        lucide::SLIDERS_HORIZONTAL,
    ];
    let tabs = [
        PanelTab::Words,
        PanelTab::Cards,
        PanelTab::Plans,
        PanelTab::Settings,
    ];
    let y0 = if expanded { 126.0 } else { 104.0 };
    let item_h = if expanded { 62.0 } else { 72.0 };
    let gap = if expanded { 6.0 } else { 7.0 };
    let pitch = item_h + gap;
    let item_x = if expanded {
        rail.left() + 10.0
    } else {
        rail.left() + 8.0
    };
    let item_w = if expanded {
        rail.width() - 20.0
    } else {
        rail.width() - 16.0
    };
    let items: Vec<Rect> = (0..tabs.len())
        .map(|i| Rect::from_min_size(pos2(item_x, y0 + i as f32 * pitch), vec2(item_w, item_h)))
        .collect();
    let selected_idx = panel.tab.index().min(tabs.len() - 1);

    // 先收集真实交互的悬停/按压/选中级别。当前项底色用淡入淡出接替，
    // 另用左侧一根细线平滑滑到新位置：既保留方向感，也不让整块底色压过中间的菜单文字。
    let mut resps = Vec::with_capacity(tabs.len());
    let mut press_levels = Vec::with_capacity(tabs.len());
    let mut hover_levels = Vec::with_capacity(tabs.len());
    let mut select_levels = Vec::with_capacity(tabs.len());
    for (i, tab) in tabs.iter().copied().enumerate() {
        let item = items[i];
        let label = format!("{} {}", i + 1, tab.label());
        let resp = kit::hit(
            ui,
            item,
            ui.id().with(("rail-nav", i)),
            egui::Role::Button,
            &label,
            Some(panel.tab == tab),
        );
        let level = motion::press(
            ui,
            ui.id().with(("rail-nav-press", i)),
            motion::held(ui, &resp, item),
        );
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        let hov = motion::tween(
            ui,
            ui.id().with(("rail-nav-hover", i)),
            if hot { 1.0 } else { 0.0 },
            motion::HOVER,
        );
        let sel = motion::tween(
            ui,
            ui.id().with(("rail-nav-select", i)),
            if panel.tab == tab { 1.0 } else { 0.0 },
            // 底色只做很短的交接，避免长时间停在发灰的中间色；
            // 方向感交给下面那根 280ms 滑行的细标记线。
            0.10,
        );
        resps.push(resp);
        press_levels.push(level);
        hover_levels.push(hov);
        select_levels.push(sel);
    }

    // 每项自己的底色只做颜色过渡；不会有一块墨色矩形从别的菜单文字上压过去。
    for i in 0..tabs.len() {
        let rest_bg = motion::fade(p.rail_hover, hover_levels[i]);
        let fill = motion::mix(rest_bg, p.rail_active_bg, select_levels[i]);
        if fill.a() > 0 {
            let fill_rect = if i == selected_idx {
                items[i]
                    .shrink(0.9 * press_levels[i])
                    .translate(vec2(0.0, 0.7 * press_levels[i]))
            } else {
                items[i]
            };
            painter.rect_filled(fill_rect, r(12), fill);
        }
    }
    let marker_target = items[selected_idx].center().y;
    let marker_y = motion::tween(
        ui,
        ui.id().with("rail-indicator-y"),
        marker_target,
        motion::NAV,
    );
    let marker_color = if p.is_dark {
        p.rail_mark_bg
    } else {
        appearance::focus_color(&p)
    };
    let marker = Rect::from_center_size(pos2(rail.left() + 3.0, marker_y), vec2(3.0, 24.0));
    painter.rect_filled(marker, r(2), marker_color);

    for (i, tab) in tabs.iter().copied().enumerate() {
        let item = items[i];
        let rest_fg = motion::mix(p.rail_fg, p.rail_fg_strong, hover_levels[i]);
        let fg = motion::mix(rest_fg, p.rail_active_fg, select_levels[i]);
        if expanded {
            let idx = format!("{:02}", i + 1);
            tracked(
                &painter,
                pos2(item.left() + 15.0, item.top() + 8.0),
                &idx,
                appearance::f_mono(9.2),
                fg,
                0.8,
            );
            line(
                &painter,
                pos2(item.left() + 14.0, item.top() + 20.0),
                tab.label(),
                appearance::f_cn_bold(16.4),
                fg,
            );
            tracked(
                &painter,
                pos2(item.left() + 15.0, item.top() + 45.0),
                tab.code(),
                appearance::f_display(8.2),
                fg,
                1.25,
            );
            let ic_rect = Rect::from_center_size(
                pos2(item.right() - 29.0, item.center().y),
                vec2(19.0, 19.0),
            );
            kit::ic(&painter, ic_rect, &icons[i], fg);
        } else {
            let ix = item.center().x;
            let idx = format!("{:02}", i + 1);
            let iw = kit::tracked_size(&painter, &idx, appearance::f_mono(8.8), fg, 0.6);
            tracked(
                &painter,
                pos2(item.right() - 7.0 - iw.x, item.top() + 8.0),
                &idx,
                appearance::f_mono(8.8),
                fg,
                0.6,
            );
            kit::icon_centered(&painter, pos2(ix, item.top() + 29.0), 23.0, &icons[i], fg);
            let tw = measure(&painter, tab.label(), appearance::f_cn_bold(12.4), fg).x;
            line(
                &painter,
                pos2(ix - tw / 2.0, item.top() + 48.0),
                tab.label(),
                appearance::f_cn_bold(12.4),
                fg,
            );
        }
        if i != selected_idx && press_levels[i] > 0.002 {
            motion::press_wash(&painter, item, appearance::r_u8(12), press_levels[i], &p);
        }
        if resps[i].has_focus() {
            kit::focus_ring(&painter, item, 12, p.rail_fg_strong);
        }
    }
    let nav_bottom = y0 + tabs.len() as f32 * pitch;
    for (i, tab) in tabs.iter().copied().enumerate() {
        if kit::activate(ui, &resps[i]) {
            resps[i].request_focus();
            if panel.tab != tab {
                panel.tab = tab;
                out.status_msg = Some(crate::lang::tf(
                    "已打开「{page}」页",
                    &[("page", &tab.label())],
                ));
            }
        }
    }

    // Rail footer: live console readout (expanded) or a compact LED/version (narrow).
    let console_h = 102.0;
    let console = Rect::from_min_max(
        pos2(rail.left() + 12.0, rail.bottom() - 16.0 - console_h),
        pos2(rail.right() - 12.0, rail.bottom() - 16.0),
    );
    if expanded && console.top() >= nav_bottom + 8.0 {
        painter.rect_filled(console, r(12), p.rail_hover);
        painter.rect_stroke(
            console,
            r(12),
            Stroke::new(1.0, p.rail_line),
            egui::StrokeKind::Inside,
        );
        tracked(
            &painter,
            pos2(console.left() + 13.0, console.top() + 12.0),
            "LIVE CONSOLE",
            appearance::f_mono(8.4),
            p.rail_fg,
            1.1,
        );
        kit::dot(
            &painter,
            pos2(console.right() - 15.0, console.top() + 18.0),
            3.2,
            p.success,
        );
        let shown_now = motion::roll_u32(
            ui,
            ui.id().with("rail-console-shown"),
            cx.shown as u32,
            motion::ROLL,
        ) as usize;
        let num = kit::fmt_count(shown_now);
        let nw = line(
            &painter,
            pos2(console.left() + 12.0, console.top() + 29.0),
            &num,
            appearance::f_display_bold(29.0),
            p.rail_fg_strong,
        );
        line(
            &painter,
            pos2(console.left() + 17.0 + nw.x, console.top() + 45.0),
            crate::lang::l("张词卡上屏"),
            appearance::f_cn(11.4),
            p.rail_fg,
        );
        kit::hline(
            &painter,
            console.left() + 12.0,
            console.right() - 12.0,
            console.top() + 70.0,
            p.rail_line,
        );
        let selected_now = motion::roll_u32(
            ui,
            ui.id().with("rail-console-selected"),
            cx.selected as u32,
            motion::ROLL,
        ) as usize;
        let left = if crate::lang::current() == crate::lang::Lang::En {
            format!("Selected {selected_now}")
        } else {
            crate::lang::tf("已选 {n} 词", &[("n", &selected_now)])
        };
        line(
            &painter,
            pos2(console.left() + 13.0, console.top() + 79.0),
            &left,
            appearance::f_cn(11.0),
            p.rail_fg,
        );
        let mode = if crate::lang::current() == crate::lang::Lang::En {
            if cx.screen_auto {
                "AUTO"
            } else {
                "MANUAL"
            }
        } else if cx.screen_auto {
            crate::lang::l("按今日展示")
        } else {
            crate::lang::l("手动展示")
        };
        let mw = measure(
            &painter,
            mode,
            appearance::f_cn_bold(11.0),
            p.rail_fg_strong,
        )
        .x;
        line(
            &painter,
            pos2(console.right() - 13.0 - mw, console.top() + 79.0),
            mode,
            appearance::f_cn_bold(11.0),
            p.rail_fg_strong,
        );
    } else {
        let fy = rail.bottom() - 28.0;
        kit::dot(&painter, pos2(rail.center().x, fy), 3.0, p.success);
        kit::tracked_center(
            &painter,
            pos2(rail.center().x, fy + 16.0),
            "v0.2.1",
            appearance::f_mono(9.0),
            p.rail_fg,
            0.6,
        );
    }
}

fn title_button(
    ui: &mut egui::Ui,
    rect: Rect,
    icon: &shadcn_egui::components::icon::Icon,
    label: &str,
    danger: bool,
) -> bool {
    let p = pal();
    let id = ui.id().with(("title-button", label));
    let resp = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let hov = motion::tween(
        ui,
        id.with("hover"),
        if hot { 1.0 } else { 0.0 },
        motion::HOVER,
    );
    if hov > 0.002 {
        let fill = if danger {
            motion::fade(p.danger, hov)
        } else {
            motion::fade(p.card_hover, hov)
        };
        ui.painter().rect_filled(rect, r(8), fill);
    }
    let col = if danger {
        motion::mix(p.text_muted, Color32::WHITE, hov)
    } else {
        motion::mix(p.text_muted, p.text, hov)
    };
    kit::icon_centered(ui.painter(), rect.center(), 16.0, icon, col);
    kit::report(&resp, egui::Role::Button, label, None);
    if resp.has_focus() {
        kit::focus_ring(ui.painter(), rect, 8, appearance::focus_color(&p));
    }
    kit::activate(ui, &resp)
}

fn draw_topbar(
    ui: &mut egui::Ui,
    l: &ShellLayout,
    cfg: &mut Config,
    panel: &mut PanelState,
    cx: &Ctx,
    out: &mut ControlResult,
) {
    let p = pal();
    let painter = ui.painter().clone();
    let top = l.topbar;
    let cy = top.center().y;
    let pad = l.pad_x;

    // Draggable title strip (touch-aware; same contract as the original panel).
    let drag_right = (top.right() - 330.0).max(top.left() + 160.0);
    let drag_rect = Rect::from_min_max(top.min, pos2(drag_right, top.bottom()));
    let drag = ui.interact(drag_rect, ui.id().with("titlebar"), Sense::drag());
    let top_hwnd = crate::window::find_window_by_title(crate::window::MAIN_TITLE);
    if drag.drag_started() {
        panel.drag_from = crate::window::pos_now_px(top_hwnd)
            .zip(crate::window::last_touch_screen_px_any(top_hwnd));
        panel.drag_by_touch = ui.input(|i| i.any_touches());
    }
    if drag.dragged() {
        if panel.drag_by_touch {
            // 触摸：手动移动（系统 StartDrag 只认鼠标，触摸拖不动）。
            if let Some((w0, p0)) = panel.drag_from {
                if let Some(cur) = crate::window::last_touch_screen_px_any(top_hwnd) {
                    let ppp = ui.ctx().pixels_per_point();
                    let target = crate::window::drag_target(w0, p0, cur) / ppp;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::OuterPosition(target));
                }
            }
        } else {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
    if drag.drag_stopped() {
        panel.drag_from = None;
        panel.drag_by_touch = false;
    }

    // Left: breadcrumb "控制面板 / 词表 · VOCABULARY".
    let mut x = top.left() + pad;
    painter.rect_filled(
        Rect::from_center_size(pos2(x + 1.5, cy), vec2(3.0, 15.0)),
        r(1),
        p.accent,
    );
    x += 10.0;
    let crumb = crate::lang::l("控制面板");
    let cw = line(
        &painter,
        pos2(x, cy - 8.0),
        crumb,
        appearance::f_cn_bold(12.6),
        p.text,
    );
    x += cw.x + 8.0;
    let slash_color = p.text_faint;
    line(
        &painter,
        pos2(x, cy - 8.0),
        "/",
        appearance::f_ui(13.0),
        slash_color,
    );
    x += measure(&painter, "/", appearance::f_ui(13.0), slash_color).x + 8.0;
    let active_label = panel.tab.label();
    let aw = line(
        &painter,
        pos2(x, cy - 8.0),
        active_label,
        appearance::f_cn_bold(12.8),
        p.accent_text,
    );
    x += aw.x + 12.0;
    let code = panel.tab.code();
    tracked(
        &painter,
        pos2(x, cy - 6.0),
        code,
        appearance::f_display(9.4),
        p.text_muted,
        1.35,
    );

    // Right cluster is laid out from measured widths so both languages fit.
    let show_date = top.width() >= 860.0;
    let mut show_theme_label = top.width() >= 720.0;
    let theme_text = format!(
        "{} · {}",
        crate::lang::l("主题"),
        theme_label(ThemeKind::parse(&cfg.theme))
    );
    let theme_tw = measure(&painter, &theme_text, appearance::f_cn_bold(11.6), p.text).x;
    let date_text = pretty_date(cx.today);
    let date_w = 15.0
        + 7.0
        + measure(
            &painter,
            &date_text,
            appearance::f_cn(11.4),
            p.text_secondary,
        )
        .x
        + 22.0;
    let run_text = crate::lang::l("运行中");
    let run_w =
        15.0 + 9.0 + measure(&painter, run_text, appearance::f_cn_bold(11.2), p.text).x + 14.0;
    // Window buttons: 2×38 + gap, plus cluster gaps.
    let buttons_w = 78.0;
    let mut theme_w = if show_theme_label {
        theme_tw + 15.0 + 8.0 + 24.0
    } else {
        40.0
    };
    let left_end = x
        + measure(&painter, code, appearance::f_display(9.4), p.text_muted).x
        + 1.35 * code.chars().count() as f32;
    let mut needed = buttons_w + 10.0 + theme_w + 8.0 + run_w + 20.0;
    if show_date {
        needed += date_w + 8.0;
    }
    if left_end + 24.0 + needed > top.right() - pad {
        show_theme_label = false;
        theme_w = 40.0;
        needed = buttons_w
            + 10.0
            + theme_w
            + 8.0
            + run_w
            + 20.0
            + if show_date { date_w + 8.0 } else { 0.0 };
    }
    let show_date = show_date && left_end + 24.0 + needed <= top.right() - pad;

    let btn_h = 38.0;
    let close = Rect::from_center_size(pos2(top.right() - pad - 19.0, cy), vec2(btn_h, btn_h));
    let min = Rect::from_center_size(pos2(close.left() - 4.0 - 19.0, cy), vec2(btn_h, btn_h));
    if title_button(ui, close, &lucide::X, crate::lang::l("关闭"), true) {
        out.exit = true;
    }
    if title_button(ui, min, &lucide::MINUS, crate::lang::l("最小化"), false) {
        out.minimize = true;
    }

    let mut right = min.left() - 12.0;
    // Quick theme cycle.
    let chip = Rect::from_min_size(pos2(right - theme_w, cy - 19.0), vec2(theme_w, 38.0));
    let chip_id = ui.id().with("topbar-theme");
    let resp = kit::hit(
        ui,
        chip,
        chip_id,
        egui::Role::Button,
        &format!(
            "{} ({})",
            crate::lang::l("快速切换主题"),
            theme_label(ThemeKind::parse(&cfg.theme))
        ),
        None,
    );
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let hov = motion::tween(
        ui,
        chip_id.with("hover"),
        if hot { 1.0 } else { 0.0 },
        motion::HOVER,
    );
    let press_level = motion::press(ui, chip_id.with("press"), motion::held(ui, &resp, chip));
    kit::rr(
        &painter,
        chip,
        10,
        motion::mix(p.card, p.card_hover, hov),
        Some(p.card_line),
    );
    kit::icon_centered(
        &painter,
        pos2(chip.left() + 20.0, cy),
        16.0,
        &lucide::PALETTE,
        p.accent_text,
    );
    if show_theme_label {
        line(
            &painter,
            pos2(chip.left() + 34.0, cy - 9.0),
            &theme_text,
            appearance::f_cn_bold(11.6),
            p.text,
        );
    }
    if press_level > 0.002 {
        motion::press_wash(&painter, chip, appearance::r_u8(10), press_level, &p);
    }
    if resp.has_focus() {
        kit::focus_ring(&painter, chip, 10, appearance::focus_color(&p));
    }
    if kit::activate(ui, &resp) {
        let kind = ThemeKind::parse(&cfg.theme);
        let order = [
            ThemeKind::Plain,
            ThemeKind::Wuling,
            ThemeKind::Rhine,
            ThemeKind::Yellow,
        ];
        let pos = order.iter().position(|k| *k == kind).unwrap_or(0);
        let next = order[(pos + 1) % order.len()];
        cfg.theme = next.as_str().to_string();
        out.changed = true;
        out.status_msg = Some(crate::lang::tf(
            "主题已切换为「{theme}」",
            &[("theme", &theme_label(next))],
        ));
    }
    right = chip.left() - 8.0;

    // Running status pill.
    let run = Rect::from_min_size(pos2(right - run_w, cy - 15.0), vec2(run_w, 30.0));
    painter.rect_filled(run, pill_corner(30.0), p.success_bg);
    kit::dot(&painter, pos2(run.left() + 14.0, cy), 3.3, p.success);
    line(
        &painter,
        pos2(run.left() + 24.0, cy - 8.0),
        run_text,
        appearance::f_cn_bold(11.2),
        p.text,
    );
    right = run.left() - 8.0;

    if show_date {
        let date = Rect::from_min_size(pos2(right - date_w, cy - 15.0), vec2(date_w, 30.0));
        kit::rr(&painter, date, 10, p.card, Some(p.card_line));
        kit::icon_centered(
            &painter,
            pos2(date.left() + 16.0, cy),
            14.0,
            &lucide::CALENDAR,
            p.text_secondary,
        );
        line(
            &painter,
            pos2(date.left() + 28.0, cy - 8.0),
            &date_text,
            appearance::f_cn(11.4),
            p.text_secondary,
        );
    }
    let _ = &mut x;
}

fn draw_footer(ui: &mut egui::Ui, l: &ShellLayout, cx: &Ctx) {
    let p = pal();
    let painter = ui.painter().clone();
    let rect = l.footer;
    let cy = rect.center().y;
    let x0 = rect.left() + l.pad_x;
    let right_end = rect.right() - l.pad_x;
    let (n_now, _, _) = super::plan_counts(cx.plan_rows);

    let (status, color) = if cx.confirm_exit {
        (
            crate::lang::l("再点一次「×」退出程序（5 秒内有效）").to_string(),
            p.danger,
        )
    } else if !cx.status.is_empty() {
        (crate::lang::l(cx.status).to_string(), p.text_secondary)
    } else {
        (
            crate::lang::tf(
                "运行中 · 今日 {today} · 生效 {active} 条 / 上屏 {shown} 张 · 主库 {lib}",
                &[
                    ("today", &cx.today),
                    ("active", &n_now),
                    ("shown", &cx.shown),
                    ("lib", &cx.lib_label),
                ],
            ),
            p.text_muted,
        )
    };
    // Right cluster: version always, library meta only on wide windows.
    let version = "LEXIDECK · v0.2.1";
    let vw = kit::tracked_size(
        &painter,
        version,
        appearance::f_mono(8.6),
        p.text_faint,
        0.8,
    )
    .x;
    tracked(
        &painter,
        pos2(right_end - vw, cy - 6.0),
        version,
        appearance::f_mono(8.6),
        p.text_faint,
        0.8,
    );
    let mut text_right = right_end - vw - 22.0;
    if rect.width() >= 980.0 {
        let meta = format!(
            "{} · {} · {} {}",
            crate::lang::l("主库"),
            cx.lib_label,
            kit::fmt_count(cx.total_entries),
            crate::lang::l("条")
        );
        let mw = measure(&painter, &meta, appearance::f_cn(10.8), p.text_muted).x;
        let mx = text_right - mw;
        line(
            &painter,
            pos2(mx, cy - 8.0),
            &meta,
            appearance::f_cn(10.8),
            p.text_muted,
        );
        kit::dot(&painter, pos2(mx - 10.0, cy), 1.8, p.line);
        text_right = mx - 22.0;
    }
    let dot = if cx.confirm_exit {
        p.danger
    } else if !cx.warns.is_empty() {
        p.warn
    } else {
        p.success
    };
    // 反馈变化时文字轻滑入，左侧小灯扩散一圈淡晕；两者只播一次后回到静息。
    let status_key = motion::text_key(&status);
    let enter = motion::keyed_enter(
        ui,
        ui.id().with("footer-status-enter"),
        status_key,
        motion::FEEDBACK,
    );
    let pulse = motion::change_pulse(
        ui,
        ui.id().with("footer-status-pulse"),
        status_key,
        motion::POP,
    );
    let dot_pos = pos2(x0 + 4.0, cy);
    if pulse > 0.002 {
        painter.circle_filled(
            dot_pos,
            3.2 + 8.0 * pulse,
            motion::fade(dot, 0.24 * (1.0 - pulse)),
        );
    }
    kit::dot(&painter, dot_pos, 3.2 + 0.4 * pulse, dot);
    let max_w = (text_right - (x0 + 16.0)).max(40.0);
    let shown = elide(&painter, &status, appearance::f_cn(11.2), color, max_w);
    line(
        &painter,
        pos2(x0 + 16.0, cy - 8.0 + (1.0 - enter) * 4.0),
        &shown,
        appearance::f_cn(11.2),
        motion::fade(color, 0.30 + 0.70 * enter),
    );
}

/// 页头：编号眉题 + 大标题 + 一句说明。返回正文区域起始 y。
pub fn paint_header(ui: &egui::Ui, rect: Rect, tab: PanelTab, reserved_right: f32) -> f32 {
    let p = pal();
    let painter = ui.painter();
    let (_desc_en, desc_cn) = match tab {
        PanelTab::Words => ("TODAY'S CLASSROOM LEXICON", "今日课堂词表"),
        PanelTab::Cards => ("LIVE CARD COMPOSER", "卡片工坊"),
        PanelTab::Plans => ("SCHEDULE & BATCHES", "日程与批次"),
        PanelTab::Settings => ("PREFERENCES & ABOUT", "偏好与关于"),
    };
    let code = format!("{:02} / {}", tab.index() + 1, tab.code());
    kit::eyebrow(
        painter,
        pos2(rect.left(), rect.top() + 2.0),
        &code,
        crate::lang::l(desc_cn),
        &p,
    );
    let title = tab.label();
    let ty = rect.top() + 20.0;
    let ts = line(
        painter,
        pos2(rect.left(), ty),
        title,
        appearance::f_cn_bold(30.0),
        p.text,
    );
    let subtitle = match tab {
        PanelTab::Words => crate::lang::l("管理今日课堂的词库批次，挑选此刻要送上大屏的词。"),
        PanelTab::Cards => crate::lang::l("把词表调成课堂上的一屏好卡，字号与上屏队列即时联动。"),
        PanelTab::Plans => crate::lang::l("查看今日、即将开始与已经结束的展示排期，按需启停。"),
        PanelTab::Settings => crate::lang::l("主题、轮廓、层级与课堂行为都在这里；更改即时生效。"),
    };
    let sx = rect.left() + ts.x + 18.0;
    let max_w = rect.right() - reserved_right - 18.0 - sx;
    if max_w > 80.0 {
        let f = appearance::f_cn(12.3);
        let sh = measure(painter, subtitle, f.clone(), p.text_muted).y;
        let sy = ty + (ts.y - sh) / 2.0 + 3.0;
        let shown = elide(painter, subtitle, f.clone(), p.text_muted, max_w);
        line(painter, pos2(sx, sy), &shown, f, p.text_muted);
    }
    rect.top() + HEADER_H
}

/// 页面顶部右侧的动作区：给页面一个精确的矩形，由 shadcn Button 自行量宽。
pub fn header_actions_rect(content: Rect, width: f32) -> Rect {
    Rect::from_min_size(
        pos2(content.right() - width, content.top() + 18.0),
        vec2(width, 46.0),
    )
}

pub fn show_header_actions(
    ui: &mut egui::Ui,
    content: Rect,
    width: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let rect = header_actions_rect(content, width);
    kit::child(ui, rect, Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui);
    });
}
