//! Waiting and state: spinners, badges, empty
//! states, and the entrance every arriving piece of content shares.

use nsh_core::{
    element::{ImageSrc, Timing},
    prelude::*,
};

use super::{
    Typo,
    icons::{Icon, icon},
    theme::{Type, color, motion},
};

const SPINNER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M12 3.2a8.8 8.8 0 1 1-8.8 8.8"/></svg>"#;

/// An indeterminate spinner `size` points wide; still, with reduced motion.
pub fn spinner(size: f32, tint: impl IntoReactive<AdaptiveColor>) -> impl IntoElement {
    svg(ImageSrc::svg_markup(SPINNER))
        .size(px(size))
        .flex_shrink_0()
        .text_color(tint)
        .when(!reduce_motion(), |s| s.animate_spin())
        .accessibility_elements_hidden(true)
}

/// Keep the track mounted across progress ticks. Unknown totals must not
/// look like zero progress.
pub(crate) fn task_progress(
    label: impl Fn() -> &'static str + Copy + 'static,
    percent: impl Fn() -> Option<f32> + Copy + 'static,
) -> View {
    let known = computed(move || percent().is_some());
    view()
        .w_full()
        .justify_center()
        .child(when(
            move || !known.get(),
            || view().items_center().child(spinner(18., color::accent())),
        ))
        .child(when(
            move || known.get(),
            move || {
                nsh_base::progress()
                    .accessibility_label(move || Some(label().into()))
                    .value(move || percent().unwrap_or_default())
                    .track_style(|s| {
                        s.h(px(6.))
                            .rounded_full()
                            .bg(color::track())
                            .overflow_hidden()
                    })
                    .indicator_style(|s| {
                        s.h(px(6.))
                            .rounded_full()
                            .bg(color::accent())
                            .transition_all()
                            .duration(if reduce_motion() { 0. } else { motion::FAST })
                    })
            },
        ))
}

/// A service or package mark, sized independently of surrounding text.
pub(crate) fn service_mark(glyph: Icon, side: f32) -> View {
    view()
        .size(px(side))
        .flex_shrink_0()
        .rounded(px(side * 0.26))
        .items_center()
        .justify_center()
        .bg(color::accent_soft())
        .child(icon(glyph, side * 0.54, color::accent_ink()))
}

pub(crate) fn identity(
    mark: impl IntoElement,
    title: impl IntoReactive<SharedString>,
    detail: impl IntoReactive<SharedString>,
) -> View {
    view()
        .items_center()
        .gap_1()
        .child(view().mb_2().child(mark))
        .child(
            text(title)
                .typo(Type::Title)
                .text_color(color::ink())
                .text_center(),
        )
        .child(
            text(detail)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::muted())
                .text_center(),
        )
}

/// Match the home reading plane without exposing actions or unverified data.
pub(crate) fn startup(reading: Signal<bool>) -> View {
    use crate::i18n::{catalog::copy, s};
    super::surface::viewport()
        .pt_safe_area_plus(px(0.0))
        .child(tab_placeholder(
            || s().today,
            move || {
                if reading.get() {
                    copy("Loading records…", "正在载入记录…").into()
                } else {
                    copy("Opening local data…", "正在打开本机数据…").into()
                }
            },
        ))
}

fn tab_placeholder(
    title: impl Fn() -> &'static str + 'static,
    status: impl Fn() -> SharedString + 'static,
) -> View {
    let bar = |width, height| {
        view()
            .w(px(width))
            .max_w_full()
            .h(px(height))
            .rounded(px(6.0))
            .bg(color::line())
            .accessibility_elements_hidden(true)
    };
    let column = || {
        view()
            .flex_1()
            .gap_3()
            .child(bar(56.0, 12.0))
            .child(bar(94.0, 28.0))
    };
    view()
        .pt(px(6.0))
        .px(px(super::space::GUTTER))
        .gap_3()
        .overflow_hidden()
        .child(
            view()
                .flex_row()
                .items_center()
                .min_h(px(48.0))
                .gap_3()
                .child(text(title).typo(Type::LargeTitle).text_color(color::ink()))
                .child(
                    text(status)
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .flex_1(),
                )
                .child(spinner(18.0, color::accent())),
        )
        .child(
            super::surface::card()
                .p_4()
                .gap_5()
                .child(bar(72.0, 16.0))
                .child(view().flex_row().gap_4().child(column()).child(column())),
        )
        .child(
            view()
                .my_2()
                .rounded_full()
                .h(px(50.0))
                .bg(color::surface().opacity(0.72)),
        )
        .child(
            super::surface::card()
                .p_4()
                .gap_4()
                .child(bar(82.0, 16.0))
                .child(bar(156.0, 12.0))
                .child(bar(204.0, 12.0))
                .child(bar(110.0, 16.0)),
        )
}

/// What a badge says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// A classification: neutral.
    Neutral,
    /// Worth a look.
    Caution,
}

impl Tone {
    fn colors(self) -> (AdaptiveColor, AdaptiveColor, AdaptiveColor) {
        match self {
            Tone::Neutral => (color::surface_2(), color::muted(), color::muted()),
            Tone::Caution => (color::caution_soft(), color::caution(), color::caution()),
        }
    }
}

/// A short state or classification in a pill, with an optional glyph.
pub fn badge(
    content: impl IntoReactive<SharedString>,
    tone: Tone,
    glyph: Option<Icon>,
) -> impl IntoElement {
    let (fill, ink, mark) = tone.colors();
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .pl(px(if glyph.is_some() { 7.0 } else { 9.0 }))
        .pr(px(9.0))
        .py(px(3.0))
        .rounded_full()
        .bg(fill)
        .self_start()
        .child(glyph.map(|glyph| icon(glyph, 13.0, mark)))
        .child(
            text(content)
                .typo(Type::Caption)
                .text_color(ink)
                .number_of_lines(1),
        )
}

/// Only an explicitly offline platform link triggers this neutral notice.
/// Unknown connectivity still tries requests; local records remain available.
pub fn offline_notice() -> impl IntoElement {
    when(
        || !network().online(),
        || {
            super::surface::card()
                .px(px(super::space::CARD))
                .py_3()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(Icon::Link, 18.0, color::muted()))
                .child(
                    text(|| {
                        crate::i18n::catalog::copy(
                            "Offline · Your local records are still available.",
                            "离线 · 仍可查看本机记录。",
                        )
                    })
                    .typo(Type::Subhead)
                    .text_color(color::body())
                    .flex_1(),
                )
        },
    )
}

/// An empty state with a title and an optional action.
pub fn empty_state(glyph: Icon, title: impl Fn() -> SharedString + 'static) -> EmptyState {
    EmptyState {
        glyph,
        title: Box::new(title),
        body: None,
        action: None,
    }
}

/// The configurable empty state [`empty_state`] returns.
pub struct EmptyState {
    glyph: Icon,
    title: Box<dyn Fn() -> SharedString>,
    body: Option<Box<dyn Fn() -> SharedString>>,
    action: Option<AnyElement>,
}

impl EmptyState {
    /// Optional supporting explanation beneath the heading.
    pub fn body(mut self, body: impl Fn() -> SharedString + 'static) -> Self {
        self.body = Some(Box::new(body));
        self
    }

    /// The next step, as a button row.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_element());
        self
    }
}

impl IntoElement for EmptyState {
    fn into_element(self) -> AnyElement {
        view()
            .items_center()
            .gap_4()
            .px_6()
            .py_8()
            .child(
                view()
                    .size(px(64.0))
                    .rounded_full()
                    .items_center()
                    .justify_center()
                    .bg(color::surface_2())
                    .child(icon(self.glyph, 28.0, color::ink())),
            )
            .child(
                view()
                    .items_center()
                    .gap_1()
                    .child(
                        text(self.title)
                            .typo(Type::Title)
                            .text_color(color::ink())
                            .text_center(),
                    )
                    .child(self.body.map(|body| {
                        text(body)
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .text_center()
                    })),
            )
            .child(self.action)
            .into_element()
    }
}

/// Wraps `child` so it fades in rising a few points when it is made;
/// `index` staggers siblings arriving together. Nothing moves with reduced
/// motion.
pub fn appear(index: u32, child: impl IntoElement) -> View {
    let still = reduce_motion();
    let shown = animated_value(if still { 1.0 } else { 0.0 });
    if !still {
        shown.timing_with(
            1.0,
            Timing {
                delay_ms: index.min(8) as f32 * motion::STAGGER,
                ..motion::ENTER
            },
        );
    }
    view()
        .bind_opacity(&shown)
        .bind_translate_y(&shown.interpolate(&[0.0, 1.0], &[motion::RISE, 0.0]))
        .child(child)
}

/// Move only the body of a retained task when its navigation depth changes.
/// The sheet itself owns presentation, dismissal and keyboard movement.
pub fn panel_stack(depth: impl Fn() -> u8 + 'static, child: impl IntoElement) -> View {
    let previous = stored(untracked(&depth));
    let shift = animated_value(0.0);
    effect(move || {
        let next = depth();
        let old = previous.replace(next);
        if reduce_motion() {
            shift.set(0.0);
        } else if next != old {
            shift.set(if next > old {
                motion::RISE
            } else {
                -motion::RISE
            });
            shift.timing(0.0, motion::FAST, motion::SETTLE);
        }
    });
    view()
        .bind_translate_x(&shift)
        .bind_opacity(&shift.interpolate(&[-motion::RISE, 0.0, motion::RISE], &[0.8, 1.0, 0.8]))
        .child(child)
}

/// All manual editors use the same exit choices after a change.
pub fn confirm_discard(asking: Signal<bool>, leave: impl FnOnce() + 'static) {
    if asking.get_untracked() {
        return;
    }
    dismiss_keyboard();
    asking.set(true);
    let s = crate::i18n::s();
    let answer = nsh_base::alert_dialog()
        .title(s.discard_changes)
        .cancel("keep", s.keep_editing)
        .destructive("discard", s.discard)
        .show();
    spawn(async move {
        let discard = answer
            .await
            .is_ok_and(|a| a.action.as_deref() == Some("discard"));
        if asking.try_set(false) && discard {
            leave();
        }
    });
}

/// A failed local write leaves the editor and its inputs intact.
pub fn storage_error(error: impl std::fmt::Display) {
    super::haptics::outcome(false);
    show_storage_error(error);
}

/// For a save control which already signals its own outcome.
pub(crate) fn show_storage_error(error: impl std::fmt::Display) {
    log::error!("local write failed: {error}");
    let answer = nsh_base::alert_dialog()
        .title(crate::i18n::s().storage_unavailable)
        .description(crate::i18n::s().error_transaction_storage)
        .action("close", crate::i18n::s().close)
        .show();
    spawn(async move {
        let _ = answer.await;
    });
}

/// Keep a failed Undo available for another attempt within the normal toast lifetime.
pub fn undo_write(action: std::rc::Rc<dyn Fn() -> Result<(), String>>) {
    if let Err(error) = action() {
        log::error!("Undo could not commit: {error}");
        let retry = action.clone();
        super::toast::show_toast(
            crate::i18n::s().error_transaction_storage,
            Some((
                crate::i18n::s().try_again.into(),
                std::rc::Rc::new(move || undo_write(retry.clone())),
            )),
        );
    }
}
