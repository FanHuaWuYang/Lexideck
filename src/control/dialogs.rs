//! 导入错误 / 词条冲突弹窗：保留真实导入流程的全部五种选择和取消出口。

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Frame, Layout, Margin, Rect, RichText, Sense, Stroke,
    Ui,
};
use shadcn_egui::components::button::{Button, ButtonVariant};
use shadcn_egui::icons::lucide;

use super::appearance::{self, f_cn, f_cn_bold, f_display, f_mono, pal, r, BTN_TOUCH};
use super::kit::{self, elide, line, tracked};
use super::{ConflictChoice, ControlResult, Ctx, TrayHintAction};

const DIALOG_W: f32 = 680.0;
const EDGE_GAP: f32 = 16.0;
const INNER_MARGIN: f32 = 24.0;
const ACTION_H: f32 = 44.0;

/// 一行右对齐的按钮。必须给 RTL 子 UI 一个确定高度：直接把 `Layout::right_to_left`
/// 叠在垂直布局里，`Align::Center` 会让它占满剩余高度；弹窗用自动尺寸的 Area 时，
/// 这份高度又会被下一帧当成新的可用高度，按钮和底部说明遂逐帧被推到窗口外。
fn action_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, ACTION_H),
        Layout::right_to_left(Align::Center),
        add,
    );
}

pub(super) fn draw(ui: &mut Ui, cx: &Ctx, r_out: &mut ControlResult) {
    let errors = cx.import.errors;
    let conflict = cx.import.conflict;
    if errors.is_empty() && conflict.is_none() {
        if cx.tray_hint {
            tray_hint(ui, r_out);
        }
        return;
    }
    let full = ui.max_rect();
    let p = pal();
    // 遮罩吞掉底下面板的点击。
    egui::Area::new(egui::Id::new("lexideck-modal-block"))
        .order(egui::Order::Foreground)
        .fixed_pos(full.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(full.size(), Sense::click_and_drag());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(110));
        });

    let w = DIALOG_W.min((full.width() - EDGE_GAP * 2.0).max(300.0));
    // 弹窗最多占满窗口，上下各留 EDGE_GAP。极端矮窗口时正文滚动，而不是让 Area
    // 被挤出屏幕——选择按钮和策略说明都在滚动内容里，正常支持的窗口尺寸无需滚动。
    let body_max_h = (full.height() - EDGE_GAP * 2.0 - INNER_MARGIN * 2.0).max(120.0);
    egui::Area::new(egui::Id::new("lexideck-modal"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(w);
            Frame::NONE
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.card_line))
                .corner_radius(r(16))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(w - INNER_MARGIN * 2.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    egui::ScrollArea::vertical()
                        .id_salt(if errors.is_empty() {
                            "lexideck-modal-conflict-scroll"
                        } else {
                            "lexideck-modal-error-scroll"
                        })
                        .max_height(body_max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if !errors.is_empty() {
                                error_body(ui, cx, r_out);
                            } else if let Some((i, n, word, old, new)) = conflict {
                                conflict_body(ui, cx, i, n, word, old, new, r_out);
                            }
                        });
                });
        });
}

/// 首次「关闭到托盘」前的图标定位提示。
///
/// Windows 11 默认把新图标收进 `^` 折叠区，应用无法自己固定。直接隐藏会让用户以为程序消失，
/// 所以第一次先把位置说清楚，并给出「打开任务栏设置 / 暂不隐藏 / 收进托盘」三条明确出口。
fn tray_hint(ui: &mut Ui, r_out: &mut ControlResult) {
    let full = ui.max_rect();
    egui::Area::new(egui::Id::new("lexideck-tray-hint-block"))
        .order(egui::Order::Foreground)
        .fixed_pos(full.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(full.size(), Sense::click_and_drag());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(110));
        });

    let w = DIALOG_W.min((full.width() - EDGE_GAP * 2.0).max(300.0));
    let p = pal();
    egui::Area::new(egui::Id::new("lexideck-tray-hint"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(w);
            Frame::NONE
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.card_line))
                .corner_radius(r(16))
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(w - INNER_MARGIN * 2.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    // 最短一档正文（中/英）也只有三百多点高（窗口最小 720×460）：
                    // 不套自动收缩的 ScrollArea。它和自动高度 Area 反复测量时会把按钮行
                    // 裁到视口外（实拍按钮只露出上半截）；固定高度按钮行 + 无滚动更稳。
                    tray_hint_body(ui, r_out);
                });
        });
}

fn tray_hint_body(ui: &mut Ui, r_out: &mut ControlResult) {
    let p = pal();
    heading(
        ui,
        &lucide::BELL_RING,
        p.accent_text,
        p.accent_soft,
        crate::lang::l("收进托盘前，先确认图标位置"),
        "TRAY / FIRST CLOSE",
    );
    ui.add_space(6.0);
    ui.add(
        egui::Label::new(
            RichText::new(crate::lang::l(
                "Windows 11 默认把新托盘图标收进任务栏右下角的 ^ 折叠区，程序不能自己把它固定到外面。",
            ))
            .font(f_cn(12.6))
            .color(p.text_secondary),
        )
        .wrap()
        .selectable(false),
    );
    ui.add_space(12.0);
    Frame::NONE
        .fill(p.card_alt)
        .corner_radius(r(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            hint_step(
                ui,
                "01",
                crate::lang::l(
                    "点「打开任务栏设置」，在「其他系统托盘图标」里打开 Lexideck，图标就会常驻在右下角。",
                ),
            );
            ui.add_space(6.0);
            hint_step(
                ui,
                "02",
                crate::lang::l(
                    "也可以直接收进托盘；以后找不到图标时，再启动一次 Lexideck 即可把面板唤回。",
                ),
            );
        });
    ui.add_space(10.0);
    ui.add(
        egui::Label::new(
            RichText::new(crate::lang::l("这个提示只在第一次收进托盘时出现。"))
                .font(f_cn(10.8))
                .color(p.text_muted),
        )
        .wrap()
        .selectable(false),
    );
    ui.add_space(14.0);
    action_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui
            .add(
                Button::new(crate::lang::l("收进托盘"))
                    .variant(ButtonVariant::Default)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.tray_hint_action = Some(TrayHintAction::Hide);
        }
        if ui
            .add(
                Button::new(crate::lang::l("暂不隐藏"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.tray_hint_action = Some(TrayHintAction::Dismiss);
        }
        if ui
            .add(
                Button::new(crate::lang::l("打开任务栏设置"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.tray_hint_action = Some(TrayHintAction::OpenSettings);
        }
    });
}

fn hint_step(ui: &mut Ui, number: &str, text: &str) {
    let p = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(
            egui::Label::new(
                RichText::new(number)
                    .font(f_mono(10.5))
                    .color(p.accent_text),
            )
            .selectable(false),
        );
        ui.add(
            egui::Label::new(RichText::new(text).font(f_cn(11.8)).color(p.text_secondary))
                .wrap()
                .selectable(false),
        );
    });
}

fn heading(
    ui: &mut Ui,
    icon: &shadcn_egui::components::icon::Icon,
    tint: Color32,
    bg: Color32,
    title: &str,
    code: &str,
) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let painter = ui.painter().clone();
    let icon_box = Rect::from_min_size(rect.min, vec2(40.0, 40.0));
    painter.rect_filled(icon_box, r(11), bg);
    kit::icon_centered(&painter, icon_box.center(), 20.0, icon, tint);
    let title = elide(
        &painter,
        title,
        f_cn_bold(16.0),
        p.text,
        rect.width() - 120.0,
    );
    line(
        &painter,
        pos2(rect.left() + 52.0, rect.top() + 4.0),
        &title,
        f_cn_bold(16.0),
        p.text,
    );
    tracked(
        &painter,
        pos2(rect.left() + 53.0, rect.top() + 26.0),
        code,
        f_display(8.8),
        p.text_muted,
        1.2,
    );
    ui.add_space(8.0);
}

fn error_body(ui: &mut Ui, cx: &Ctx, r_out: &mut ControlResult) {
    let p = pal();
    let title = crate::lang::tf("导入失败 · {f}", &[("f", &cx.import.file)]);
    heading(
        ui,
        &lucide::TRIANGLE_ALERT,
        p.danger,
        p.danger_bg,
        &title,
        "IMPORT REJECTED / LIBRARY UNCHANGED",
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new(crate::lang::l("这份文件没有被导入，主库保持原样："))
            .font(f_cn(12.4))
            .color(p.text_secondary),
    );
    ui.add_space(10.0);
    let list_bg = p.card_alt;
    let err_h = (ui.available_width().min(300.0)).max(80.0);
    let errs = cx.import.errors;
    let shown = errs.len().min(10);
    let list_h = (shown as f32 * 24.0 + 20.0).min(260.0);
    Frame::NONE
        .fill(list_bg)
        .corner_radius(r(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("lexideck-import-errors")
                .max_height(list_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for e in errs.iter().take(10) {
                        ui.label(
                            RichText::new(format!("· {e}"))
                                .font(f_cn(11.8))
                                .color(p.danger),
                        );
                        ui.add_space(3.0);
                    }
                    if errs.len() > 10 {
                        ui.label(
                            RichText::new(crate::lang::tf(
                                "…还有 {n} 条",
                                &[("n", &(errs.len() - 10))],
                            ))
                            .font(f_cn(11.0))
                            .color(p.text_muted),
                        );
                    }
                });
        });
    let _ = (
        err_h,
        f_mono(1.0),
        appearance::contrast(Color32::WHITE, Color32::BLACK),
    );
    ui.add_space(14.0);
    action_row(ui, |ui| {
        if ui
            .add(
                Button::new(crate::lang::l("知道了"))
                    .variant(ButtonVariant::Default)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.dismiss_dialog = true;
        }
    });
}

fn compare_line(ui: &mut Ui, label: &str, text: &str) {
    let p = pal();
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, r(9), p.card_alt);
    painter.rect_stroke(
        rect,
        r(9),
        Stroke::new(1.0, p.card_line),
        egui::StrokeKind::Inside,
    );
    let label = crate::lang::l(label);
    line(
        &painter,
        pos2(rect.left() + 12.0, rect.top() + 10.0),
        label,
        f_cn(11.2),
        p.text_muted,
    );
    let vx = rect.left() + 84.0;
    let val = elide(
        &painter,
        text,
        f_cn(12.4),
        p.text,
        (rect.right() - 12.0 - vx).max(40.0),
    );
    line(
        &painter,
        pos2(vx, rect.top() + 9.0),
        &val,
        f_cn(12.4),
        p.text,
    );
}

fn conflict_body(
    ui: &mut Ui,
    _cx: &Ctx,
    i: usize,
    n: usize,
    word: &str,
    old: &str,
    new: &str,
    r_out: &mut ControlResult,
) {
    let p = pal();
    let title = crate::lang::tf("导入冲突 · {i} / {n}", &[("i", &i), ("n", &n)]);
    heading(
        ui,
        &lucide::TRIANGLE_ALERT,
        p.warn,
        p.warn_bg,
        &title,
        "IMPORT CONFLICT / REVIEW REQUIRED",
    );
    ui.add_space(6.0);
    let msg = crate::lang::tf(
        "「{word}」在主库里已经存在，内容和这份文件里的不一样：",
        &[("word", &word)],
    );
    ui.add(egui::Label::new(RichText::new(msg).font(f_cn(12.5)).color(p.text_secondary)).wrap());
    ui.add_space(12.0);
    compare_line(ui, "主库里", old);
    ui.add_space(7.0);
    compare_line(ui, "这份文件", new);
    ui.add_space(16.0);
    action_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui
            .add(
                Button::new(crate::lang::l("替换"))
                    .variant(ButtonVariant::Default)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.resolve = Some(ConflictChoice::Replace);
        }
        if ui
            .add(
                Button::new(crate::lang::l("跳过"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.resolve = Some(ConflictChoice::Skip);
        }
        ui.add_space(8.0);
        if ui
            .add(
                Button::new(crate::lang::l("全部替换"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.resolve = Some(ConflictChoice::ReplaceAll);
        }
        if ui
            .add(
                Button::new(crate::lang::l("全部跳过"))
                    .variant(ButtonVariant::Outline)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.resolve = Some(ConflictChoice::SkipAll);
        }
        ui.add_space(8.0);
        if ui
            .add(
                Button::new(crate::lang::l("取消导入"))
                    .variant(ButtonVariant::Ghost)
                    .size(BTN_TOUCH),
            )
            .clicked()
        {
            r_out.cancel_import = true;
        }
    });
    ui.add_space(10.0);
    let help = crate::lang::tf(
        "「全部」= 对本次剩下的 {n} 条沿用同一选择；「取消导入」= 放弃本次导入，主库不动（也可以按 ESC）",
        &[("n", &(n.saturating_sub(i)))],
    );
    ui.add(
        egui::Label::new(RichText::new(help).font(f_cn(10.8)).color(p.text_muted))
            .wrap()
            .selectable(false),
    );
}
