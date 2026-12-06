//! Unified conversation drafts at the top of Records.
use nsh_core::prelude::*;

use crate::{
    data::capture,
    i18n::s,
    ui::{Icon, Lift, Type, Typo, color, icon, motion, radius, theme::shadow},
};

/// The drafts, newest first, with a heading when `heading` (Records).
pub fn drafts_section(heading: bool) -> impl IntoElement {
    when(
        || !capture::all().is_empty(),
        move || {
            view()
                .gap(px(10.0))
                .child(heading.then(|| {
                    view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .child(
                            text(|| s().to_confirm)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            text(|| capture::all().len().to_string())
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::MUTED),
                        )
                }))
                .child(dynamic(move || {
                    let drafts = capture::all();
                    untracked(move || {
                        view().gap_2().children(drafts.into_iter().map(|draft| {
                            let status = draft.status;
                            let title = match status {
                                crate::domain::capture::Status::Analyzing => s().capture_reading,
                                crate::domain::capture::Status::Failed => s().capture_failed,
                                crate::domain::capture::Status::Editing => s().capture_prompt,
                                crate::domain::capture::Status::Ready => s().capture_review,
                            };
                            let detail = if draft.input.is_empty() {
                                s().capture_photo.to_owned()
                            } else {
                                draft.input.clone()
                            };
                            let hint = detail.clone();
                            let scale = animated_value(1.0);
                            let leading: AnyElement = match status {
                                crate::domain::capture::Status::Analyzing => {
                                    crate::ui::feedback::spinner(20.0, color::ACCENT_INK)
                                        .into_element()
                                }
                                crate::domain::capture::Status::Failed => {
                                    icon(Icon::Alert, 20.0, color::DANGER).into_element()
                                }
                                crate::domain::capture::Status::Ready => {
                                    icon(Icon::Check, 20.0, color::ACCENT_INK).into_element()
                                }
                                crate::domain::capture::Status::Editing => {
                                    icon(Icon::Pencil, 20.0, color::MUTED).into_element()
                                }
                            };
                            crate::ui::surface::row_button(move || {
                                if let Err(problem) =
                                    crate::data::assistant::open_capture_session(&draft.id)
                                {
                                    crate::ui::toast::show_toast(problem, None);
                                }
                            })
                            .on_press_down(move || {
                                if !reduce_motion() {
                                    scale.spring(motion::PRESS_SCALE_CARD, motion::PRESS);
                                }
                            })
                            .on_press_up(move || {
                                if reduce_motion() {
                                    scale.set(1.0);
                                } else {
                                    scale.spring(1.0, motion::PRESS);
                                }
                            })
                            .bind_scale(&scale)
                            .accessibility_label(move || Some(title.into()))
                            .accessibility_hint(move || Some(hint.clone().into()))
                            .rounded(px(radius::CARD))
                            .border_curve(BorderCurve::Continuous)
                            .bg(color::SURFACE)
                            .border(px(crate::ui::surface::HAIRLINE))
                            .border_color(if status == crate::domain::capture::Status::Failed {
                                color::DANGER.opacity(0.35)
                            } else {
                                color::LINE
                            })
                            .lift(&shadow::CONTACT)
                            .child(leading)
                            .child(
                                view()
                                    .gap_1()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(
                                        text(title)
                                            .typo(Type::Headline)
                                            .text_color(
                                                if status == crate::domain::capture::Status::Failed
                                                {
                                                    color::DANGER
                                                } else {
                                                    color::INK
                                                },
                                            )
                                            .number_of_lines(1),
                                    )
                                    .child(
                                        text(detail)
                                            .typo(Type::Subhead)
                                            .text_color(color::MUTED)
                                            .number_of_lines(1),
                                    ),
                            )
                            .child(icon(
                                Icon::ChevronRight,
                                15.0,
                                color::FAINT,
                            ))
                        }))
                    })
                }))
        },
    )
}
