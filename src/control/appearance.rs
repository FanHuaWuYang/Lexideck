//! 真实控制面板的视觉基础：四套语义色板、shadcn-egui 主题、系统字体、圆角/直角轮廓。
//!
//! 这套实现从 LATTICE 概念验证里提炼而来，但只服务于真实 Lexideck：
//!   1. 颜色只从 `DeckPalette` 取；自定义绘制的轨道、标题、卡片和 shadcn 控件共享同一组语义色。
//!   2. 圆角/直角由 `CornerStyle` 统一控制：自绘几何用 `r()` / `pill()`，shadcn 控件用主题 radius。
//!   3. 字体只读取 Windows 系统字体，不复制、不打包任何字体文件。

use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, epaint::text::VariationCoords, Color32, Context, CornerRadius, FontData, FontDefinitions,
    FontFamily, FontId,
};
use shadcn_egui::components::badge::{BadgeRecipes, BadgeVariant};
use shadcn_egui::components::button::{ButtonRecipes, ButtonSize, ButtonVariant};
use shadcn_egui::components::checkbox::{CheckboxRecipes, CheckboxVariant};
use shadcn_egui::components::input::{InputRecipes, InputVariant};
use shadcn_egui::components::slider::{SliderRecipes, SliderVariant};
use shadcn_egui::components::tabs::{TabsRecipes, TabsVariant};
use shadcn_egui::style::{AppVariant, State, TextSize, Weight};
use shadcn_egui::{Metrics, Palette as ShPalette, Style, Theme};

use crate::config::CornerStyle;
use crate::theme::ThemeKind;

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const fn rgba(hex: u32, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((hex >> 16) as u8 as u16 * a as u16 / 255) as u8,
        ((hex >> 8) as u8 as u16 * a as u16 / 255) as u8,
        (hex as u8 as u16 * a as u16 / 255) as u8,
        a,
    )
}

/// 触控友好的 44px 按钮；比 shadcn 默认尺寸大，适合讲台触摸一体机。
pub const BTN_TOUCH: AppVariant<ButtonSize> = ButtonSize::app("deck-touch");
pub const BTN_HERO: AppVariant<ButtonSize> = ButtonSize::app("deck-hero");
pub const BTN_ICON: AppVariant<ButtonSize> = ButtonSize::app("deck-icon");
pub const TABS_DECK: AppVariant<TabsVariant> = TabsVariant::app("deck");
pub const INPUT_DECK: AppVariant<InputVariant> = InputVariant::app("deck-field");
pub const SLIDER_DECK: AppVariant<SliderVariant> = SliderVariant::app("deck-touch");
pub const CHECK_DECK: AppVariant<CheckboxVariant> = CheckboxVariant::app("deck-check");
pub const BADGE_DECK: AppVariant<BadgeVariant> = BadgeVariant::app("deck-badge");

/// 语义色板。自定义绘制只读这里；shadcn 控件从同源的 `ShPalette` 取色。
#[derive(Clone, Copy, Debug)]
pub struct DeckPalette {
    pub kind: ThemeKind,
    pub is_dark: bool,
    // Shell
    pub bg: Color32,
    pub topbar: Color32,
    pub rail: Color32,
    pub rail_line: Color32,
    pub rail_fg: Color32,
    pub rail_fg_strong: Color32,
    pub rail_hover: Color32,
    pub rail_active_bg: Color32,
    pub rail_active_fg: Color32,
    pub rail_mark_bg: Color32,
    pub rail_mark_fg: Color32,
    pub status_bg: Color32,
    // Surfaces
    pub card: Color32,
    pub card_alt: Color32,
    pub card_hover: Color32,
    pub card_line: Color32,
    pub line: Color32,
    pub line_soft: Color32,
    // Ink
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    // Accent
    pub accent: Color32,
    pub accent_hi: Color32,
    pub on_accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub accent_soft2: Color32,
    pub accent_line: Color32,
    pub accent_glow: Color32,
    // Semantic
    pub success: Color32,
    pub success_bg: Color32,
    pub warn: Color32,
    pub warn_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub info: Color32,
    pub teal: Color32,
    // Word-card stage preview
    pub stage: Color32,
    pub stage_grid: Color32,
    pub stage_line: Color32,
    pub preview_card: Color32,
    pub preview_fg: Color32,
    pub preview_muted: Color32,
    pub preview_line: Color32,
    pub preview_accent: Color32,
    pub preview_accent_fg: Color32,
    pub preview_soft: Color32,
    // Decorative drafting grid on the page canvas
    pub canvas_grid: Color32,
}

pub fn palette(kind: ThemeKind) -> DeckPalette {
    match kind {
        ThemeKind::Yellow => DeckPalette {
            kind,
            is_dark: true,
            bg: rgb(0x0B0B0D),
            topbar: rgb(0x0B0B0D),
            rail: rgb(0x111215),
            rail_line: rgb(0x23252B),
            rail_fg: rgb(0x9AA0AA),
            rail_fg_strong: rgb(0xF4F4F5),
            rail_hover: rgb(0x1B1D22),
            rail_active_bg: rgb(0xF5D01A),
            rail_active_fg: rgb(0x141416),
            rail_mark_bg: rgb(0xF5D01A),
            rail_mark_fg: rgb(0x141416),
            status_bg: rgb(0x0F1013),
            card: rgb(0x1B1C1F),
            card_alt: rgb(0x202226),
            card_hover: rgb(0x23252B),
            card_line: rgb(0x30333A),
            line: rgb(0x2B2E34),
            line_soft: rgb(0x23252B),
            text: rgb(0xEDEEF0),
            text_secondary: rgb(0xB3B8C0),
            text_muted: rgb(0x9B9FA8),
            text_faint: rgb(0x7A818B),
            accent: rgb(0xF5D01A),
            accent_hi: rgb(0xFFE55A),
            on_accent: rgb(0x141416),
            accent_text: rgb(0xF5D01A),
            accent_soft: rgba(0xF5D01A, 0x20),
            accent_soft2: rgba(0xF5D01A, 0x3A),
            accent_line: rgba(0xF5D01A, 0x5C),
            accent_glow: rgba(0xF5D01A, 26),
            success: rgb(0x5FE3A1),
            success_bg: rgba(0x5FE3A1, 0x1F),
            warn: rgb(0xFFC857),
            warn_bg: rgba(0xFFC857, 0x1F),
            danger: rgb(0xFF7A7A),
            danger_bg: rgba(0xFF7A7A, 0x1F),
            info: rgb(0x8AB4F8),
            teal: rgb(0x6FD3B8),
            stage: rgb(0x0D0E11),
            stage_grid: rgb(0x1B1D22),
            stage_line: rgb(0x292C33),
            preview_card: rgb(0x202226),
            preview_fg: rgb(0xF4F4F2),
            preview_muted: rgb(0xA6ADB6),
            preview_line: rgb(0x393D46),
            preview_accent: rgb(0xF5D01A),
            preview_accent_fg: rgb(0x131416),
            preview_soft: rgb(0x2A2D33),
            canvas_grid: rgb(0x15161A),
        },
        ThemeKind::Plain => DeckPalette {
            kind,
            is_dark: false,
            bg: rgb(0xF4F5F6),
            topbar: rgb(0xF4F5F6),
            rail: rgb(0x1F2328),
            rail_line: rgb(0x2B3037),
            rail_fg: rgb(0xA5B0BA),
            rail_fg_strong: rgb(0xF4F6F8),
            rail_hover: rgb(0x2A3037),
            rail_active_bg: rgb(0x3F6B60),
            rail_active_fg: rgb(0xFFFFFF),
            rail_mark_bg: rgb(0x668D82),
            rail_mark_fg: rgb(0xFFFFFF),
            status_bg: rgb(0xFFFFFF),
            card: rgb(0xFFFFFF),
            card_alt: rgb(0xF7F8F9),
            card_hover: rgb(0xF1F4F4),
            card_line: rgb(0xE1E5E8),
            line: rgb(0xE6E8EB),
            line_soft: rgb(0xEEF0F2),
            text: rgb(0x202428),
            text_secondary: rgb(0x46505A),
            text_muted: rgb(0x5C646D),
            text_faint: rgb(0x7D8790),
            accent: rgb(0x3F6B60),
            accent_hi: rgb(0x668D82),
            on_accent: rgb(0xFFFFFF),
            accent_text: rgb(0x2E6156),
            accent_soft: rgba(0x668D82, 0x1F),
            accent_soft2: rgba(0x668D82, 0x38),
            accent_line: rgba(0x668D82, 0x80),
            accent_glow: rgba(0x668D82, 22),
            success: rgb(0x1F8A62),
            success_bg: rgba(0x1F8A62, 0x18),
            warn: rgb(0xA56A12),
            warn_bg: rgba(0xD58B18, 0x1F),
            danger: rgb(0xC4524E),
            danger_bg: rgba(0xC4524E, 0x16),
            info: rgb(0x2F6FA3),
            teal: rgb(0x668D82),
            stage: rgb(0xECEFF1),
            stage_grid: rgb(0xE1E6E9),
            stage_line: rgb(0xDFE4E7),
            preview_card: rgb(0xFFFFFF),
            preview_fg: rgb(0x1E2327),
            preview_muted: rgb(0x5C646D),
            preview_line: rgb(0xDEE3E6),
            preview_accent: rgb(0x2E6156),
            preview_accent_fg: rgb(0xFFFFFF),
            preview_soft: rgb(0xF1F5F4),
            canvas_grid: rgb(0xECEEF0),
        },
        ThemeKind::Wuling => DeckPalette {
            kind,
            is_dark: false,
            bg: rgb(0xE9F2F0),
            topbar: rgb(0xE9F2F0),
            rail: rgb(0x1B3A34),
            rail_line: rgb(0x2C5149),
            rail_fg: rgb(0xA8CBC3),
            rail_fg_strong: rgb(0xF2F9F6),
            rail_hover: rgb(0x254840),
            rail_active_bg: rgb(0xE3F3EE),
            rail_active_fg: rgb(0x173A33),
            rail_mark_bg: rgb(0xE3F3EE),
            rail_mark_fg: rgb(0x173A33),
            status_bg: rgb(0xF5FAF8),
            card: rgb(0xF8FCFB),
            card_alt: rgb(0xF1F8F6),
            card_hover: rgb(0xE8F4F0),
            card_line: rgb(0xC8DFDA),
            line: rgb(0xD3E5E0),
            line_soft: rgb(0xDFEEE9),
            text: rgb(0x1E3B36),
            text_secondary: rgb(0x35564F),
            text_muted: rgb(0x4E6D67),
            text_faint: rgb(0x6F8A84),
            accent: rgb(0x346C5F),
            accent_hi: rgb(0x668D82),
            on_accent: rgb(0xF8FCFB),
            accent_text: rgb(0x2A6154),
            accent_soft: rgba(0x668D82, 0x22),
            accent_soft2: rgba(0x668D82, 0x3D),
            accent_line: rgba(0x668D82, 0x8C),
            accent_glow: rgba(0x668D82, 24),
            success: rgb(0x1E8060),
            success_bg: rgba(0x1E8060, 0x1A),
            warn: rgb(0x956612),
            warn_bg: rgba(0xC88C24, 0x20),
            danger: rgb(0xB74C47),
            danger_bg: rgba(0xB74C47, 0x16),
            info: rgb(0x2C6C7E),
            teal: rgb(0x668D82),
            stage: rgb(0xDCEBE7),
            stage_grid: rgb(0xCFE3DE),
            stage_line: rgb(0xBED9D3),
            preview_card: rgb(0xF8FCFB),
            preview_fg: rgb(0x183731),
            preview_muted: rgb(0x4E6D67),
            preview_line: rgb(0xC8DFDA),
            preview_accent: rgb(0x2F6B5E),
            preview_accent_fg: rgb(0xF8FCFB),
            preview_soft: rgb(0xE7F2EE),
            canvas_grid: rgb(0xDDECE8),
        },
        // 莱茵生命：取自用户参考截图（2026-11-07 215451）的浅米纸底 #ECE8E4、
        // 暖灰叠层和墨黑文字；青柠 #A6DB24 取自 RHINE OS 浅色主题的 lime 令牌。
        // 青柠只落在检查/开关/主操作和很小的状态标记上；轨道改成纸色，选中项用墨底青柠字，
        // 选中行与提示词用暖米灰而不是青柠大面积铺底，保持「纸多、绿少」的点睛关系。
        ThemeKind::Rhine => DeckPalette {
            kind,
            is_dark: false,
            bg: rgb(0xECE8E4),
            topbar: rgb(0xECE8E4),
            rail: rgb(0xE4E0DC),
            rail_line: rgb(0xCEC8BF),
            rail_fg: rgb(0x625C51),
            rail_fg_strong: rgb(0x1D1A15),
            rail_hover: rgb(0xDAD5CD),
            rail_active_bg: rgb(0x1A1814),
            rail_active_fg: rgb(0xA6DB24),
            rail_mark_bg: rgb(0xA6DB24),
            rail_mark_fg: rgb(0x1A1814),
            status_bg: rgb(0xF1EEE9),
            card: rgb(0xF8F5F0),
            card_alt: rgb(0xF0ECE6),
            card_hover: rgb(0xE6E1D9),
            card_line: rgb(0xD7D1C7),
            line: rgb(0xDCD6CD),
            line_soft: rgb(0xE6E1D9),
            text: rgb(0x1D1A15),
            text_secondary: rgb(0x4D473D),
            text_muted: rgb(0x696154),
            text_faint: rgb(0x847B6D),
            accent: rgb(0xA6DB24),
            accent_hi: rgb(0xA6DB24),
            on_accent: rgb(0x1A1814),
            accent_text: rgb(0x4E6A06),
            accent_soft: rgb(0xE3DED5),
            accent_soft2: rgba(0xA6DB24, 0x3A),
            accent_line: rgba(0x4E6A06, 0x66),
            accent_glow: rgba(0xA6DB24, 26),
            success: rgb(0x1D7A55),
            success_bg: rgba(0x1D7A55, 0x1A),
            warn: rgb(0x8F5B06),
            warn_bg: rgba(0xD98714, 0x22),
            danger: rgb(0xB4362E),
            danger_bg: rgba(0xB4362E, 0x16),
            info: rgb(0x2B6684),
            teal: rgb(0x2D7664),
            stage: rgb(0xE2DED6),
            stage_grid: rgb(0xD7D2C9),
            stage_line: rgb(0xCEC7BC),
            preview_card: rgb(0xECE8E4),
            preview_fg: rgb(0x1B1813),
            preview_muted: rgb(0x696154),
            preview_line: rgb(0xD7D1C7),
            preview_accent: rgb(0x4E6A06),
            preview_accent_fg: rgb(0x1A1814),
            preview_soft: rgb(0xEDE9E2),
            canvas_grid: rgb(0xE4DFD8),
        },
    }
}

fn shadcn_palette(p: &DeckPalette) -> ShPalette {
    let mut c = ShPalette::dark();
    let k = p.kind;
    c.background = p.bg;
    c.foreground = p.text;
    c.card = p.card;
    c.card_foreground = p.text;
    c.popover = p.card_alt;
    c.popover_foreground = p.text;
    c.primary = p.accent;
    c.primary_foreground = p.on_accent;
    c.secondary = match k {
        ThemeKind::Yellow => rgb(0x26282D),
        ThemeKind::Plain => rgb(0xECEFF0),
        ThemeKind::Wuling => rgb(0xD9E9E4),
        ThemeKind::Rhine => rgb(0xE3DED6),
    };
    c.secondary_foreground = p.text;
    c.muted = match k {
        ThemeKind::Yellow => rgb(0x222429),
        ThemeKind::Plain => rgb(0xECEFF1),
        ThemeKind::Wuling => rgb(0xDDEBE7),
        ThemeKind::Rhine => rgb(0xF0ECE6),
    };
    c.muted_foreground = p.text_muted;
    c.accent = p.card_hover;
    c.accent_foreground = p.text;
    c.destructive = p.danger;
    c.destructive_foreground = match k {
        ThemeKind::Yellow => rgb(0x1A0D0D),
        _ => rgb(0xFFFFFF),
    };
    c.border = p.card_line;
    c.input = p.card_line;
    c.ring = match k {
        ThemeKind::Yellow => p.accent,
        ThemeKind::Plain => rgb(0x4F8175),
        ThemeKind::Wuling => rgb(0x4F8175),
        ThemeKind::Rhine => rgb(0x4E6A06),
    };
    c.chart = [p.accent, p.accent_hi, p.teal, p.info, p.danger];
    c
}

pub fn tokens_for(kind: ThemeKind) -> ShPalette {
    shadcn_palette(&palette(kind))
}

fn base_theme(sh: ShPalette, radius: f32) -> Theme {
    let mut theme = Theme::new(Style::nova(), sh.clone(), sh, radius)
        .size(
            BTN_TOUCH,
            ButtonSize::Default,
            |r: &mut ButtonRecipes, _| {
                r.button.height.set(44.0);
                r.button.pad_left.set(16.0);
                r.button.pad_right.set(16.0);
                r.button.pad_left.on(State::ICON_START, 13.0);
                r.button.pad_right.on(State::ICON_END, 14.0);
                r.button.gap.set(8.0);
                r.button.icon_size.set(17.0);
            },
        )
        .size(BTN_HERO, ButtonSize::Lg, |r: &mut ButtonRecipes, _| {
            r.button.height.set(46.0);
            r.button.pad_left.set(20.0);
            r.button.pad_right.set(20.0);
            r.button.pad_left.on(State::ICON_START, 17.0);
            r.button.pad_right.on(State::ICON_END, 18.0);
            r.button.gap.set(9.0);
            r.button.icon_size.set(18.0);
            r.button.weight.set(Weight::Semibold);
        })
        .size(BTN_ICON, ButtonSize::IconSm, |r: &mut ButtonRecipes, _| {
            r.button.width.set(44.0);
            r.button.height.set(44.0);
            r.button.icon_size.set(18.0);
            r.button.pad_left.set(0.0);
            r.button.pad_right.set(0.0);
        })
        .variant(TABS_DECK, TabsVariant::Default, |r: &mut TabsRecipes, _| {
            r.tabs_list.height.on(State::HORIZONTAL, 44.0);
            r.tabs_list.pad_top.set(0.0);
            r.tabs_list.pad_bottom.set(0.0);
            r.tabs_trigger.height_inset.set(0.0);
            r.tabs_trigger.pad_left.set(13.0);
            r.tabs_trigger.pad_right.set(13.0);
            r.tabs_trigger.pad_left.on(State::ICON_START, 11.0);
        })
        .variant(
            INPUT_DECK,
            InputVariant::Default,
            |r: &mut InputRecipes, _| {
                r.input.height.set(44.0);
                r.input.pad_left.set(14.0);
                r.input.pad_right.set(14.0);
                r.input.pad_top.set(10.0);
                r.input.pad_bottom.set(10.0);
            },
        )
        .variant(
            SLIDER_DECK,
            SliderVariant::Default,
            |r: &mut SliderRecipes, _| {
                r.slider.min_height.set(44.0);
                r.slider_track.height.set(6.0);
                r.slider_thumb.height.set(16.0);
                r.slider_thumb.width.set(16.0);
                r.slider_thumb.hit_inset_x.set(12.0);
                r.slider_thumb.hit_inset_y.set(14.0);
            },
        )
        .variant(
            CHECK_DECK,
            CheckboxVariant::Default,
            |r: &mut CheckboxRecipes, _| {
                r.checkbox.width.set(20.0);
                r.checkbox.height.set(20.0);
                r.checkbox.hit_inset_x.set(12.0);
                r.checkbox.hit_inset_y.set(12.0);
                r.checkbox_indicator.icon_size.set(14.0);
            },
        )
        .variant(
            BADGE_DECK,
            BadgeVariant::Default,
            |r: &mut BadgeRecipes, _| {
                r.badge.height.set(24.0);
                r.badge.pad_left.set(9.0);
                r.badge.pad_right.set(9.0);
                r.badge.text_size.set(TextSize::Px(12.0));
                r.badge.weight.set(Weight::Medium);
            },
        );
    theme.metrics = Metrics {
        text_xs: 12.0,
        text_sm: 14.0,
        text_base: 16.0,
        text_lg: 18.0,
        line_xs: 17.0,
        line_sm: 21.0,
        line_base: 24.0,
        line_lg: 28.0,
        text_mono: 13.0,
        text_heading: 22.0,
        field_max_width: 420.0,
        icon: 16.0,
        icon_stroke: 2.0,
        border: 1.0,
    };
    theme
}

fn build_theme(sh: ShPalette, radius: f32) -> Theme {
    let mut theme = base_theme(sh.clone(), radius);
    theme.light = sh.clone();
    theme.dark = sh;
    theme
}

/// 安装完整外观：调色板、组件主题、字体、圆角半径以及 egui 的触屏点击门槛。
pub fn apply(ctx: &Context, kind: ThemeKind, corners: CornerStyle) {
    let p = palette(kind);
    let radius = if corners == CornerStyle::Rounded {
        12.0
    } else {
        0.0
    };
    build_theme(tokens_for(kind), radius).apply_with_fonts(ctx, system_fonts());
    ctx.set_theme(if p.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    // 教室触摸：按得重一点、手指滑一点仍算点击（原版 0.8s / 6px 对触摸偏严）。
    ctx.options_mut(|o| {
        o.input_options.max_click_duration = 2.5;
        o.input_options.max_click_dist = 12.0;
    });
    ctx.all_styles_mut(|st| {
        st.interaction.selectable_labels = false;
        let sc = &mut st.spacing.scroll;
        sc.floating = false;
        sc.bar_width = 6.0;
        sc.bar_inner_margin = 8.0;
        sc.bar_outer_margin = 4.0;
        sc.handle_min_length = 28.0;
    });
}

const APPLIED_ID: &str = "lexideck.control.appearance";

/// 幂等同步：只有主题或轮廓真的变了才重装 shadcn 主题和字体。
pub fn sync(ctx: &Context, kind: ThemeKind, corners: CornerStyle) {
    set_current(kind, corners);
    let id = egui::Id::new(APPLIED_ID);
    let applied = ctx.data(|d| d.get_temp::<(ThemeKind, CornerStyle)>(id));
    if applied != Some((kind, corners)) {
        apply(ctx, kind, corners);
        ctx.data_mut(|d| d.insert_temp(id, (kind, corners)));
    }
}

thread_local! {
    static CURRENT: std::cell::Cell<(ThemeKind, CornerStyle)> =
        const { std::cell::Cell::new((ThemeKind::Plain, CornerStyle::Rounded)) };
}

pub fn set_current(kind: ThemeKind, corners: CornerStyle) {
    CURRENT.with(|c| c.set((kind, corners)));
}

pub fn current() -> (ThemeKind, CornerStyle) {
    CURRENT.with(|c| c.get())
}

pub fn pal() -> DeckPalette {
    let (kind, _) = current();
    palette(kind)
}

pub fn rounded() -> bool {
    current().1 == CornerStyle::Rounded
}

/// 圆角值：圆角模式取给定值，直角模式一律 0。
pub fn r_u8(base: u8) -> u8 {
    if rounded() {
        base
    } else {
        0
    }
}

pub fn r(base: u8) -> CornerRadius {
    CornerRadius::same(r_u8(base))
}

/// 圆角模式下是胶囊（高度一半），直角模式下是 0。
pub fn pill_corner(height: f32) -> CornerRadius {
    if rounded() {
        CornerRadius::same((height * 0.5).clamp(0.0, 120.0) as u8)
    } else {
        CornerRadius::ZERO
    }
}

/// 控制面板背景（也用于 app 在控件安装前的首帧清屏）。
pub fn canvas_bg(kind: ThemeKind) -> Color32 {
    palette(kind).bg
}

// ───────────────────────── Fonts ─────────────────────────

pub const FAM_UI: &str = "lexi-ui";
pub const FAM_UI_BOLD: &str = "lexi-ui-bold";
pub const FAM_CN: &str = "lexi-cn";
pub const FAM_CN_BOLD: &str = "lexi-cn-bold";
pub const FAM_DISPLAY: &str = "lexi-display";
pub const FAM_DISPLAY_BOLD: &str = "lexi-display-bold";
pub const FAM_MONO: &str = "lexi-mono";

pub fn f_ui(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_UI.into()))
}
pub fn f_ui_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_UI_BOLD.into()))
}
pub fn f_cn(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_CN.into()))
}
pub fn f_cn_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_CN_BOLD.into()))
}
pub fn f_display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_DISPLAY.into()))
}
pub fn f_display_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_DISPLAY_BOLD.into()))
}
pub fn f_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_MONO.into()))
}

fn font_dir() -> std::path::PathBuf {
    if let Ok(windir) = std::env::var("WINDIR") {
        let p = std::path::PathBuf::from(windir).join("Fonts");
        if p.is_dir() {
            return p;
        }
    }
    std::path::PathBuf::from("C:/Windows/Fonts")
}

fn add_font(
    defs: &mut FontDefinitions,
    key: &str,
    file: &str,
    coords: Option<(&'static [u8; 4], f32)>,
) -> bool {
    let path = font_dir().join(file);
    let Ok(bytes) = std::fs::read(&path) else {
        return false;
    };
    let mut data = FontData::from_owned(bytes);
    if let Some((axis, value)) = coords {
        data = data.tweak(egui::FontTweak {
            coords: VariationCoords::new([(axis, value)]),
            ..Default::default()
        });
    }
    defs.font_data.insert(key.to_owned(), Arc::new(data));
    true
}

/// Windows 字体链：Bahnschrift（英文展示/数字）、雅黑（中文）、Segoe UI（UI）、Consolas（等宽标注）。
pub fn system_fonts() -> FontDefinitions {
    static CACHE: OnceLock<FontDefinitions> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut defs = FontDefinitions::default();
            let yahei = add_font(&mut defs, "lexi-yahei", "msyh.ttc", None);
            let yahei_bold = add_font(&mut defs, "lexi-yahei-bold", "msyhbd.ttc", None);
            let segoe = add_font(&mut defs, "lexi-segoe", "segoeui.ttf", None);
            let segoe_bold = add_font(&mut defs, "lexi-segoeuib", "segoeuib.ttf", None);
            let bahn = add_font(
                &mut defs,
                "lexi-bahn",
                "bahnschrift.ttf",
                Some((b"wght", 600.0)),
            );
            let bahn_bold = add_font(
                &mut defs,
                "lexi-bahn-bold",
                "bahnschrift.ttf",
                Some((b"wght", 700.0)),
            );
            let consola = add_font(&mut defs, "lexi-consola", "consola.ttf", None);

            let mut emoji: Vec<String> = defs
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|k| k == "NotoEmoji-Regular" || k == "emoji-icon-font")
                .collect();
            if emoji.is_empty() {
                emoji = vec!["NotoEmoji-Regular".into(), "emoji-icon-font".into()];
            }
            fn list(keys: &[&str], emoji: &[String]) -> Vec<String> {
                let mut v: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
                v.extend(emoji.iter().cloned());
                v
            }
            fn put(defs: &mut FontDefinitions, name: &str, keys: &[&str], emoji: &[String]) {
                if !keys.is_empty() {
                    defs.families
                        .insert(FontFamily::Name(name.into()), list(keys, emoji));
                }
            }

            let mut base_prop: Vec<String> = Vec::new();
            if segoe {
                base_prop.push("lexi-segoe".into());
            }
            if yahei {
                base_prop.push("lexi-yahei".into());
            }
            base_prop.extend(emoji.iter().cloned());
            defs.families.insert(FontFamily::Proportional, base_prop);

            let mut base_mono: Vec<String> = Vec::new();
            if consola {
                base_mono.push("lexi-consola".into());
            }
            if yahei {
                base_mono.push("lexi-yahei".into());
            }
            base_mono.extend(emoji.iter().cloned());
            defs.families.insert(FontFamily::Monospace, base_mono);

            let mut ui = Vec::new();
            if segoe {
                ui.push("lexi-segoe");
            }
            if yahei {
                ui.push("lexi-yahei");
            }
            put(&mut defs, FAM_UI, &ui, &emoji);

            let mut ui_bold = Vec::new();
            if segoe_bold {
                ui_bold.push("lexi-segoeuib");
            }
            if yahei_bold {
                ui_bold.push("lexi-yahei-bold");
            } else if yahei {
                ui_bold.push("lexi-yahei");
            }
            put(&mut defs, FAM_UI_BOLD, &ui_bold, &emoji);

            let mut cn = Vec::new();
            if yahei {
                cn.push("lexi-yahei");
            }
            if segoe {
                cn.push("lexi-segoe");
            }
            put(&mut defs, FAM_CN, &cn, &emoji);

            let mut cn_bold = Vec::new();
            if yahei_bold {
                cn_bold.push("lexi-yahei-bold");
            } else if yahei {
                cn_bold.push("lexi-yahei");
            }
            put(&mut defs, FAM_CN_BOLD, &cn_bold, &emoji);

            let mut display = Vec::new();
            if bahn {
                display.push("lexi-bahn");
            } else if segoe_bold {
                display.push("lexi-segoeuib");
            }
            if yahei_bold {
                display.push("lexi-yahei-bold");
            } else if yahei {
                display.push("lexi-yahei");
            }
            put(&mut defs, FAM_DISPLAY, &display, &emoji);

            let mut display_bold = Vec::new();
            if bahn_bold {
                display_bold.push("lexi-bahn-bold");
            } else if segoe_bold {
                display_bold.push("lexi-segoeuib");
            }
            if yahei_bold {
                display_bold.push("lexi-yahei-bold");
            } else if yahei {
                display_bold.push("lexi-yahei");
            }
            put(&mut defs, FAM_DISPLAY_BOLD, &display_bold, &emoji);

            let mut mono = Vec::new();
            if consola {
                mono.push("lexi-consola");
            }
            if yahei {
                mono.push("lexi-yahei");
            }
            put(&mut defs, FAM_MONO, &mono, &emoji);
            defs
        })
        .clone()
}

fn rel_lum(c: Color32) -> f32 {
    let ch = |v: u8| -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (rel_lum(a), rel_lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// 键盘焦点环：青柠在浅米纸上的亮度对比不足，莱茵生命改用同色系的深橄榄绿。
pub fn focus_color(p: &DeckPalette) -> Color32 {
    if p.kind == ThemeKind::Rhine {
        p.accent_text
    } else {
        p.accent
    }
}

/// 卡页实时预览的右侧色条与色条上的小刻度。
/// 普通主题沿用 `preview_accent`；莱茵生命把鲜亮青柠留给色条，词性/变形仍用可读的深橄榄绿。
pub fn preview_bar_colors(p: &DeckPalette) -> (Color32, Color32) {
    if p.kind == ThemeKind::Rhine {
        (p.accent_hi, p.on_accent)
    } else {
        (p.preview_accent, p.preview_accent_fg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_themes_keep_text_and_controls_readable() {
        for kind in [
            ThemeKind::Plain,
            ThemeKind::Wuling,
            ThemeKind::Yellow,
            ThemeKind::Rhine,
        ] {
            let p = palette(kind);
            assert!(contrast(p.text, p.bg) >= 10.0, "{kind:?} text/bg");
            assert!(
                contrast(p.text_secondary, p.bg) >= 6.0,
                "{kind:?} secondary/bg"
            );
            assert!(contrast(p.text_muted, p.bg) >= 4.5, "{kind:?} muted/bg");
            assert!(contrast(p.text_muted, p.card) >= 4.5, "{kind:?} muted/card");
            assert!(
                contrast(p.accent_text, p.card) >= 4.5,
                "{kind:?} accent_text/card"
            );
            assert!(
                contrast(p.on_accent, p.accent) >= 4.5,
                "{kind:?} on_accent/accent"
            );
            assert!(contrast(p.rail_fg, p.rail) >= 4.5, "{kind:?} rail_fg/rail");
            assert!(
                contrast(p.rail_fg_strong, p.rail) >= 7.0,
                "{kind:?} rail_strong/rail"
            );
            assert!(
                contrast(p.rail_active_fg, p.rail_active_bg) >= 4.5,
                "{kind:?} rail_active"
            );
            assert!(
                contrast(p.preview_fg, p.preview_card) >= 10.0,
                "{kind:?} preview_fg"
            );
            assert!(
                contrast(p.preview_muted, p.preview_card) >= 4.5,
                "{kind:?} preview_muted"
            );
            assert!(
                contrast(p.preview_accent, p.preview_card) >= 4.5,
                "{kind:?} preview_accent"
            );
            let (preview_bar, preview_bar_fg) = preview_bar_colors(&p);
            assert!(
                contrast(preview_bar_fg, preview_bar) >= 4.5,
                "{kind:?} preview accent foreground"
            );
            assert!(
                contrast(focus_color(&p), p.bg) >= 3.0,
                "{kind:?} focus ring / bg"
            );
            // shadcn 控件的三组最关键配对。
            let sh = tokens_for(kind);
            assert!(contrast(sh.foreground, sh.background) >= 10.0);
            assert!(contrast(sh.primary_foreground, sh.primary) >= 4.5);
            assert!(contrast(sh.muted_foreground, sh.muted) >= 4.5);
        }
    }

    #[test]
    fn rhine_theme_uses_reference_paper_and_lime_signal() {
        let p = palette(ThemeKind::Rhine);
        assert!(!p.is_dark, "莱茵生命是浅米纸主题");
        // 画布取用户截图的主背景色；青柠取 RHINE OS 浅色主题的 lime 令牌。
        assert_eq!(p.bg, rgb(0xECE8E4), "画布应使用参考截图的浅米纸 #ECE8E4");
        assert_eq!(
            p.accent,
            rgb(0xA6DB24),
            "强调色应为 RHINE OS 的青柠 #A6DB24"
        );
        assert_eq!(p.accent_text, rgb(0x4E6A06), "浅底文字用深橄榄绿保证可读");
        assert_eq!(p.rail_active_bg, rgb(0x1A1814), "选中的侧轨项用墨色底");
        assert_eq!(p.rail_active_fg, rgb(0xA6DB24), "墨底上用青柠点出当前项");
        assert!(
            contrast(p.accent, p.bg) < 2.0,
            "青柠只适合做填充或标记，不应作为浅米纸上的正文"
        );
        assert!(contrast(p.accent_text, p.card) >= 4.5);
        assert!(contrast(p.on_accent, p.accent) >= 4.5);
        // 浮窗词卡沿用同一组纸色、墨色、青柠与深橄榄绿。
        let th = crate::theme::get(ThemeKind::Rhine);
        assert_eq!(th.bg, rgb(0xECE8E4), "浮窗词卡与预览同步使用参考底色");
        assert_eq!(th.block, rgb(0xA6DB24));
        assert_eq!(th.on_block, rgb(0x1A1814));
        assert_eq!(th.accent, rgb(0x4E6A06));
        assert!(contrast(th.accent, th.bg) >= 4.5);
        assert!(contrast(th.fg, th.bg) >= 10.0);
        assert!(contrast(th.fg3, th.bg) >= 4.5);
        assert_eq!(ThemeKind::parse("rhine"), ThemeKind::Rhine);
        assert_eq!(ThemeKind::parse("莱茵生命"), ThemeKind::Rhine);
        assert_eq!(ThemeKind::Rhine.as_str(), "rhine");
    }

    #[test]
    fn corner_style_changes_geometric_radius() {
        set_current(ThemeKind::Wuling, CornerStyle::Rounded);
        assert_eq!(r_u8(16), 16);
        assert_eq!(pill_corner(24.0), CornerRadius::same(12));
        set_current(ThemeKind::Wuling, CornerStyle::Square);
        assert_eq!(r_u8(16), 0);
        assert_eq!(pill_corner(24.0), CornerRadius::ZERO);
        set_current(ThemeKind::Plain, CornerStyle::Rounded);
    }
}
