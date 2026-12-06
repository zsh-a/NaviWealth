//! Correcting an already saved meal.

mod day;
mod draft;
pub(crate) mod failure;
mod food_editor;
mod foods;
mod photo;

pub use failure::failure_copy;

use std::time::Duration;

use nsh_base::{alert_dialog, nav_page};
use nsh_core::{
    element::{AnimatedValue, NavPage},
    prelude::*,
};

use self::{
    day::{day_chip, day_sheet},
    draft::{Draft, Editing},
};
use super::{
    parts::{bottom_bar, bottom_clearance, status_bar},
    today::slot_name,
};
use crate::{
    data::{meals, photos},
    domain::{format, meal::MealSlot, nutrition::total},
    i18n::s,
    nav,
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, Variant, color, motion, radius,
        segmented::{Segment, segmented},
        sheet::bottom_sheet,
        space,
        theme::size,
    },
};

/// The saved meal `id`, to correct.
pub fn edit_meal_page(id: &str) -> NavPage {
    let draft = match untracked(|| meals::get(id)) {
        Some(meal) => Draft::editing_meal(&meal),
        None => return missing_page(|| s().edit_meal.into()),
    };
    show_kept_photo(draft);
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

/// Shows the draft's kept photo once it is loaded.
fn show_kept_photo(draft: Draft) {
    let Some(name) = draft.kept_photo() else {
        return;
    };
    spawn(photos::load(vec![name.clone()]));
    effect(move || {
        if let Some(uri) = photos::uri(&name)
            && draft.photo.with_untracked(Option::is_none)
        {
            draft.photo.set(Some(uri));
        }
    });
}

fn page(draft: Draft) -> NavPage {
    provide_context(draft);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if crate::preview::wants_editor() {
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
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(
                    scroll()
                        .flex_1()
                        .scroll_value(&scroll_y)
                        .on_scroll(move |event: &ScrollEvent| {
                            let past = event.offset.y.0 > untracked(edge);
                            if past != past_photo.get_untracked() {
                                past_photo.set(past);
                            }
                        })
                        .child(
                            view()
                                .child(
                                    when(immersive, move || photo::photo_header(draft, scroll_y))
                                        .otherwise(|| {
                                            view().h(move || px(safe_area().top.0 + BAR))
                                        }),
                                )
                                .child(content(draft, immersive)),
                        ),
                )
                .child(chrome(frost, past_photo, immersive, back))
                .child(bottom_bar(
                    Btn::primary()
                        .size(Size::Large)
                        .icon(Icon::Check)
                        .label(move || save_label(draft))
                        .disabled(move || !draft.can_save())
                        .on_press(move || draft.save()),
                ))
                .child(bottom_sheet(
                    move || draft.choosing_day.get(),
                    move || draft.choosing_day.set(false),
                    day_sheet(draft),
                ))
                .child(food_editor::food_editor_sheet(draft)),
        )
}

/// The panel under the photo (rising over its bottom edge), or the page's
/// content under the top bar when there is no photo.
fn content(draft: Draft, immersive: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .mt(move || px(if immersive() { -photo::OVERLAP } else { 0.0 }))
        .rounded_t(px(radius::SHEET))
        .bg(color::CANVAS)
        .px(px(space::GUTTER))
        .pt(move || px(if immersive() { 22.0 } else { 6.0 }))
        .pb(move || px(bottom_clearance()))
        .gap_5()
        .child(day_chip(draft))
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
    immersive: impl Fn() -> bool + Copy + 'static,
    back: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let over_photo = immersive();
        let on_media = over_photo && !past_photo.get();
        untracked(move || {
            let variant = if on_media {
                Variant::Glass
            } else {
                Variant::Ghost
            };
            let background = view()
                .absolute()
                .inset_0()
                .bg(color::CANVAS)
                .pointer_events(PointerEvents::None);
            let heading = text(title)
                .typo(Type::Headline)
                .text_color(color::INK)
                .number_of_lines(1)
                .text_center()
                .role(AccessibilityRole::Header)
                .flex_1();
            let (background, heading) = if over_photo {
                (
                    background
                        .bg(color::CANVAS.opacity(0.94))
                        .backdrop_blur(px(20.0))
                        .bind_opacity(&frost),
                    heading.bind_opacity(&frost),
                )
            } else {
                (background, heading)
            };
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

/// Save, with what the meal adds up to.
fn save_label(draft: Draft) -> SharedString {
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
