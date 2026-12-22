//! Correcting an already saved meal.

mod day;
mod draft;

mod food_editor;
mod foods;
mod photo;

use std::time::Duration;

use nsh_base::{alert_dialog, nav_page};
use nsh_core::{
    element::{AnimatedValue, NavPage},
    prelude::*,
};

use self::{
    day::{day_row, day_sheet},
    draft::{Draft, Editing},
};
use crate::{
    features::health::{meals, ui::today::slot_name},
    i18n::{format, s},
    shell::{components::parts::status_bar, nav},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, Variant, color, motion, radius,
        segmented::{Segment, segmented},
        space,
        theme::size,
    },
};
use navi_health::{meal::MealSlot, nutrition::total};

/// The saved meal `id`, to correct.
pub fn edit_meal_page(id: &str) -> NavPage {
    let draft = match untracked(|| meals::get(id)) {
        Some(meal) => Draft::editing_meal(&meal),
        None => return missing_page(|| s().edit_meal.into()),
    };
    page(draft)
}

fn missing_page(title: impl Fn() -> SharedString + 'static) -> NavPage {
    nav_page()
        .title(title)
        .status_bar(status_bar)
        .child(crate::ui::feedback::empty_state(Icon::Alert, || {
            s().error_transaction_missing.into()
        }))
}

fn page(draft: Draft) -> NavPage {
    provide_context(draft);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if crate::app::preview::wants_editor() {
        let opened = stored(false);
        effect(move || {
            let first = draft.foods.with(|foods| foods.first().map(|food| food.id));
            if let Some(id) = first
                && !opened.replace(true)
            {
                set_timeout(Duration::from_millis(500), move || {
                    draft.editing.set(Some(Editing::Food(id)));
                });
            }
        });
    }
    let back = move || request_back(draft);
    let scroll_y = animated_value(0.0);
    // Over the photo, the top bar frosts in once
    // the panel slides under it, and clears when the photo comes back: two
    // settled states, never one half-faded over the photo.
    let edge =
        move || photo::header_height(window().width.0) - photo::OVERLAP - (safe_area().top.0 + BAR);
    let immersive = move || draft.photo.with(Option::is_some);
    let past_photo = signal(false);
    let frost = animated_value(0.0);
    effect(move || {
        let to = if past_photo.get() { 1.0 } else { 0.0 };
        if untracked(reduce_motion) {
            frost.set(to);
        } else {
            frost.timing(to, motion::FAST, motion::SETTLE);
        }
    });
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(move || {
            if immersive() && !past_photo.get() {
                StatusBarSetting::from(StatusBarStyle::Light)
            } else {
                status_bar()
            }
        })
        .pop_on_back(move || !draft.has_unsaved_work())
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .child(when(
                    move || !immersive(),
                    move || crate::shell::components::parts::top_bar(|| title().into(), back, None),
                ))
                .child(
                    crate::ui::surface::form_scroll()
                        .flex_1()
                        .fading_edge_length(|| nsh_core::FadingEdge {
                            start: px(0.0),
                            end: px(24.0),
                        })
                        .scroll_value(&scroll_y)
                        .on_scroll(move |event: &ScrollEvent| {
                            let past = event.offset.y.0 > untracked(edge);
                            if past != past_photo.get_untracked() {
                                past_photo.set(past);
                            }
                        })
                        .child(
                            view()
                                .child(when(immersive, move || {
                                    photo::photo_header(draft, scroll_y)
                                }))
                                .child(content(draft, immersive)),
                        ),
                )
                .child(when(immersive, move || chrome(frost, past_photo, back)))
                .child(
                    view()
                        .flex_shrink_0()
                        .px(px(space::GUTTER))
                        .pt_2()
                        .pb_safe_area_plus(px(14.0))
                        .child(
                            Btn::primary()
                                .size(Size::Large)
                                .icon(Icon::Check)
                                .label(move || save_label(draft))
                                .disabled(move || !draft.can_save())
                                .on_save(move || draft.save()),
                        ),
                )
                .child(day_sheet(draft))
                .child(food_editor::food_editor_sheet(draft)),
        )
}

/// The panel under the photo (rising over its bottom edge), or the page's
/// content under the top bar when there is no photo.
fn content(draft: Draft, immersive: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .mt(move || px(if immersive() { -photo::OVERLAP } else { 0.0 }))
        // Over a photo the form is a sheet that reaches the footer; without
        // one it sits on the page like every other form.
        .style_when(immersive, |s| {
            crate::ui::material::dialog_finish(s.rounded_t(px(radius::SHEET))).min_h(px((window()
                .height
                .0
                - photo::header_height(window().width.0)
                + photo::OVERLAP)
                .max(0.0)))
        })
        .px(px(space::GUTTER))
        .pt(move || px(if immersive() { 22.0 } else { 6.0 }))
        .pb(px(24.0))
        .gap_3()
        .child(day_row(draft))
        .child(segmented(
            MealSlot::ALL
                .into_iter()
                .map(|slot| Segment::new(slot, move || slot_name(s(), slot).into()))
                .collect(),
            move || draft.slot.get(),
            move |slot| {
                draft.slot.set(slot);
                draft.dirty.set(true);
            },
        ))
        .child(foods::foods_section(draft))
}

/// The top bar's height under the status bar: its padding and buttons.
const BAR: f32 = 6.0 + size::TOUCH + 8.0;

/// Glass keeps the controls legible over a photo. On the canvas they use
/// the same ghost buttons as other pushed pages.
fn chrome(
    frost: AnimatedValue,
    past_photo: Signal<bool>,
    back: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let on_media = !past_photo.get();
        untracked(move || {
            let variant = if on_media {
                Variant::Glass
            } else {
                Variant::Ghost
            };
            let background = view()
                .absolute()
                .inset_0()
                .style_with(crate::ui::material::page_header_face)
                .pointer_events(PointerEvents::None)
                .bind_opacity(&frost);
            let heading = text(title)
                .typo(Type::Title)
                .text_color(color::ink())
                .role(AccessibilityRole::Header)
                .flex_1();
            let heading = heading.bind_opacity(&frost);
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .pt_safe_area_plus(px(6.0))
                .pb_2()
                .child(background)
                .child(
                    IconBtn::new(Icon::ChevronLeft, || s().back.into())
                        .variant(variant)
                        .on_press(back),
                )
                .child(heading)
                .child(view().size(px(size::TOUCH)))
        })
    })
}

/// Keep the primary action on one line. The foods section also shows the total.
fn save_label(draft: Draft) -> SharedString {
    if window().width.0 / font_scale() < 300.0 {
        return s().save_meal.into();
    }
    let kcal = draft.foods.with(|foods| total(foods).kcal);
    if kcal > 0.0 {
        format!("{} · {} {}", s().save_meal, format::kcal(kcal), s().kcal).into()
    } else {
        s().save_meal.into()
    }
}

fn title() -> &'static str {
    s().edit_meal
}

/// Back: straight away when nothing would be lost, else after asking.
fn request_back(draft: Draft) {
    if !untracked(|| draft.has_unsaved_work()) {
        nav::pop();
        return;
    }
    let answer = alert_dialog()
        .title(s().discard_title)
        .description(s().discard_body)
        .cancel("keep", s().keep_editing)
        .destructive("discard", s().discard)
        .show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|answer| answer.action.as_deref() == Some("discard"))
        {
            draft.dirty.set(false);
            nav::pop();
        }
    });
}
