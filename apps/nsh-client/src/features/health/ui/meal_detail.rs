//! Saved meals use the same read-first detail sheet as ledger entries.
//! Only the Edit action opens the meal editor.

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    features::health::{
        favorites, meals,
        ui::today::{meal_title, slot_name},
    },
    i18n::{catalog::copy, format, s},
    infrastructure::clock,
    shell::{
        components::detail_kit,
        nav::Route,
        presentation,
        presentation::{Detail, DetailKind, Link},
    },
    ui::{
        Icon, Type, Typo, color,
        figures::macro_ribbon,
        sheet::{SheetMode, retained_after_close, task_sheet, track_record_scroll},
        toast::show_toast,
    },
};
use navi_health::meal::Meal;

#[derive(Clone, Default, PartialEq)]
struct Active(Option<String>);

pub(crate) fn open(id: String) {
    global::<Active>().set(Active(Some(id)));
}

pub(crate) fn overlay_open() -> bool {
    global::<Active>().with(|active| active.0.is_some())
}

pub(crate) fn host() -> impl IntoElement {
    let active = global::<Active>();
    retained_after_close(
        move || active.get().0,
        move |id| {
            let Some(meal) = meals::get(&id) else {
                active.set(Active(None));
                return view().into_element();
            };
            let close = move || active.set(Active(None));
            let tools = crate::features::records::ui::detail::RecordTools::new("meal", id.clone())
                .with_dining(Detail::Meal(id.clone()), meal.day);
            let edited = id.clone();
            let name = meal_title(&meal);
            let when = format!(
                "{} · {} {}",
                slot_name(s(), meal.slot),
                s().short_date(meal.day),
                clock::occurrence_label(meal.occurrence, meal.logged_at_ms)
            );
            let header = tools.header(
                move || name.clone().into(),
                move || when.clone().into(),
                Some(
                    crate::ui::IconBtn::new(Icon::Pencil, || copy("Edit", "编辑").into()).on_press(
                        move || {
                            presentation::follow(
                                Detail::Meal(edited.clone()),
                                Link::Page(Route::EditMeal(edited.clone())),
                                close,
                            );
                        },
                    ),
                ),
                close,
            );
            track_record_scroll();
            task_sheet(
                move || active.with(|a| a.0.is_some()),
                move || tools.back(close),
                || SheetMode::Detail,
                header,
                tools.body(
                    body(meal, active),
                    move || {
                        view()
                            .gap_1()
                            .child(saved_calculation(&id))
                            .child(favorite_action(id.clone()))
                            .child(delete_section(id.clone(), close))
                    },
                    close,
                ),
                view(),
            )
            .into_element()
        },
        || presentation::detail_closed(DetailKind::Meal),
    )
}

// Keep receipt lookups off the sheet's entry transition.
fn saved_calculation(id: &str) -> Option<impl IntoElement> {
    let meal = meals::get(id)?;
    let basis = crate::features::assistant::conversation::saved_portion(&meal)?;
    let formula = crate::features::capture::ui::portion_formula(&basis);
    let grams = format::grams(meal.foods.iter().map(|f| f.grams).sum());
    Some(detail_kit::group(
        copy("Original portion calculation", "保存时的分量依据"),
        text(format!("{formula} = {grams} g"))
            .test_id("saved-portion")
            .typo(Type::Body)
            .tabular_nums()
            .text_color(color::ink()),
    ))
}

fn body(meal: Meal, active: Signal<Active>) -> impl IntoElement {
    let total = meal.total();
    let lens = crate::features::assistant::studio::Lens::object(
        "meal",
        format!("{} · {}", meal.day, meal_title(&meal)),
        meal.id.clone(),
    );
    let source = if let Some(origin) = &meal.extension_origin {
        Some(format!(
            "{} · {} v{}",
            copy("Extension", "扩展"),
            origin.id,
            origin.version
        ))
    } else {
        // A meal the owner typed needs no remark.
        meal.model
            .is_some()
            .then(|| copy("AI recognition", "AI 识别").to_owned())
    };
    view()
        .gap_3()
        .child(detail_kit::measurement(format::kcal(total.kcal), || {
            s().kcal
        }))
        .child(source.map(|source| text(source).typo(Type::Subhead).text_color(color::muted())))
        .child(detail_kit::group(
            copy("Nutrition", "营养构成"),
            macro_ribbon([|| s().protein, || s().carbs, || s().fat], move || total).py_1(),
        ))
        .child(detail_kit::facts(
            copy("Foods", "食物"),
            meal.foods
                .into_iter()
                .map(|f| {
                    let kcal = f.amount().kcal;
                    (
                        f.name,
                        format!(
                            "{} g · {} {}",
                            format::kcal(f.grams),
                            format::kcal(kcal),
                            s().kcal
                        ),
                    )
                })
                .collect(),
        ))
        .child(
            crate::ui::Btn::ghost()
                .icon(Icon::Conversation)
                .label(|| copy("Ask about this meal", "问问这餐").into())
                .on_press(move || {
                    active.set(Active(None));
                    if let Err(err) =
                        crate::features::assistant::ui::ask_context(String::new(), lens.clone())
                    {
                        show_toast(err, None);
                    }
                })
                .self_start()
                .px_0()
                .test_id("ask-meal"),
        )
        .child(record_extensions(meal.id.clone(), active))
}

fn record_extensions(id: String, active: Signal<Active>) -> AnyElement {
    crate::features::extensions::ui::extension_surfaces::record_slot(
        navi_extensions::Scope::Meal { id: id.clone() },
        move || {
            active.try_get().is_some_and(|a| a.0.as_ref() == Some(&id)) && meals::get(&id).is_some()
        },
    )
}

fn favorite_action(id: String) -> impl IntoElement {
    let liked = stored(id);
    dynamic(move || {
        let saved = liked.with(|id| favorites::of_meal(id)).is_some();
        crate::ui::Btn::ghost()
            .icon(if saved {
                Icon::BookmarkFilled
            } else {
                Icon::Bookmark
            })
            .label(move || {
                if saved {
                    s().remove_favorite.into()
                } else {
                    s().save_favorite.into()
                }
            })
            .on_press(move || {
                let Some(meal) = liked.with(|id| meals::get(id)) else {
                    return;
                };
                let result = if let Some(favorite) = favorites::of_meal(&meal.id) {
                    favorites::remove(&favorite.id).map(|_| s().favorite_removed)
                } else {
                    favorites::save_from(&meal).map(|_| s().favorite_saved)
                };
                match result {
                    Ok(message) => announce_for_accessibility(message.to_owned()),
                    Err(error) => crate::ui::feedback::storage_error(error),
                }
            })
            .justify_start()
            .px_1()
            .into_element()
    })
}

fn delete_section(id: String, close: impl Fn() + Copy + 'static) -> impl IntoElement {
    detail_kit::menu_delete(
        || s().delete_meal.into(),
        || false,
        move || match meals::remove(&id) {
            Ok(Some(removed)) => {
                close();
                offer_undo(removed);
            }
            Ok(None) => close(),
            Err(error) => crate::ui::feedback::storage_error(error),
        },
    )
}

fn offer_undo(removed: meals::RemovedMeal) {
    show_toast(
        s().meal_deleted,
        Some((
            s().undo.into(),
            Rc::new(move || {
                if meals::get(&removed.meal.id).is_some() {
                    show_toast(s().error_transaction_undo_changed, None);
                    return;
                }
                crate::ui::feedback::undo_write(Rc::new({
                    let meal = removed.clone();
                    move || meals::restore(&meal)
                }));
            }),
        )),
    );
}

pub(crate) fn request_delete(meal: Meal) {
    crate::shell::record_actions::confirm_delete(async move {
        let summary = format!(
            "{} · {} · {}",
            meal_title(&meal),
            s().long_date(meal.day),
            clock::occurrence_label(meal.occurrence, meal.logged_at_ms)
        );
        if crate::ui::confirm::destructive(s().delete_meal, summary, s().cancel, s().delete_meal)
            .await
        {
            match meals::remove_expected(&meal) {
                Ok(Some(removed)) => offer_undo(removed),
                Ok(None) => show_toast(s().error_transaction_missing, None),
                Err(error) => crate::ui::feedback::storage_error(error),
            }
        }
    });
}
