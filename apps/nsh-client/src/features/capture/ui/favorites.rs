//! Favorites in the capture sheet: meals the owner eats often, as a row of
//! photo tiles. A tap logs one on the displayed day with Undo; the
//! logged meal is adjusted like any other, from Today. Edit shows a remove
//! mark on each tile (removing has Undo); nothing hides behind a long press.

use std::rc::Rc;

use nsh_base::button;
use nsh_core::prelude::*;

use crate::{
    features::health::{favorites, meals},
    i18n::{format, s},
    infrastructure::{clock, photos},
    shell::nav,
    ui::{Icon, Type, Typo, color, icon, motion, radius, space, theme::size, toast::show_toast},
};
use navi_health::{favorite::Favorite, meal::Day};

/// A tile's width and its photo's height.
const TILE: f32 = 132.0;
const PHOTO: f32 = 96.0;

/// The favorites section, while there are any; `close` closes the sheet.
fn favorites_row(
    day: impl Fn() -> Option<Day> + Copy + 'static,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let editing = signal(false);
    // Leaving with no favorites left ends editing.
    effect(move || {
        if !favorites::any() {
            untracked(|| editing.set(false));
        }
    });
    when(favorites::any, move || {
        view()
            .gap_3()
            .child(
                view()
                    .flex_row()
                    .items_baseline()
                    .justify_between()
                    .gap_3()
                    .px(px(2.0))
                    .child(
                        text(move || {
                            day().map_or_else(
                                || s().favorites.to_owned(),
                                |d| {
                                    format!(
                                        "{} · {}",
                                        s().favorites,
                                        s().axis_date(d, d.0.year() != clock::today().0.year())
                                    )
                                },
                            )
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .role(AccessibilityRole::Header),
                    )
                    .child(
                        button()
                            .on_press(move || editing.update(|e| *e = !*e))
                            .min_h(px(size::TOUCH))
                            .px(px(6.0))
                            .justify_center()
                            .child(
                                text(move || if editing.get() { s().done } else { s().edit })
                                    .typo(Type::Subhead)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::ink()),
                            ),
                    ),
            )
            .child(
                scroll()
                    .horizontal()
                    .scrollbar(false)
                    .test_id("favorites")
                    .mx(px(-space::GUTTER))
                    .child(
                        view()
                            .flex_row()
                            .gap(px(10.0))
                            .px(px(space::GUTTER))
                            .child(each(
                                favorites::all,
                                |favorite| favorite.id.clone(),
                                move |favorite, _| {
                                    dynamic(move || {
                                        let current = favorite.get();
                                        untracked(|| tile(current, day, close, editing))
                                    })
                                },
                            )),
                    ),
            )
    })
}

/// Shared quick-log sheet, whether opened from Today or the Agent composer.
pub(crate) fn sheet(
    open: Signal<bool>,
    day: impl Fn() -> Option<Day> + Copy + 'static,
) -> impl IntoElement {
    use crate::{i18n::catalog::copy, ui::Btn};
    crate::ui::sheet::bottom_sheet(
        move || open.get(),
        move || open.set(false),
        view()
            .relative()
            .min_h(px(160.0))
            .justify_between()
            .gap_3()
            .child(
                when(favorites::any, move || {
                    favorites_row(day, move || open.set(false))
                })
                .otherwise(|| {
                    text(copy(
                        "Save a meal as a favorite from its details, then log it again here.",
                        "在餐食详情中点「存为常吃」，下次就能在这里快速记录。",
                    ))
                    .typo(Type::Body)
                    .text_color(color::muted())
                }),
            )
            .child(
                Btn::ghost()
                    .label(|| s().close.into())
                    .on_press(move || open.set(false)),
            )
            .child(crate::ui::toast::toast_view(|| 52.0)),
    )
}

pub(crate) fn favorite_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    crate::ui::sheet::retained_after_close(
        move || open.get().then_some(()),
        move |_| sheet(open, || None).into_element(),
        closed,
    )
}

fn tile(
    favorite: Favorite,
    day: impl Fn() -> Option<Day> + Copy + 'static,
    close: impl Fn() + Copy + 'static,
    editing: Signal<bool>,
) -> impl IntoElement {
    let id = favorite.id.clone();
    let name = favorite.name();
    let kcal = format!("{} {}", format::kcal(favorite.total().kcal), s().kcal);
    let label = format!("{name}, {kcal}");
    let removing = format!("{}, {name}", s().remove_favorite);
    let scale = animated_value(1.0);
    button()
        .on_press_down(move || {
            if !reduce_motion() {
                scale.spring(motion::PRESS_SCALE_CARD, motion::PRESS);
            }
        })
        .on_press_up(move || {
            scale.spring(1.0, motion::PRESS);
        })
        .on_press(move || {
            if editing.get_untracked() {
                remove(&id);
            } else if log(&id, day()) {
                close();
            }
        })
        .accessibility_label(move || {
            Some(
                if editing.get() {
                    removing.clone()
                } else {
                    label.clone()
                }
                .into(),
            )
        })
        .bind_scale(&scale)
        .w(px(TILE))
        .gap(px(8.0))
        .child(
            view()
                .child(photo(crate::features::records::attachments::cover(
                    "favorite",
                    &favorite.id,
                )))
                .child(when(
                    move || editing.get(),
                    || {
                        view()
                            .absolute()
                            .top(px(6.0))
                            .right(px(6.0))
                            .size(px(26.0))
                            .rounded_full()
                            .items_center()
                            .justify_center()
                            .bg(color::action())
                            .child(icon(Icon::Minus, 14.0, color::on_action()))
                    },
                )),
        )
        .child(
            view()
                .px(px(2.0))
                .gap(px(1.0))
                .child(
                    text(name)
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::ink())
                        .number_of_lines(1),
                )
                .child(
                    text(kcal)
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::muted()),
                ),
        )
}

fn photo(name: Option<String>) -> impl IntoElement {
    let source = photos::resource(move || name.clone(), photos::MediaSize::Thumbnail);
    view()
        .w(px(TILE))
        .h(px(PHOTO))
        .rounded(px(radius::WELL))
        .overflow_hidden()
        .bg(color::surface_2())
        .items_center()
        .justify_center()
        .child(
            when(
                move || source.with(Option::is_some),
                move || {
                    image(move || source.get().unwrap_or_else(|| "".into()))
                        .object_fit(ResizeMode::Cover)
                        .w(px(TILE))
                        .h(px(PHOTO))
                        .accessibility_elements_hidden(true)
                },
            )
            .otherwise(|| icon(Icon::Utensils, 28.0, color::faint())),
        )
}

fn log(id: &str, day: Option<Day>) -> bool {
    let meal = match favorites::log(id, day.unwrap_or_else(clock::today)) {
        Ok(Some(meal)) => meal,
        Ok(None) => return false,
        Err(error) => {
            crate::ui::feedback::storage_error(error);
            return false;
        }
    };
    crate::ui::haptics::outcome(true);
    let name = favorites::get(id)
        .map(|favorite| favorite.name())
        .unwrap_or_default();
    let logged = meal.id.clone();
    let message = if let Some(day) = day {
        format!(
            "{} · {}",
            s().logged(&name),
            s().axis_date(day, day.0.year() != clock::today().0.year())
        )
    } else {
        nav::select(nav::Tab::Today);
        s().logged(&name)
    };
    show_toast(
        message,
        Some((
            s().undo.into(),
            Rc::new(move || {
                crate::ui::feedback::undo_write(Rc::new({
                    let logged = logged.clone();
                    move || meals::remove(&logged).map(|_| ())
                }));
            }),
        )),
    );
    true
}

/// Removes the favorite `id`, with Undo.
fn remove(id: &str) {
    let removed = match favorites::remove(id) {
        Ok(Some(removed)) => removed,
        Ok(None) => return,
        Err(error) => {
            crate::ui::feedback::storage_error(error);
            return;
        }
    };
    crate::ui::haptics::impact();
    show_toast(
        s().favorite_removed,
        Some((
            s().undo.into(),
            Rc::new(move || {
                crate::ui::feedback::undo_write(Rc::new({
                    let favorite = removed.clone();
                    move || favorites::restore(favorite.clone())
                }))
            }),
        )),
    );
}
