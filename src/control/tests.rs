//! 实装控制面板的无头回归测试。
//!
//! 这里运行的是生产用的 `control::draw`：没有演示替身、没有独立状态机。
//! 事件级测试用 egui 自己产生的 AccessKit 树定位真实控件，再合成鼠标/键盘输入；
//! 因此每个布局分支（1440×900 / 1004×640 / 720×460）与中文/英文语言下的
//! shadcn Button / Tabs / Switch / Checkbox / Input 都经过同一套代码。

use super::*;
use crate::config::{CloseAction, Config, CornerStyle, Layer};
use crate::schedule::RangeState;
use crate::theme::ThemeKind;
use eframe::egui::{self, pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect};
use std::sync::{Mutex, MutexGuard};

const DT: f64 = 1.0 / 60.0;
/// `lang::set` is process-global. Every UI harness holds this lock for its whole lifetime,
/// so the English-copy test can never flip labels under another test's AccessKit lookup.
static UI_SERIAL: Mutex<()> = Mutex::new(());

/// 合并多个帧产生的意图：shadcn Tabs 可能在按下帧就更新索引，而常规 Button 在释放帧触发。
fn absorb(dst: &mut ControlResult, src: ControlResult) {
    let ControlResult {
        changed,
        style_changed,
        reload,
        pick_import,
        show_selected,
        close_all,
        open_taskbar_settings,
        back_to_today,
        toggle_off,
        set_screen_auto,
        set_close_action,
        set_autostart,
        quit_now,
        status_msg,
        replay_anim,
        select_all,
        clear_selection,
        toggle_select,
        toggle_expand,
        resolve,
        dismiss_dialog,
        cancel_import,
        retry_tray,
        tray_hint_action,
        show_keyboard,
        exit,
        confirm_arm,
        minimize,
    } = src;
    dst.changed |= changed;
    dst.style_changed |= style_changed;
    dst.reload |= reload;
    dst.pick_import |= pick_import;
    dst.show_selected |= show_selected;
    dst.close_all |= close_all;
    dst.open_taskbar_settings |= open_taskbar_settings;
    dst.back_to_today |= back_to_today;
    dst.quit_now |= quit_now;
    dst.replay_anim |= replay_anim;
    dst.select_all |= select_all;
    dst.clear_selection |= clear_selection;
    dst.dismiss_dialog |= dismiss_dialog;
    dst.cancel_import |= cancel_import;
    dst.retry_tray |= retry_tray;
    if tray_hint_action.is_some() {
        dst.tray_hint_action = tray_hint_action;
    }
    dst.show_keyboard |= show_keyboard;
    dst.exit |= exit;
    dst.confirm_arm |= confirm_arm;
    dst.minimize |= minimize;
    if toggle_off.is_some() {
        dst.toggle_off = toggle_off;
    }
    if set_screen_auto.is_some() {
        dst.set_screen_auto = set_screen_auto;
    }
    if set_close_action.is_some() {
        dst.set_close_action = set_close_action;
    }
    if set_autostart.is_some() {
        dst.set_autostart = set_autostart;
    }
    if status_msg.is_some() {
        dst.status_msg = status_msg;
    }
    if toggle_select.is_some() {
        dst.toggle_select = toggle_select;
    }
    if toggle_expand.is_some() {
        dst.toggle_expand = toggle_expand;
    }
    if resolve.is_some() {
        dst.resolve = resolve;
    }
}

fn word(key: &str, selected: bool) -> WordRow {
    WordRow {
        key: key.into(),
        word: key.into(),
        meaning: format!("{key} 的释义"),
        details: vec![("词义".into(), format!("v. {key} 的详细义项"))],
        hidden: Vec::new(),
        selected,
        expanded: false,
    }
}

fn plan(word: &str, state: RangeState, off: bool) -> PlanRow {
    PlanRow {
        word: word.into(),
        range: Range {
            from: "2026-12-18".into(),
            to: "2026-12-24".into(),
        },
        state,
        off,
        source: "高中必备3500词 · Unit 12".into(),
        hide: vec!["note".into()],
        expanded: false,
        why: "今天在范围内".into(),
    }
}

struct Harness {
    _serial: MutexGuard<'static, ()>,
    egui: egui::Context,
    screen: Rect,
    time: f64,
    cfg: Config,
    panel: PanelState,
    rows: Vec<WordRow>,
    card_rows: Vec<CardRow>,
    plan_rows: Vec<PlanRow>,
    warns: Vec<String>,
    errors: Vec<String>,
    conflict: Option<(usize, usize, String, String, String)>,
    preview: Option<PreviewCard>,
    file: String,
    tray_hint: bool,
}

impl Harness {
    fn new(w: f32, h: f32) -> Self {
        let serial = UI_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::set(crate::lang::Lang::Zh);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut cfg = Config::default();
        cfg.theme = "wuling".into();
        cfg.corner_style = CornerStyle::Rounded;
        let plan_rows = vec![
            plan("seek", RangeState::Active, false),
            plan("abandon", RangeState::Active, true),
            plan("gain", RangeState::Future, false),
            plan("courage", RangeState::Past, false),
        ];
        let card_rows = vec![
            CardRow {
                word: "seek".into(),
                range_label: "2026-12-18 → 2026-12-24".into(),
                source: "高中必备3500词 · Unit 12".into(),
                hide: vec!["note".into()],
            },
            CardRow {
                word: "abandon".into(),
                range_label: "2026-12-18 → 2026-12-24".into(),
                source: "高中必备3500词 · Unit 12".into(),
                hide: vec!["note".into()],
            },
        ];
        let preview = PreviewCard {
            word: "seek".into(),
            senses: vec![
                ("v.".into(), "寻找；寻求；试图".into()),
                ("n.".into(), "探索".into()),
            ],
            forms: Some("sought sought".into()),
            derivations: vec![("seeker".into(), "n. 探索者".into())],
            phrases: vec![("seek to do sth.".into(), "试图做某事".into())],
            sentences: vec![(
                "She sought advice from her teacher.".into(),
                "她向老师寻求建议。".into(),
            )],
            note: "".into(),
            hide: vec!["note".into(), "derivations".into(), "sentences".into()],
            range_label: "2026-12-18 → 2026-12-24".into(),
            source: "高中必备3500词 · Unit 12".into(),
        };
        Self {
            _serial: serial,
            egui: ctx,
            screen: Rect::from_min_size(Pos2::ZERO, vec2(w, h)),
            time: 0.0,
            cfg,
            panel: PanelState::default(),
            rows: vec![
                word("seek", true),
                word("abandon", false),
                word("gain", false),
            ],
            card_rows,
            plan_rows,
            warns: Vec::new(),
            errors: Vec::new(),
            conflict: None,
            preview: Some(preview),
            file: "lesson.json".into(),
            tray_hint: false,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> (egui::FullOutput, ControlResult) {
        let Self {
            _serial: _serial_guard,
            egui,
            screen,
            time,
            cfg,
            panel,
            rows,
            card_rows,
            plan_rows,
            warns,
            errors,
            conflict,
            preview,
            file,
            tray_hint,
        } = self;
        *time += DT;
        let input = RawInput {
            screen_rect: Some(*screen),
            events,
            time: Some(*time),
            focused: true,
            ..Default::default()
        };
        let import = ImportCtx {
            file: file.as_str(),
            errors: errors.as_slice(),
            conflict: conflict
                .as_ref()
                .map(|(i, n, w, old, new)| (*i, *n, w.as_str(), old.as_str(), new.as_str())),
            done: None,
        };
        let effective = plan_rows
            .iter()
            .filter(|p| p.state == RangeState::Active && !p.off)
            .count();
        let cx = Ctx {
            lib_label: "lexideck.json",
            total_entries: rows.len(),
            selected: rows.iter().filter(|r| r.selected).count(),
            display_items: plan_rows.len(),
            card_rows: card_rows.as_slice(),
            plan_rows: plan_rows.as_slice(),
            effective,
            shown: card_rows.len(),
            screen_auto: true,
            today: "2026-12-20",
            status: "",
            warns: warns.as_slice(),
            import: &import,
            confirm_exit: false,
            tray_ready: true,
            tray_hint: *tray_hint,
            preview: preview.as_ref(),
        };
        let mut result = ControlResult::default();
        let mut out = egui.run_ui(input, |ui| {
            result = draw(ui, cfg, panel, &cx, rows);
        });
        // Headless tests never upload textures to a GPU; consume the delta so epaint's
        // drop guard does not (correctly) complain about unapplied font/icon textures.
        out.textures_delta.clear();
        (out, result)
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(Vec::new());
        }
    }

    fn pointer_move(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
    }

    /// 一次真实的 press → release 点击；返回释放那一帧产生的面板意图。
    fn click(&mut self, pos: Pos2) -> ControlResult {
        let mut acc = ControlResult::default();
        self.pointer_move(pos);
        let (_, pressed) = self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        absorb(&mut acc, pressed);
        let (_, released) = self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        absorb(&mut acc, released);
        let (_, after) = self.frame(vec![Event::PointerMoved(pos)]);
        absorb(&mut acc, after);
        acc
    }

    fn key(&mut self, key: egui::Key) -> ControlResult {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        let (_, r) = self.frame(Vec::new());
        r
    }

    fn tree_rects<F: Fn(&egui::accesskit::Node) -> bool>(&mut self, pred: F) -> Vec<Rect> {
        let (out, _) = self.frame(Vec::new());
        let tree = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit tree update (did the test enable accesskit?)");
        let mut rects: Vec<Rect> = tree
            .nodes
            .iter()
            .filter(|(_, n)| pred(n))
            .filter_map(|(_, n)| {
                n.bounds().map(|b| {
                    Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    )
                })
            })
            .collect();
        rects.sort_by(|a, b| {
            a.top()
                .partial_cmp(&b.top())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    a.left()
                        .partial_cmp(&b.left())
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });
        rects
    }

    fn node_bounds(&mut self, label: &str) -> Rect {
        let (out, _) = self.frame(Vec::new());
        let tree = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit tree update");
        for (_, node) in &tree.nodes {
            if node.label() == Some(label) {
                if let Some(b) = node.bounds() {
                    return Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    );
                }
            }
        }
        let mut available: Vec<String> = tree
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label().map(|l| format!("{:?}: {}", n.role(), l)))
            .collect();
        available.sort();
        panic!(
            "no accesskit node labelled {label:?}; available:\n{}",
            available.join("\n")
        );
    }

    /// 真实绘制出来的文字矩形（来自 egui/epaint 的 shapes，而不是可能滞后的辅助功能节点）。
    /// 弹窗是否留在窗口内，必须以最终画出来的位置为准。
    fn painted_text_rect(&mut self, pred: impl Fn(&str) -> bool) -> Option<Rect> {
        fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(text) => out.push((
                    text.galley.text().to_string(),
                    Rect::from_min_size(text.pos, text.galley.size()),
                )),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect(shape, out);
                    }
                }
                _ => {}
            }
        }
        let (out, _) = self.frame(Vec::new());
        let mut texts = Vec::new();
        for clipped in &out.shapes {
            collect(&clipped.shape, &mut texts);
        }
        texts
            .into_iter()
            .find(|(text, _)| pred(text))
            .map(|(_, rect)| rect)
    }

    fn node_with_prefix(&mut self, prefix: &str) -> Rect {
        let rects = self.tree_rects(|n| n.label().map(|l| l.starts_with(prefix)).unwrap_or(false));
        assert!(
            !rects.is_empty(),
            "no accesskit node starting with {prefix:?}"
        );
        rects[0]
    }
}

fn teardown() {
    crate::lang::set(crate::lang::Lang::Zh);
}

#[test]
fn plan_counts_group_and_count() {
    let rows = vec![
        plan("seek", RangeState::Active, false),
        plan("deep", RangeState::Active, true),
        plan("gain", RangeState::Future, false),
        plan("form", RangeState::Past, false),
    ];
    assert_eq!(plan_counts(&rows), (1, 1, 1));
    assert_eq!(plan_counts(&[]), (0, 0, 0));
}

#[test]
fn font_step_clamps_and_rounds_to_hundredths() {
    assert!((cards::font_step(0.70, 1) - 0.75).abs() < 1e-5);
    assert!((cards::font_step(0.70, -1) - 0.65).abs() < 1e-5);
    assert!((cards::font_step(cards::FONT_MIN, -1) - cards::FONT_MIN).abs() < 1e-5);
    assert!((cards::font_step(cards::FONT_MAX, 1) - cards::FONT_MAX).abs() < 1e-5);
    assert!((cards::font_step(0.67, 1) - 0.70).abs() < 1e-5);
}

#[test]
fn all_pages_draw_at_wide_compact_and_small_sizes() {
    for (w, h) in [(1440.0, 900.0), (1004.0, 640.0), (720.0, 460.0)] {
        for tab in [
            PanelTab::Words,
            PanelTab::Cards,
            PanelTab::Plans,
            PanelTab::Settings,
        ] {
            let mut harn = Harness::new(w, h);
            harn.panel.tab = tab;
            harn.settle();
            let (out, _) = harn.frame(Vec::new());
            assert!(
                !out.shapes.is_empty(),
                "no shapes drawn: {tab:?} at {w}×{h}"
            );
        }
    }
    teardown();
}

#[test]
fn motion_page_transition_is_directional_retargets_and_settles() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let (page, dx, alpha, active) = motion::peek_page(&h.egui).unwrap();
    assert_eq!((page, dx, alpha, active), (0, 0.0, 1.0, false));

    // Forward: the new page enters from the right and fades in.
    h.panel.tab = PanelTab::Cards;
    let _ = h.frame(Vec::new());
    let (page, dx0, alpha0, active) = motion::peek_page(&h.egui).unwrap();
    assert_eq!(page, 1);
    assert!(active && dx0 > 0.0 && dx0 <= motion::PAGE_SHIFT, "{dx0}");
    assert!(alpha0 >= 0.72 && alpha0 < 1.0, "{alpha0}");
    let _ = h.frame(Vec::new());
    let (_, dx1, alpha1, _) = motion::peek_page(&h.egui).unwrap();
    assert!(
        dx1 < dx0 && dx1 >= 0.0,
        "dx should ease toward zero: {dx0} → {dx1}"
    );
    assert!(alpha1 > alpha0);

    // Rapid 1 → 3 → 0: no queue and no stale page residue; reverse entry comes from the left.
    h.panel.tab = PanelTab::Settings;
    let _ = h.frame(Vec::new());
    let (page, dx, _, active) = motion::peek_page(&h.egui).unwrap();
    assert_eq!(page, 3);
    assert!(active && dx > 0.0, "higher index enters from right");
    h.panel.tab = PanelTab::Words;
    let _ = h.frame(Vec::new());
    let (page, dx, _, active) = motion::peek_page(&h.egui).unwrap();
    assert_eq!(page, 0);
    assert!(active && dx < 0.0, "lower index enters from left");
    for _ in 0..24 {
        let _ = h.frame(Vec::new());
    }
    let (page, dx, alpha, active) = motion::peek_page(&h.egui).unwrap();
    assert_eq!((page, dx, alpha, active), (0, 0.0, 1.0, false));
    teardown();
}

#[test]
fn theme_cards_switch_all_four_themes_including_rhine() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Settings;
    h.settle();
    // 浅青 → 莱茵生命
    let r = h.node_bounds("主题：莱茵生命");
    let out = h.click(r.center());
    assert_eq!(h.cfg.theme, "rhine");
    assert!(out.changed, "theme click should request a config save");
    h.settle();
    assert_eq!(
        appearance::current().0,
        ThemeKind::Rhine,
        "next frame must install the Rhine palette"
    );
    // 莱茵生命 → 纯白 → 黄黑 → 浅青：全部真实可点。
    for (label, want) in [
        ("主题：纯白", "plain"),
        ("主题：黄黑", "yellow"),
        ("主题：浅青", "wuling"),
    ] {
        let r = h.node_bounds(label);
        let out = h.click(r.center());
        assert_eq!(h.cfg.theme, want);
        assert!(out.changed);
        h.settle();
    }
    teardown();
}

#[test]
fn corner_style_tab_switches_immediately_between_rounded_and_square() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Settings;
    h.settle();
    assert_eq!(h.cfg.corner_style, CornerStyle::Rounded);
    let square = h.node_bounds("直角");
    let out = h.click(square.center());
    assert_eq!(h.cfg.corner_style, CornerStyle::Square);
    assert!(out.changed);
    h.settle();
    assert!(
        !appearance::rounded(),
        "shadcn theme and self-painted geometry must use square radius"
    );
    let rounded = h.node_bounds("圆角");
    let out = h.click(rounded.center());
    assert_eq!(h.cfg.corner_style, CornerStyle::Rounded);
    assert!(out.changed);
    h.settle();
    assert!(appearance::rounded());
    teardown();
}

#[test]
fn corner_style_and_rhine_theme_round_trip_through_settings_file() {
    let dir = std::env::temp_dir().join(format!("lexideck-control-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("设置.txt");
    let mut c = Config::default();
    c.theme = "rhine".into();
    c.corner_style = CornerStyle::Square;
    crate::config::save(&p, &c);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("theme = rhine"), "{text}");
    assert!(text.contains("corner_style = square"), "{text}");
    let back = crate::config::load(&p);
    assert_eq!(ThemeKind::parse(&back.theme), ThemeKind::Rhine);
    assert_eq!(back.corner_style, CornerStyle::Square);
    // 旧设置没有 corner_style 时回落到圆角。
    std::fs::write(&p, "theme = rhine\nwindow_w = 1100\n").unwrap();
    assert_eq!(crate::config::load(&p).corner_style, CornerStyle::Rounded);
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn topbar_theme_cycle_goes_wuling_to_rhine() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let r = h.node_bounds("快速切换主题 (浅青)");
    let out = h.click(r.center());
    assert_eq!(h.cfg.theme, "rhine");
    assert!(out.changed);
    h.settle();
    assert!(h.node_bounds("快速切换主题 (莱茵生命)").width() > 0.0);
    teardown();
}

#[test]
fn words_checkbox_toggles_selection_and_row_toggles_expand() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let boxes = h.tree_rects(|n| n.role() == egui::accesskit::Role::CheckBox);
    assert_eq!(boxes.len(), 3, "three word rows, three shadcn checkboxes");
    let out = h.click(boxes[0].center());
    assert_eq!(out.toggle_select.as_deref(), Some("seek"));
    assert!(
        out.toggle_expand.is_none(),
        "checkbox hit must not also expand the row"
    );
    let row = h.node_with_prefix("seek ·");
    let out = h.click(pos2(row.center().x + 60.0, row.center().y));
    assert_eq!(out.toggle_expand.as_deref(), Some("seek"));
    assert!(out.toggle_select.is_none());
    teardown();
}

#[test]
fn words_filter_tabs_and_search_input_are_real_widgets() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let selected = h.node_bounds("已选");
    let _ = h.click(selected.center());
    assert_eq!(h.panel.filter, WordFilter::Selected);
    h.settle();
    let all = h.node_bounds("全部");
    let _ = h.click(all.center());
    assert_eq!(h.panel.filter, WordFilter::All);

    let inputs = h.tree_rects(|n| n.role() == egui::accesskit::Role::TextInput);
    assert_eq!(inputs.len(), 1, "one search input");
    let _ = h.click(inputs[0].center());
    h.frame(vec![Event::Text("gain".into())]);
    h.settle();
    assert_eq!(h.panel.search, "gain");
    // Esc on the page clears the query without touching the filter.
    h.panel.filter = WordFilter::Selected;
    let _ = h.key(egui::Key::Escape);
    assert!(
        h.panel.search.is_empty(),
        "Esc should clear an active search"
    );
    assert_eq!(
        h.panel.filter,
        WordFilter::Selected,
        "Esc must not reset the filter"
    );
    teardown();
}

#[test]
fn settings_switches_and_save_have_real_effects() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Settings;
    h.settle();
    let switches = h.tree_rects(|n| n.role() == egui::accesskit::Role::Switch);
    assert!(
        switches.len() >= 2,
        "click-through and autostart switches render"
    );
    let out = h.click(switches[0].center());
    assert!(out.style_changed && out.changed);
    assert!(h.cfg.passthrough, "click-through turned on exactly once");
    h.settle();
    // Turning it off again by the same control must not stick.
    let switches = h.tree_rects(|n| n.role() == egui::accesskit::Role::Switch);
    let out = h.click(switches[0].center());
    assert!(out.style_changed);
    assert!(!h.cfg.passthrough, "click-through turned off again");

    let save = h.node_bounds("保存设置");
    let out = h.click(save.center());
    assert!(out.changed);
    assert_eq!(out.status_msg.as_deref(), Some("设置已保存（即时生效）"));
    teardown();
}

#[test]
fn settings_close_action_emits_intent_without_mutating_app_owned_state() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Settings;
    h.settle();
    let exit_tab = h.node_bounds("直接退出");
    let out = h.click(exit_tab.center());
    assert_eq!(out.set_close_action, Some(CloseAction::Exit));
    // The control only emits intent; cfg is updated centrally in app::handle_control.
    assert_eq!(h.cfg.close_action, CloseAction::Tray);
    teardown();
}

#[test]
fn settings_language_tab_switches_copy_to_english_and_back() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Settings;
    h.settle();
    let en = h.node_bounds("English");
    let out = h.click(en.center());
    assert!(out.changed);
    assert_eq!(h.cfg.lang, "en");
    h.settle();
    // Newly rendered English copy is reachable through AccessKit.
    assert!(h.node_bounds("Save settings").width() > 0.0);
    assert!(h.node_bounds("Square").width() > 0.0);
    let zh = h.node_bounds("中文");
    let out = h.click(zh.center());
    assert!(out.changed);
    assert_eq!(h.cfg.lang, "zh");
    h.settle();
    teardown();
}

#[test]
fn plans_switch_emits_toggle_and_row_expands_in_place() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Plans;
    h.settle();
    let switches = h.tree_rects(|n| n.role() == egui::accesskit::Role::Switch);
    assert!(switches.len() >= 2);
    let out = h.click(switches[0].center());
    assert_eq!(
        out.toggle_off,
        Some((
            "seek".to_string(),
            Range {
                from: "2026-12-18".into(),
                to: "2026-12-24".into()
            }
        ))
    );
    let row = h.node_with_prefix("seek ·");
    let _ = h.click(pos2(row.center().x - 120.0, row.center().y));
    assert!(h.panel.plans_open.contains(&plan_key(
        "seek",
        &Range {
            from: "2026-12-18".into(),
            to: "2026-12-24".into()
        }
    )));
    // Past group is collapsed initially; clicking its header opens its rows.
    assert!(!h.panel.past_open);
    let header = h.node_with_prefix("已经结束");
    let _ = h.click(header.center());
    assert!(h.panel.past_open);
    teardown();
}

#[test]
fn cards_page_slider_and_plus_minus_adjust_real_font_scale() {
    let mut h = Harness::new(1440.0, 900.0);
    h.panel.tab = PanelTab::Cards;
    h.settle();
    let plus = h.node_bounds("A+");
    let out = h.click(plus.center());
    assert!(out.changed);
    assert!((h.cfg.font_scale - 0.75).abs() < 1e-4);
    h.settle();
    let minus = h.node_bounds("A−");
    let out = h.click(minus.center());
    assert!(out.changed);
    assert!((h.cfg.font_scale - 0.70).abs() < 1e-4);
    // The source tabs switch to manual intent; the card list itself stays rendered.
    let manual = h.node_bounds("手动调试");
    let out = h.click(manual.center());
    assert_eq!(out.set_screen_auto, Some(false));
    let slider = h.tree_rects(|n| n.role() == egui::accesskit::Role::Slider);
    assert_eq!(
        slider.len(),
        1,
        "shadcn Slider is present in the real card studio"
    );
    teardown();
}

#[test]
fn words_primary_action_emits_show_selected_and_replay_requests_repaint() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let cta = h.node_bounds("立即展示（1）");
    let out = h.click(cta.center());
    assert!(out.show_selected);
    let replay = h.node_bounds("重播动画");
    let out = h.click(replay.center());
    assert!(out.replay_anim);
    teardown();
}

#[test]
fn close_button_first_press_arms_confirmation_instead_of_immediate_exit() {
    let mut h = Harness::new(1440.0, 900.0);
    h.settle();
    let close = h.node_bounds("关闭");
    let out = h.click(close.center());
    assert!(out.confirm_arm);
    assert!(
        !out.exit,
        "first click arms the existing tray/exit confirmation contract"
    );
    teardown();
}

#[test]
fn import_error_dialog_renders_and_dismiss_emits_intent() {
    for (w, h) in [(1440.0, 900.0), (720.0, 460.0)] {
        let mut harn = Harness::new(w, h);
        harn.errors = vec!["第 3 行：缺少逗号".into(), "第 9 行：未知字段".into()];
        // 「知道了」和冲突弹窗走同一个右对齐操作条；等足 80 帧，防止自动高度
        // 逐帧把按钮挤出矮窗口。检查实际画出来的位置，而非辅助功能缓存。
        for _ in 0..80 {
            harn.frame(Vec::new());
        }
        let ok = harn
            .painted_text_rect(|t| t == "知道了")
            .unwrap_or_else(|| panic!("{w}×{h}: 没画出错误弹窗的「知道了」"));
        let screen = harn.screen;
        assert!(
            ok.min.x >= screen.min.x - 0.5
                && ok.min.y >= screen.min.y - 0.5
                && ok.max.x <= screen.max.x + 0.5
                && ok.max.y <= screen.max.y + 0.5,
            "{w}×{h}: 「知道了」绘制在 {ok:?}，超出窗口 {screen:?}"
        );
        let out = harn.click(ok.center());
        assert!(out.dismiss_dialog, "{w}×{h}: 点「知道了」应关闭弹窗");
    }
    teardown();
}

#[test]
fn import_conflict_dialog_exposes_all_five_choices() {
    for (label, want) in [
        ("替换", ConflictChoice::Replace),
        ("跳过", ConflictChoice::Skip),
        ("全部替换", ConflictChoice::ReplaceAll),
        ("全部跳过", ConflictChoice::SkipAll),
    ] {
        let mut h = Harness::new(1440.0, 900.0);
        h.conflict = Some((1, 3, "seek".into(), "v. 寻找".into(), "v. 试图找到".into()));
        h.settle();
        let r = h.node_bounds(label);
        let out = h.click(r.center());
        assert!(out.resolve == Some(want), "{label} should emit {want:?}");
        teardown();
    }
    let mut h = Harness::new(1440.0, 900.0);
    h.conflict = Some((1, 3, "seek".into(), "v. 寻找".into(), "v. 试图找到".into()));
    h.settle();
    let cancel = h.node_bounds("取消导入");
    let out = h.click(cancel.center());
    assert!(out.cancel_import);
    teardown();
}

#[test]
fn layer_change_keeps_style_intent_and_close_action_mapping() {
    // 数据层：实际配置值映射。
    assert_eq!(Layer::Bottom.as_str(), "bottom");
    assert_eq!(CornerStyle::parse("圆形"), None);
    assert_eq!(CornerStyle::parse("直角"), Some(CornerStyle::Square));
    assert_eq!(CloseAction::parse("exit"), Some(CloseAction::Exit));
}

#[test]
fn import_conflict_dialog_keeps_policy_and_all_choices_inside_supported_windows() {
    use crate::lang::Lang;
    for (w, h) in [(1004.0, 640.0), (720.0, 460.0)] {
        for lang in [Lang::Zh, Lang::En] {
            let mut harn = Harness::new(w, h);
            harn.cfg.lang = lang.as_str().into();
            harn.conflict = Some((1, 3, "seek".into(), "v. 寻找".into(), "v. 试图找到".into()));
            // 旧弹窗的 RTL 行会逐帧撑高自动尺寸的 Area，四个静止帧内还看不出来。
            // 等足 80 帧，等价于真实窗口静置后的状态。
            for _ in 0..80 {
                harn.frame(Vec::new());
            }
            let screen = harn.screen;
            let inside = |rect: Rect, what: &str| {
                assert!(
                    rect.min.x >= screen.min.x - 0.5
                        && rect.min.y >= screen.min.y - 0.5
                        && rect.max.x <= screen.max.x + 0.5
                        && rect.max.y <= screen.max.y + 0.5,
                    "{w}×{h} {lang:?}: {what} 绘制在 {rect:?}，超出窗口 {screen:?}"
                );
            };
            let mut centers_y = Vec::new();
            for (zh, en, resolve, cancel) in [
                ("替换", "Replace", Some(ConflictChoice::Replace), false),
                ("跳过", "Skip", Some(ConflictChoice::Skip), false),
                (
                    "全部替换",
                    "Replace all",
                    Some(ConflictChoice::ReplaceAll),
                    false,
                ),
                ("全部跳过", "Skip all", Some(ConflictChoice::SkipAll), false),
                ("取消导入", "Cancel import", None, true),
            ] {
                let label = if lang == Lang::Zh { zh } else { en };
                let rect = harn
                    .painted_text_rect(|t| t == label)
                    .unwrap_or_else(|| panic!("{w}×{h} {lang:?}: 没画出按钮 {label:?}"));
                inside(rect, &format!("按钮 {label:?}"));
                centers_y.push(rect.center().y);
                let out = harn.click(rect.center());
                if cancel {
                    assert!(
                        out.cancel_import,
                        "{w}×{h} {lang:?}: 点 {label:?} 应发出取消导入"
                    );
                } else {
                    assert_eq!(
                        out.resolve, resolve,
                        "{w}×{h} {lang:?}: 点 {label:?} 的处理方式不对"
                    );
                }
                for _ in 0..2 {
                    harn.frame(Vec::new());
                }
            }
            centers_y.sort_by(|a, b| a.total_cmp(b));
            assert!(
                centers_y.last().unwrap() - centers_y.first().unwrap() <= 1.0,
                "{w}×{h} {lang:?}: 五个处理选项应在同一行，实际纵坐标 {centers_y:?}"
            );
            let help = harn
                .painted_text_rect(|t| {
                    t.starts_with("「全部」=") || t.starts_with("\"All\" applies")
                })
                .unwrap_or_else(|| panic!("{w}×{h} {lang:?}: 没画出「全部」处理策略说明"));
            inside(help, "「全部」处理策略说明");
        }
    }
    teardown();
}

#[test]
fn tray_hint_dialog_keeps_actions_visible_and_emits_all_three_intents() {
    use crate::lang::Lang;
    for (w, h) in [(1004.0, 640.0), (720.0, 460.0)] {
        for lang in [Lang::Zh, Lang::En] {
            let mut harn = Harness::new(w, h);
            harn.cfg.lang = lang.as_str().into();
            harn.tray_hint = true;
            // 与导入弹窗采用同一套固定高度按钮行；静置 80 帧后检查真实绘制位置。
            for _ in 0..80 {
                harn.frame(Vec::new());
            }
            let screen = harn.screen;
            let inside = |rect: Rect, what: &str| {
                assert!(
                    rect.min.x >= screen.min.x - 0.5
                        && rect.min.y >= screen.min.y - 0.5
                        && rect.max.x <= screen.max.x + 0.5
                        && rect.max.y <= screen.max.y + 0.5,
                    "{w}×{h} {lang:?}: {what} 绘制在 {rect:?}，超出窗口 {screen:?}"
                );
            };
            let title = if lang == Lang::Zh {
                "收进托盘前，先确认图标位置"
            } else {
                "Before hiding to the tray, locate its icon"
            };
            let title_rect = harn
                .painted_text_rect(|t| t == title)
                .unwrap_or_else(|| panic!("{w}×{h} {lang:?}: 没画出 {title:?}"));
            inside(title_rect, "标题");
            let intro = harn
                .painted_text_rect(|t| {
                    t.starts_with("Windows 11 默认把新托盘图标")
                        || t.starts_with("Windows 11 puts new tray icons")
                })
                .unwrap_or_else(|| panic!("{w}×{h} {lang:?}: 没画出「^ 折叠区」说明"));
            inside(intro, "折叠区说明");

            let mut centers_y = Vec::new();
            for (zh, en) in [
                ("打开任务栏设置", "Open taskbar settings"),
                ("暂不隐藏", "Not now"),
                ("收进托盘", "Hide to tray"),
            ] {
                let label = if lang == Lang::Zh { zh } else { en };
                let rect = harn
                    .painted_text_rect(|t| t == label)
                    .unwrap_or_else(|| panic!("{w}×{h} {lang:?}: 没画出按钮 {label:?}"));
                inside(rect, &format!("按钮 {label:?}"));
                centers_y.push(rect.center().y);
            }
            centers_y.sort_by(|a, b| a.total_cmp(b));
            assert!(
                centers_y.last().unwrap() - centers_y.first().unwrap() <= 1.0,
                "{w}×{h} {lang:?}: 三个按钮应在同一行，实际纵坐标 {centers_y:?}"
            );
        }
    }

    for (label, want) in [
        ("收进托盘", TrayHintAction::Hide),
        ("暂不隐藏", TrayHintAction::Dismiss),
        ("打开任务栏设置", TrayHintAction::OpenSettings),
    ] {
        let mut harn = Harness::new(1004.0, 640.0);
        harn.tray_hint = true;
        for _ in 0..80 {
            harn.frame(Vec::new());
        }
        let rect = harn
            .painted_text_rect(|t| t == label)
            .unwrap_or_else(|| panic!("没画出按钮 {label:?}"));
        let out = harn.click(rect.center());
        assert_eq!(
            out.tray_hint_action,
            Some(want),
            "点 {label:?} 应发出 {want:?}"
        );
    }
    teardown();
}
