//! The meal's photo as the page's header: full-bleed under the status bar,
//! drifting slower than the page as it scrolls and stretching when pulled
//! (both natively, from the scroll offset). A caption shows recognition status.

use nsh_core::{element::AnimatedValue, prelude::*};

use super::draft::Draft;
use crate::{
    i18n::s,
    ui::{Type, Typo, color, feedback::spinner},
};

/// How far the content panel rises over the photo's bottom edge.
pub const OVERLAP: f32 = 28.0;

/// The photo's height for a window `width` wide.
pub fn header_height(width: f32) -> f32 {
    (width * 0.95).round().clamp(240.0, 560.0)
}

/// The header, while there is a photo or one is being prepared; made again
/// for the window's width (it is not known before the first layout).
pub fn photo_header(draft: Draft, scroll: AnimatedValue) -> impl IntoElement {
    dynamic(move || {
        let height = header_height(window().width.0);
        untracked(|| header(draft, scroll, height))
    })
}

fn header(draft: Draft, scroll: AnimatedValue, height: f32) -> impl IntoElement {
    let uri = move || draft.photo.get();
    let wide = [-400.0, 0.0, 1200.0];
    view()
        .w_full()
        .h(px(height))
        .overflow_hidden()
        .bg(|| crate::ui::theme::active().photo_well)
        .child(
            view()
                .absolute()
                .inset_0()
                .bind_translate_y(&scroll.interpolate(&wide, &[0.0, 0.0, 540.0]))
                .when(!reduce_motion(), |v| {
                    v.bind_scale(&scroll.interpolate(&wide, &[1.6, 1.0, 1.0]))
                })
                .child(
                    when(
                        move || uri().is_some(),
                        move || {
                            image(move || uri().unwrap_or_else(|| "".into()))
                                .object_fit(ResizeMode::Cover)
                                .absolute()
                                .inset_0()
                                .label(|| s().photo_label)
                        },
                    )
                    .otherwise(|| {
                        view()
                            .absolute()
                            .inset_0()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(spinner(24.0, color::muted()))
                            .child(
                                text(|| s().preparing_photo)
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                    }),
                ),
        )
        // Keeps the status bar and the back button legible on any photo.
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(140.0))
                .bg_linear_to_b()
                .gradient_from(color::media_scrim().opacity(0.45))
                .gradient_to(color::media_scrim().opacity(0.0))
                .pointer_events(PointerEvents::None),
        )
}
