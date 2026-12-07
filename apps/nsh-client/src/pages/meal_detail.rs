//! Saved meals use the same read-first detail sheet as ledger entries.
//! Only the Edit action opens the meal editor.

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    data::{clock, favorites, finance, meals, photos},
    domain::{format, meal::Meal},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    pages::{
        detail_kit,
        today::{meal_title, slot_name},
    },
    ui::{
        Icon, Type, Typo, color,
        figures::macro_ribbon,
        icon,
        sheet::{record_task_sheet, retained, sheet_close},
        surface::{hairline, row_button},
        toast::show_toast,
    },
};

#[derive(Clone, Default, PartialEq)]
struct Active(Option<String>);

pub(crate) fn open(id: String) {
    global::<Active>().set(Active(Some(id)));
}

#[cfg(feature = "extensions")]
pub(crate) fn overlay_open() -> bool {
    global::<Active>().with(|active| active.0.is_some())
}

pub(crate) fn host() -> impl IntoElement {
    let active = global::<Active>();
    retained(
        move || active.get().0,
        move |id| {
            let Some(meal) = meals::get(&id) else {
                active.set(Active(None));
                return view().into_element();
            };
            let close = move || active.set(Active(None));
            let header = view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    text(|| copy("Meal", "餐食"))
                        .typo(Type::Title)
                        .text_color(color::INK)
                        .flex_1()
                        .role(AccessibilityRole::Header),
                )
                .child(sheet_close(|| s().close.into(), close));
            record_task_sheet(
                move || active.with(|a| a.0.is_some()),
                close,
                || false,
                header,
                body(meal.clone(), close, active),
                actions(meal.id, close),
            )
            .into_element()
        },
    )
}

fn body(meal: Meal, close: impl Fn() + Copy + 'static, active: Signal<Active>) -> impl IntoElement {
    let photo = meal.photo.clone();
    if let Some(name) = &photo {
        spawn(photos::load(vec![name.clone()]));
    }
    let id = meal.id.clone();
    let liked = stored(id.clone());
    let total = meal.total();
    let source = if let Some(origin) = &meal.extension_origin {
        format!(
            "{} · {} v{}",
            copy("Extension", "扩展"),
            origin.id,
            origin.version
        )
    } else if let Some(model) = &meal.model {
        format!("{} · {model}", copy("AI recognition", "AI 识别"))
    } else {
        copy("Manual record", "手动记录").to_owned()
    };
    let at = clock::zoned(meal.logged_at_ms);
    let time = i64::from(at.hour()) * 60 + i64::from(at.minute());
    let related = if at.date() == meal.day.0 {
        finance::transactions_snapshot()
            .iter()
            .filter(|t| {
                t.at.date() == meal.day.0
                    && (i64::from(t.at.hour()) * 60 + i64::from(t.at.minute()) - time).abs() <= 15
            })
            .cloned()
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    view()
        .gap_3()
        .child(photo.map(|name| {
            let visible = name.clone();
            when(move || photos::uri(&visible).is_some(), {
                move || {
                    image({
                        let name = name.clone();
                        move || photos::uri(&name).unwrap_or_default()
                    })
                    .h(px(156.0))
                    .w_full()
                    .rounded(px(18.0))
                    .object_fit(ResizeMode::Cover)
                    .label(|| s().photo_label)
                }
            })
        }))
        .child(detail_kit::identity(
            Icon::Utensils,
            meal_title(&meal),
            format!(
                "{} · {} {}",
                slot_name(s(), meal.slot),
                s().short_date(meal.day),
                clock::time_label(meal.logged_at_ms)
            ),
        ))
        .child(
            view()
                .flex_row()
                .items_baseline()
                .gap_2()
                .child(
                    text(format::kcal(total.kcal))
                        .typo(Type::Display)
                        .tabular_nums()
                        .text_color(color::INK),
                )
                .child(
                    text(|| s().kcal)
                        .typo(Type::Headline)
                        .text_color(color::MUTED),
                ),
        )
        .child(text(source).typo(Type::Subhead).text_color(color::MUTED))
        .child(
            view()
                .flex_row()
                .gap_3()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                .child(detail_kit::action(
                    Icon::Pencil,
                    || copy("Edit", "编辑").into(),
                    true,
                    move || {
                        close();
                        nav::push(Route::EditMeal(id.clone()));
                    },
                ))
                .child(dynamic(move || {
                    let saved = liked.with(|id| favorites::of_meal(id)).is_some();
                    detail_kit::action(
                        if saved {
                            Icon::BookmarkFilled
                        } else {
                            Icon::Bookmark
                        },
                        move || {
                            if saved {
                                s().remove_favorite.into()
                            } else {
                                s().save_favorite.into()
                            }
                        },
                        false,
                        move || {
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
                        },
                    )
                    .into_element()
                })),
        )
        .child(detail_kit::group(
            copy("Nutrition", "营养构成"),
            view().py_3().child(macro_ribbon(
                [|| s().protein, || s().carbs, || s().fat],
                move || total,
                || true,
            )),
        ))
        .child(detail_kit::facts(
            copy("Foods", "食物"),
            meal.foods
                .iter()
                .map(|f| {
                    (
                        f.name.clone(),
                        format!(
                            "{} g · {} {}",
                            format::kcal(f.grams),
                            format::kcal(f.amount().kcal),
                            s().kcal
                        ),
                    )
                })
                .collect(),
        ))
        .children(record_extensions(meal.id.clone(), active))
        .child((!related.is_empty()).then(|| {
            detail_kit::group(
                copy("Around the same time", "同一时间"),
                view().children(related.into_iter().enumerate().map(|(index, t)| {
                    let title = crate::pages::finance::transaction_title(&t);
                    let value = t
                        .own_postings()
                        .next()
                        .map(|p| crate::ui::currency::signed(p.amount, p.account.currency()))
                        .unwrap_or_default();
                    view().child((index > 0).then(|| hairline(0.0))).child(
                        row_button(move || {
                            close();
                            crate::pages::finance::open_record(t.id.clone());
                        })
                        .px_0()
                        .min_h(px(52.0))
                        .gap_2()
                        .child(
                            text(title)
                                .typo(Type::Subhead)
                                .text_color(color::BODY)
                                .flex_1(),
                        )
                        .child(
                            text(value)
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::INK),
                        )
                        .child(icon(
                            Icon::ChevronRight,
                            14.0,
                            color::MUTED,
                        )),
                    )
                })),
            )
        }))
}

fn record_extensions(id: String, active: Signal<Active>) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::extension_surfaces::record_slot(
        navi_extensions::Scope::Meal { id: id.clone() },
        move || {
            active.try_get().is_some_and(|a| a.0.as_ref() == Some(&id)) && meals::get(&id).is_some()
        },
    ));
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (id, active);
        None
    }
}

fn actions(id: String, close: impl Fn() + Copy + 'static) -> impl IntoElement {
    view()
        .gap_1()
        .child(hairline(0.0))
        .child(detail_kit::delete_action(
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
        ))
        .child(
            text(|| copy("You can undo deletion.", "删除后可撤销。"))
                .typo(Type::Caption)
                .text_color(color::MUTED)
                .text_center(),
        )
}

fn offer_undo(removed: Meal) {
    show_toast(
        s().meal_deleted,
        Some((
            s().undo.into(),
            Rc::new(move || {
                if meals::get(&removed.id).is_some() {
                    show_toast(s().error_transaction_undo_changed, None);
                    return;
                }
                crate::ui::feedback::undo_write(Rc::new({
                    let meal = removed.clone();
                    move || meals::restore(meal.clone())
                }));
            }),
        )),
    );
}

#[cfg(feature = "extensions")]
pub(crate) fn request_delete(meal: Meal) {
    crate::pages::record_actions::confirm_delete(async move {
        let summary = format!(
            "{} · {} · {}",
            meal_title(&meal),
            s().long_date(meal.day),
            clock::time_label(meal.logged_at_ms)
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
