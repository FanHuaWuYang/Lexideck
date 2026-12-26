//! 控制面板的轻量动效原语：只负责视觉时间轴，不改变业务状态，也不延迟点击。
//!
//! 统一的语言是「线性推进 + 三次缓出」：短、连续、无弹跳，快速反向时从当前值重定向。
//! 所有状态都放在 egui 的临时内存里；只有动画在飞时才请求下一帧，静息后不留定时器。
//! 黑色/白色按压遮罩遵循当前主题的明暗，不写死任何主题专用色。

use std::f32::consts::PI;

use eframe::egui::{
    pos2, vec2, Color32, CornerRadius, Id, Painter, Rect, Response, Stroke, StrokeKind, Ui,
};

use super::appearance::DeckPalette;

/// 悬停淡入（卡片、导航、主题卡）。
pub const HOVER: f32 = 0.16;
/// 按下释放后的回弹衰减。
pub const PRESS: f32 = 0.16;
/// 切页方向性入场。
pub const PAGE: f32 = 0.24;
/// 侧轨当前项滑移。
pub const NAV: f32 = 0.28;
/// 通用状态过渡（勾选底色、开关联动等）。
pub const STATE: f32 = 0.20;
/// KPI / 计数滚动。
pub const ROLL: f32 = 0.30;
/// 数值变化脉冲。
pub const POP: f32 = 0.26;
/// 主操作扫光。
pub const SWEEP: f32 = 0.38;
/// 底栏反馈入场。
pub const FEEDBACK: f32 = 0.18;

/// 切页位移距离（逻辑像素）。
pub const PAGE_SHIFT: f32 = 14.0;

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[allow(dead_code)]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// 0 → 1 → 0 的平滑脉冲，两端严格为 0。
pub fn pulse(t: f32) -> f32 {
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    (PI * t).sin().max(0.0)
}

/// 预乘 alpha 的颜色淡入/淡出。
pub fn fade(color: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (color.r() as f32 * f).round() as u8,
        (color.g() as f32 * f).round() as u8,
        (color.b() as f32 * f).round() as u8,
        (color.a() as f32 * f).round() as u8,
    )
}

/// 预乘 alpha 的线性混色。只用于视觉过渡，不进入主题对比度测试。
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

fn fnv1a(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn now(ui: &Ui) -> f64 {
    ui.input(|i| i.time)
}

#[derive(Clone, Copy)]
struct TweenState {
    from: f32,
    to: f32,
    start: f64,
    dur: f32,
    active: bool,
}

fn tween_value(st: &TweenState, now: f64) -> f32 {
    if !st.active {
        return st.to;
    }
    let t = ((now - st.start) / st.dur.max(0.001) as f64) as f32;
    st.from + (st.to - st.from) * ease_out_cubic(t)
}

/// 可重定向的 f32 缓动：首次直接落在目标；之后每次目标变化都从当前视觉值平滑接续。
/// 只在实际运动中请求重绘，到达目标后保留终值并停止请求。
pub fn tween(ui: &Ui, id: Id, target: f32, dur: f32) -> f32 {
    let key = id.with("lexideck.motion.tween.v1");
    let time = now(ui);
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<TweenState>(key))
        .unwrap_or(TweenState {
            from: target,
            to: target,
            start: time,
            dur: dur.max(0.001),
            active: false,
        });
    if (st.to - target).abs() > 1e-5 {
        let current = tween_value(&st, time);
        st.from = current;
        st.to = target;
        st.start = time;
        st.dur = dur.max(0.001);
        st.active = (target - current).abs() > 1e-5;
    }
    let mut value = target;
    if st.active {
        let linear = ((time - st.start) / st.dur as f64).clamp(0.0, 1.0) as f32;
        if linear >= 1.0 {
            st.from = target;
            st.active = false;
            value = target;
        } else {
            value = st.from + (target - st.from) * ease_out_cubic(linear);
            ui.ctx().request_repaint();
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, st));
    value
}

/// 计数/数字滚动：从当前屏幕值向新目标取整过渡，快速连点自动重定向。
pub fn roll_u32(ui: &Ui, id: Id, target: u32, dur: f32) -> u32 {
    tween(ui, id, target as f32, dur).round().max(0.0) as u32
}

#[derive(Clone, Copy)]
struct EnterState {
    key: u64,
    start: f64,
    from: f32,
    active: bool,
}

/// 内容换新时的入场进度：首次直接为 1；key 变化后从 0 缓出到 1。
/// 若上一次入场尚未完成，则从当前进度接续，避免快速更新时闪回。
pub fn keyed_enter(ui: &Ui, id: Id, key: u64, dur: f32) -> f32 {
    let state_id = id.with("lexideck.motion.enter.v1");
    let time = now(ui);
    let dur = dur.max(0.001);
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<EnterState>(state_id))
        .unwrap_or(EnterState {
            key,
            start: time,
            from: 1.0,
            active: false,
        });
    if st.key != key {
        let cur = if st.active {
            let old_lin = ((time - st.start) / dur as f64).clamp(0.0, 1.0) as f32;
            st.from + (1.0 - st.from) * old_lin
        } else {
            1.0
        };
        st = EnterState {
            key,
            start: time,
            from: if st.active { cur } else { 0.0 },
            active: true,
        };
    }
    let mut value = 1.0;
    if st.active {
        let lin = ((time - st.start) / dur as f64).clamp(0.0, 1.0) as f32;
        if lin >= 1.0 {
            st.active = false;
        } else {
            let raw = st.from + (1.0 - st.from) * lin;
            value = ease_out_cubic(raw);
            ui.ctx().request_repaint();
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, st));
    value
}

#[derive(Clone, Copy)]
struct ChangeState {
    key: u64,
    start: f64,
    from_amp: f32,
}

/// 当 key（数值/文字指纹）变化时返回 0→1→0 的脉冲；首次调用保持静息。
pub fn change_pulse(ui: &Ui, id: Id, key: u64, dur: f32) -> f32 {
    let state_id = id.with("lexideck.motion.change.v1");
    let time = now(ui);
    let dur = dur.max(0.001);
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<ChangeState>(state_id))
        .unwrap_or(ChangeState {
            key,
            start: f64::NEG_INFINITY,
            from_amp: 0.0,
        });
    if st.key != key {
        let old_t = ((time - st.start) / dur as f64) as f32;
        let old_amp = if (0.0..1.0).contains(&old_t) {
            pulse(old_t)
        } else {
            0.0
        };
        st = ChangeState {
            key,
            start: time,
            from_amp: old_amp,
        };
    }
    let t = ((time - st.start) / dur as f64) as f32;
    let value = if (0.0..1.0).contains(&t) {
        ui.ctx().request_repaint();
        (st.from_amp * (1.0 - t).powi(2) + pulse(t)).min(1.0)
    } else {
        st.from_amp = 0.0;
        0.0
    };
    ui.ctx().data_mut(|d| d.insert_temp(state_id, st));
    value
}

#[derive(Clone, Copy)]
struct PageState {
    page: u8,
    dir: f32,
    start: f64,
    active: bool,
}

/// 方向性切页：向更高索引切页时从右 14px 滑入，反向从左滑入，同时淡入。
/// 返回 (dx, opacity)。旧页不保留残影；新页立即可交互，位移只是绘制层。
pub fn page_enter(ui: &Ui, page: u8) -> (f32, f32) {
    let state_id = Id::new("lexideck.motion.page.v1");
    let time = now(ui);
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<PageState>(state_id))
        .unwrap_or(PageState {
            page,
            dir: 0.0,
            start: time,
            active: false,
        });
    if st.page != page {
        st.dir = if page > st.page { 1.0 } else { -1.0 };
        st.page = page;
        st.start = time;
        st.active = true;
    }
    let mut e = 1.0;
    if st.active {
        let lin = ((time - st.start) / PAGE as f64).clamp(0.0, 1.0) as f32;
        if lin >= 1.0 {
            st.active = false;
        } else {
            e = ease_out_cubic(lin);
            ui.ctx().request_repaint();
        }
    }
    // Keep the incoming page readable while it glides: 72% → 100% opacity (no ghostly wash).
    let result = (st.dir * PAGE_SHIFT * (1.0 - e), 0.72 + 0.28 * e);
    ui.ctx().data_mut(|d| d.insert_temp(state_id, st));
    result
}

#[derive(Clone, Copy)]
struct PressState {
    level: f32,
    last: f64,
}

/// 真正按住且指针仍在控件内；拖出热区立即取消按压外观。
pub fn held(ui: &Ui, resp: &Response, rect: Rect) -> bool {
    resp.is_pointer_button_down_on()
        && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
}

/// 自定义控件的按压级别：按下同帧到 1；松开/滑出后 160ms 内平滑衰减，可随时再次按下。
pub fn press(ui: &Ui, id: Id, down: bool) -> f32 {
    let key = id.with("lexideck.motion.press.v1");
    let time = now(ui);
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<PressState>(key))
        .unwrap_or(PressState {
            level: 0.0,
            last: time,
        });
    if down {
        st.level = 1.0;
        st.last = time;
    } else if st.level > 0.0 {
        let dt = (time - st.last).max(0.0) as f32;
        if dt > 0.08 {
            st.level = 0.0;
        } else {
            st.level = (st.level - dt / PRESS).max(0.0);
        }
        if st.level > 0.0 {
            ui.ctx().request_repaint();
        }
        st.last = time;
    } else {
        st.last = time;
    }
    let level = st.level;
    ui.ctx().data_mut(|d| d.insert_temp(key, st));
    level
}

/// 按压遮罩：浅色主题略压暗，黄黑暗色主题略提亮，逐帧按级别淡出。
pub fn press_wash(painter: &Painter, rect: Rect, radius: u8, level: f32, p: &DeckPalette) {
    if level <= 0.002 {
        return;
    }
    let alpha = (level * 24.0).round().clamp(0.0, 255.0) as u8;
    let col = if p.is_dark {
        Color32::from_white_alpha(alpha)
    } else {
        Color32::from_black_alpha(alpha)
    };
    painter.rect_filled(rect, CornerRadius::same(radius), col);
    if level > 0.08 {
        let ring = if p.is_dark { p.accent } else { p.accent_text };
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0, fade(ring, 0.22 * level)),
            StrokeKind::Inside,
        );
    }
}

#[derive(Clone, Copy)]
struct BurstState {
    start: f64,
}

/// 启动一次性的扫光/强调反馈计时器（重复触发会从当下重新开始）。
pub fn start_burst(ui: &Ui, id: Id) {
    let time = now(ui);
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            id.with("lexideck.motion.burst.v1"),
            BurstState { start: time },
        )
    });
    ui.ctx().request_repaint();
}

/// 正在进行的 burst 的线性进度 [0,1)；完成后返回 None 并停止请求重绘。
pub fn burst_t(ui: &Ui, id: Id, dur: f32) -> Option<f32> {
    let time = now(ui);
    let st = ui
        .ctx()
        .data(|d| d.get_temp::<BurstState>(id.with("lexideck.motion.burst.v1")))?;
    let t = ((time - st.start) / dur.max(0.001) as f64) as f32;
    if (0.0..1.0).contains(&t) {
        ui.ctx().request_repaint();
        Some(t)
    } else {
        None
    }
}

/// 一次从左扫到右的柔和亮带，适合主操作 / 保存成功反馈。
/// `color` 自带透明度；函数内部随进度继续淡出，最后完全消失。
pub fn paint_sweep(painter: &Painter, rect: Rect, radius: u8, t: f32, color: Color32) {
    if !(0.0..1.0).contains(&t) || rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let e = ease_out_cubic(t);
    let band_w = (rect.width() * 0.42).clamp(24.0, 140.0);
    let x0 = rect.left() - band_w + (rect.width() + band_w) * e;
    let band = Rect::from_min_size(pos2(x0, rect.top()), vec2(band_w, rect.height()));
    let clip = rect.shrink(1.0).intersect(painter.clip_rect());
    let clipped = band.intersect(clip);
    if clipped.is_positive() {
        let cp = painter.with_clip_rect(clip);
        cp.rect_filled(
            clipped,
            CornerRadius::same(radius.min(10)),
            fade(color, (1.0 - t).powf(1.2)),
        );
    }
}

pub fn text_key(text: &str) -> u64 {
    fnv1a(text) ^ 0x9e3779b97f4a7c15
}

#[cfg(test)]
pub fn peek_page(ctx: &eframe::egui::Context) -> Option<(u8, f32, f32, bool)> {
    let st = ctx.data(|d| d.get_temp::<PageState>(Id::new("lexideck.motion.page.v1")))?;
    let time = ctx.input(|i| i.time);
    let lin = ((time - st.start) / PAGE as f64).clamp(0.0, 1.0) as f32;
    let e = if st.active { ease_out_cubic(lin) } else { 1.0 };
    Some((
        st.page,
        st.dir * PAGE_SHIFT * (1.0 - e),
        0.72 + 0.28 * e,
        st.active,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2, RawInput};

    fn at_time<T>(ctx: &egui::Context, time: f64, add: impl FnOnce(&mut Ui) -> T) -> T {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            time: Some(time),
            focused: true,
            ..Default::default()
        };
        let mut result = None;
        let mut add = Some(add);
        let mut out = ctx.run_ui(input, |ui| {
            if let Some(add) = add.take() {
                result = Some(add(ui));
            }
        });
        out.textures_delta.clear();
        result.unwrap()
    }

    #[test]
    fn easing_curves_start_fast_and_hit_exact_endpoints() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.25) > 0.5, "三次缓出应先快后稳");
        assert!((ease_in_out_cubic(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(pulse(0.0), 0.0);
        assert!((pulse(0.5) - 1.0).abs() < 1e-6);
        assert!(pulse(1.0).abs() < 1e-6);
    }

    #[test]
    fn color_helpers_keep_premultiplied_channels_valid() {
        let a = Color32::from_rgb(30, 60, 90);
        let b = Color32::from_rgb(210, 180, 150);
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        let half = mix(a, b, 0.5);
        assert!(half.r() > a.r() && half.r() < b.r());
        let faded = fade(a, 0.5);
        assert_eq!(faded.a(), 128);
        assert!(faded.r() <= a.r());
        assert_eq!(fade(a, 0.0).a(), 0);
        assert_eq!(fade(a, 1.0), a);
    }

    #[test]
    fn text_key_is_stable_and_distinguishes_statuses() {
        assert_eq!(text_key("已保存"), text_key("已保存"));
        assert_ne!(text_key("已保存"), text_key("已清空搜索"));
    }

    #[test]
    fn tween_retargets_from_current_value_and_finishes_cleanly() {
        let ctx = egui::Context::default();
        let id = Id::new("test.tween");
        assert_eq!(at_time(&ctx, 0.0, |ui| tween(ui, id, 0.0, 0.2)), 0.0);
        let at_retarget = at_time(&ctx, 0.02, |ui| tween(ui, id, 100.0, 0.2));
        assert_eq!(
            at_retarget, 0.0,
            "a retarget starts from the previous visual value"
        );
        let rising = at_time(&ctx, 0.04, |ui| tween(ui, id, 100.0, 0.2));
        assert!(
            rising > 0.0 && rising < 100.0,
            "should be mid-flight: {rising}"
        );
        // Reverse before the first tween finishes: it must continue from the current
        // visual value instead of jumping back to 0.
        let before_reverse = at_time(&ctx, 0.07, |ui| tween(ui, id, 100.0, 0.2));
        assert!(before_reverse > rising);
        let reverse_turn = at_time(&ctx, 0.08, |ui| tween(ui, id, 0.0, 0.2));
        assert!(
            reverse_turn >= before_reverse,
            "the retarget frame hands over from the previous path: {before_reverse} → {reverse_turn}"
        );
        let reversing = at_time(&ctx, 0.12, |ui| tween(ui, id, 0.0, 0.2));
        assert!(
            reversing > 0.0 && reversing < reverse_turn,
            "retargeted value {reversing} from {reverse_turn}"
        );
        let done = at_time(&ctx, 0.6, |ui| tween(ui, id, 0.0, 0.2));
        assert_eq!(done, 0.0);
    }

    #[test]
    fn page_enter_slides_from_navigation_direction_and_settles() {
        let ctx = egui::Context::default();
        let a = at_time(&ctx, 0.0, |ui| page_enter(ui, 0));
        assert_eq!(a, (0.0, 1.0), "first frame is already at rest");
        let b = at_time(&ctx, 0.02, |ui| page_enter(ui, 2));
        assert!(
            b.0 > 0.0 && b.0 <= PAGE_SHIFT,
            "forward entry slides from the right: {b:?}"
        );
        assert!(b.1 >= 0.72 && b.1 < 1.0, "and fades in: {b:?}");
        let c = at_time(&ctx, 0.04, |ui| page_enter(ui, 0));
        assert!(c.0 < 0.0, "backward entry slides from the left: {c:?}");
        let done = at_time(&ctx, 0.8, |ui| page_enter(ui, 0));
        assert_eq!(done, (0.0, 1.0));
        let (page, dx, alpha, active) = peek_page(&ctx).unwrap();
        assert_eq!(page, 0);
        assert_eq!((dx, alpha, active), (0.0, 1.0, false));
    }

    #[test]
    fn burst_is_one_shot_and_stops_requesting_work() {
        let ctx = egui::Context::default();
        let id = Id::new("test.burst");
        let mut before = None;
        at_time(&ctx, 1.0, |ui| before = burst_t(ui, id, SWEEP));
        assert!(before.is_none(), "no burst before it starts");
        at_time(&ctx, 1.0, |ui| start_burst(ui, id));
        let mid = at_time(&ctx, 1.10, |ui| burst_t(ui, id, SWEEP));
        assert!(mid.is_some_and(|t| t > 0.0 && t < 1.0));
        let done = at_time(&ctx, 1.8, |ui| burst_t(ui, id, SWEEP));
        assert!(done.is_none(), "one-shot sweep must end by itself");
    }

    #[test]
    fn count_roll_keyed_enter_and_change_pulse_are_bounded_and_finish() {
        let ctx = egui::Context::default();
        let roll_id = Id::new("test.roll");
        assert_eq!(at_time(&ctx, 0.0, |ui| roll_u32(ui, roll_id, 7, ROLL)), 7);
        assert_eq!(
            at_time(&ctx, 0.01, |ui| roll_u32(ui, roll_id, 12, ROLL)),
            7,
            "the first frame of a retarget still shows the old value"
        );
        let mid = at_time(&ctx, 0.08, |ui| roll_u32(ui, roll_id, 12, ROLL));
        assert!(
            mid > 7 && mid < 12,
            "count should roll through values: {mid}"
        );
        assert_eq!(at_time(&ctx, 0.6, |ui| roll_u32(ui, roll_id, 12, ROLL)), 12);

        let enter_id = Id::new("test.enter");
        assert_eq!(
            at_time(&ctx, 0.7, |ui| keyed_enter(ui, enter_id, 1, STATE)),
            1.0
        );
        assert_eq!(
            at_time(&ctx, 0.7167, |ui| keyed_enter(ui, enter_id, 2, STATE)),
            0.0
        );
        let mid = at_time(&ctx, 0.78, |ui| keyed_enter(ui, enter_id, 2, STATE));
        assert!(mid > 0.0 && mid < 1.0, "keyed content enter: {mid}");
        assert_eq!(
            at_time(&ctx, 1.2, |ui| keyed_enter(ui, enter_id, 2, STATE)),
            1.0
        );

        let pulse_id = Id::new("test.pulse");
        assert_eq!(
            at_time(&ctx, 2.0, |ui| change_pulse(ui, pulse_id, 1, POP)),
            0.0
        );
        assert_eq!(
            at_time(&ctx, 2.0167, |ui| change_pulse(ui, pulse_id, 2, POP)),
            0.0
        );
        let mid = at_time(&ctx, 2.1, |ui| change_pulse(ui, pulse_id, 2, POP));
        assert!(mid > 0.0 && mid <= 1.0, "numeric change pulse: {mid}");
        assert_eq!(
            at_time(&ctx, 2.4, |ui| change_pulse(ui, pulse_id, 2, POP)),
            0.0
        );
    }
}
