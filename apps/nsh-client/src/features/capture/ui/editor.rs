//! Inline corrections stay local until Done. Only confirming the resulting
//! card may write a record to the journal.
use crate::{
    features::capture::model::{Draft, Record, Status},
    i18n::{format, s},
    ui::{
        Btn, Type, Typo, color, date_picker,
        field::{balance_input, field, number_input, text_input, value_editor},
    },
};
use navi_finance::{assets, holdings, money};
use navi_health::{meal::MealSlot, nutrition::valid_grams};
use nsh_core::{element::KeyboardType, prelude::*};

use super::{
    accounts::{self, Choice},
    summary,
};

pub(super) fn day_conflict_error() -> String {
    crate::i18n::catalog::copy(
        "This would duplicate another entry in the draft. Choose another date or remove one entry.",
        "这个日期与草稿里的另一条记录重复，请更换日期或移除一条。",
    )
    .into()
}

pub(super) fn edit_value(
    draft: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
    choosing: Signal<Option<Choice>>,
    index: usize,
) -> AnyElement {
    let Some(record) = draft.with_untracked(|d| d.records.get(index).cloned()) else {
        return view().into_element();
    };
    let (label, key, current) = match &record {
        Record::Money { draft, .. } => (
            s().money_amount,
            "amount",
            draft.amount.clone().unwrap_or_default(),
        ),
        Record::Meal { estimate, .. } => (
            s().name,
            "title",
            estimate.title.clone().unwrap_or_default(),
        ),
        Record::Weight { kg, .. } => (s().weight, "weight_kg", kg.to_string()),
        Record::Trade {
            kind: holdings::Kind::Dividend,
            amount,
            ..
        } => (s().dividend_amount, "amount", money::format(*amount)),
        Record::Trade { quantity, .. } => {
            (s().quantity, "quantity", holdings::format_units(*quantity))
        }
        Record::Balance {
            actual, account, ..
        } => (
            s().actual_balance,
            "actual",
            money::format(assets::displayed(account, *actual)),
        ),
        Record::Price { price, .. } => (s().holding_price, "price", holdings::format_units(*price)),
        Record::Note { text, .. } => (s().review_note, "text", text.clone()),
        Record::Account { account, .. } => (s().account_name, "name", account.name().to_owned()),
        Record::Budget { monthly, .. } => (
            crate::i18n::catalog::copy("Monthly budget", "每月预算"),
            "monthly",
            monthly.map(money::format).unwrap_or_default(),
        ),
    };
    let value = signal(current.clone());
    // Secondary inline fields so owners can fix meal slot/grams or money payee/date locally.
    let extra_payee = signal(match &record {
        Record::Money { draft, .. } => draft.payee.clone(),
        _ => String::new(),
    });
    let original_day = record.day();
    let original_time = record
        .time()
        .map(|t| format!("{:02}:{:02}", t.hour(), t.minute()))
        .unwrap_or_default();
    let time_input = signal(original_time.clone());
    let extra_day = signal(original_day);
    let meal_slot = signal(match &record {
        Record::Meal { slot, .. } => *slot,
        _ => MealSlot::Lunch,
    });
    let meal_grams: Vec<(String, Signal<String>)> = match &record {
        Record::Meal { estimate, .. } => estimate
            .foods
            .iter()
            .map(|f| (f.name.clone(), signal(f.grams.to_string())))
            .collect(),
        _ => Vec::new(),
    };
    let meal_gram_signals: Vec<Signal<String>> = meal_grams.iter().map(|(_, s)| *s).collect();
    let is_money = matches!(record, Record::Money { .. });
    let is_meal = matches!(record, Record::Meal { .. });
    let is_weight = matches!(record, Record::Weight { .. });
    let staged = signal(draft.get_untracked());
    let nested = signal(None::<Choice>);
    let unit = match &record {
        Record::Money { draft, .. } => Some(draft.currency.clone()),
        Record::Trade {
            kind: holdings::Kind::Dividend,
            currency,
            ..
        }
        | Record::Price { currency, .. } => Some(currency.code().to_owned()),
        Record::Balance { account, .. } => Some(account.currency().code().to_owned()),
        Record::Budget { .. } => Some("CNY".to_owned()),
        Record::Weight { .. } => Some("kg".to_owned()),
        _ => None,
    };
    let control = match record {
        Record::Note { .. } | Record::Account { .. } | Record::Meal { .. } => text_input(value),
        Record::Balance { .. } => balance_input(value),
        _ => text_input(value)
            .keyboard_type(KeyboardType::Decimal)
            .tabular_nums(),
    }
    .label(label);
    let main = match unit {
        Some(unit) => value_editor(control, unit),
        None => view().child(control),
    };
    let main = if is_money {
        main.child(
            text(super::details::headline(&record).1)
                .typo(Type::Callout)
                .text_color(color::accent_ink()),
        )
    } else {
        field(label, main)
    };
    let mut form = view()
        .pt_2()
        .gap_2()
        .style_when(|| window().height.0 < 700.0, |s| s.gap_1())
        .child(main);
    if is_money {
        form = form
            .child(crate::ui::field::inline_text(extra_payee, || {
                s().transaction_payee
            }))
            .child(dynamic(move || {
                staged.with(|d| {
                    let Record::Money { draft, .. } = &d.records[index] else {
                        return view();
                    };
                    summary::money_fields(
                        draft,
                        index,
                        nested,
                        true,
                        &mut super::evidence::Sources::default(),
                    )
                })
            }));
    }
    if is_meal {
        form = form.child(
            view().flex_row().flex_wrap().gap_2().children(
                [
                    MealSlot::Breakfast,
                    MealSlot::Lunch,
                    MealSlot::Dinner,
                    MealSlot::Snack,
                ]
                .map(|slot| {
                    crate::ui::chip(
                        move || crate::features::health::ui::today::slot_name(s(), slot).into(),
                        move || meal_slot.get() == slot,
                        move || meal_slot.set(slot),
                    )
                }),
            ),
        );
        for (food_name, grams_sig) in meal_grams {
            let portion = format!("{food_name}, {}", s().amount_eaten);
            form = form.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        text(food_name)
                            .flex_1()
                            .min_w(px(0.0))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .number_of_lines(2),
                    )
                    .child(view().w(px(114.0)).child(number_input(
                        grams_sig,
                        || s().grams_unit,
                        portion,
                    ))),
            );
        }
    }
    if is_money || is_meal || is_weight {
        form = form.child(crate::ui::field::inline_text(time_input, || {
            crate::i18n::catalog::copy("Time · HH:MM", "时间 · HH:MM")
        }));
        let calendar = signal(false);
        let today = crate::infrastructure::clock::today();
        let picker = date_picker::Picker::new(Some(original_day), today);
        form = form
            .child(crate::ui::field::picker_row(
                || s().transaction_date,
                move || s().day_title(extra_day.get(), today),
                move || {
                    dismiss_keyboard();
                    picker.reset(Some(extra_day.get_untracked()), today);
                    calendar.set(true);
                },
            ))
            .child(date_picker::sheet(
                calendar,
                || s().transaction_date.into(),
                picker,
                date_picker::Limits {
                    no_future: is_meal || is_weight,
                    quick: true,
                    ..Default::default()
                },
                None,
                move |day| extra_day.set(day),
            ));
    }
    let done = Btn::tonal()
        .label(|| crate::i18n::catalog::copy("Done editing", "完成编辑").into())
        .on_press(move || {
            let mut next = staged.get_untracked();
            if next.status != Status::Ready || next.pending_ask_user().is_some() {
                return;
            }
            let written = value.get_untracked();
            let written = written.trim();
            let mut edited = Vec::new();
            let selected_day = extra_day.get_untracked();
            match next.records.get_mut(index) {
                Some(Record::Money { draft, .. })
                    if money::parse(written, false).is_some_and(|n| n > 0) =>
                {
                    draft.amount = Some(written.into());
                    let p = extra_payee.get_untracked();
                    if draft.payee != p.trim() {
                        draft.payee = p.trim().to_owned();
                        edited.push("payee");
                    }
                }
                Some(Record::Meal {
                    estimate,
                    slot,
                    portion,
                    ..
                }) => {
                    estimate.title = (!written.is_empty()).then(|| written.to_owned());
                    if *slot != meal_slot.get_untracked() {
                        *slot = meal_slot.get_untracked();
                        edited.push("slot");
                    }
                    let mut changed_grams = false;
                    for (food, grams_sig) in estimate.foods.iter_mut().zip(meal_gram_signals.iter())
                    {
                        let raw = grams_sig.get_untracked();
                        let Some(grams) = format::parse_number(&raw).filter(|g| valid_grams(*g))
                        else {
                            error.set(Some(format!("{} · {}", food.name, s().error_grams)));
                            return;
                        };
                        if food.grams != grams {
                            changed_grams = true;
                            food.confidence = None;
                            food.grams = grams;
                        }
                    }
                    if changed_grams {
                        *portion = None;
                        edited.push("grams");
                    }
                }
                Some(Record::Weight { kg, .. }) => match format::parse_number(written)
                    .filter(|v| navi_health::weight::records::valid_kg(*v))
                {
                    Some(v) => {
                        *kg = v;
                    }
                    None => {
                        error.set(Some(s().error_weight.into()));
                        return;
                    }
                },
                Some(Record::Trade {
                    kind: holdings::Kind::Dividend,
                    amount,
                    ..
                }) => {
                    let Some(value) = money::parse(written, false).filter(|v| *v > 0) else {
                        error.set(Some(s().error_transaction.into()));
                        return;
                    };
                    *amount = value;
                }
                Some(Record::Trade { quantity, .. }) => {
                    let Some(value) = holdings::parse_units(written).filter(|v| *v > 0) else {
                        error.set(Some(s().holding_error.into()));
                        return;
                    };
                    *quantity = value;
                }
                Some(Record::Price { price, .. }) => {
                    let Some(value) = holdings::parse_units(written) else {
                        error.set(Some(s().holding_error.into()));
                        return;
                    };
                    *price = value;
                }
                Some(Record::Balance {
                    actual, account, ..
                }) => {
                    let Some(value) =
                        money::parse(written, true).and_then(|v| assets::book_value(account, v))
                    else {
                        error.set(Some(s().error_transaction.into()));
                        return;
                    };
                    *actual = value;
                }
                Some(Record::Note { text, .. })
                    if crate::features::review::notes::valid(written) =>
                {
                    *text = written.into()
                }
                Some(Record::Account { account, .. }) => {
                    let Ok(renamed) = navi_finance::account::Account::new_in(
                        account.kind(),
                        written,
                        account.currency(),
                    ) else {
                        error.set(Some(s().error_name.into()));
                        return;
                    };
                    *account = renamed;
                }
                Some(Record::Budget { monthly, .. }) => {
                    if written.trim().is_empty() {
                        *monthly = None;
                    } else {
                        let Some(value) = money::parse(written, false)
                            .filter(|v| navi_finance::repository::valid_budget(*v))
                        else {
                            error.set(Some(s().error_transaction.into()));
                            return;
                        };
                        *monthly = Some(value);
                    }
                }
                Some(Record::Money { .. }) => {
                    error.set(Some(s().capture_need_amount.into()));
                    return;
                }
                _ => {
                    error.set(Some(s().error_name.into()));
                    return;
                }
            }
            let raw = time_input.get_untracked();
            if raw != original_time {
                let value = if raw.trim().is_empty() {
                    None
                } else if let Some(time) = crate::features::capture::model::parse_time(raw.trim()) {
                    Some(time)
                } else {
                    error.set(Some(
                        crate::i18n::catalog::copy("Enter time as HH:MM.", "请按 HH:MM 填写时间。")
                            .into(),
                    ));
                    return;
                };
                match &mut next.records[index] {
                    Record::Meal { time, .. } | Record::Weight { time, .. } => *time = value,
                    Record::Money { draft, .. } => draft.time = value,
                    _ => return,
                }
                edited.push("time");
            }
            let date_changed = selected_day != original_day;
            if date_changed && !next.choose_day(index, selected_day) {
                error.set(Some(day_conflict_error()));
                return;
            }
            if written != current {
                edited.push(key);
            }
            // Inspecting a field and tapping Done must not replace its source.
            if date_changed || !edited.is_empty() || next != draft.get_untracked() {
                for field in edited {
                    next.mark_owner_field(index, field);
                }
                next.correction = input.get_untracked();
                if let Err(cause) = crate::features::capture::workflow::put(next.clone()) {
                    log::error!("capture: could not keep edited value: {cause}");
                    error.set(Some(s().error_transaction_storage.into()));
                    return;
                }
                draft.set(next);
            }
            dismiss_keyboard();
            error.set(None);
            choosing.set(None);
        });
    let form = form.child(
        view()
            .flex_row()
            .gap_2()
            .style_when(|| window().width.0 / font_scale() < 310.0, |s| s.flex_col())
            .child(
                Btn::ghost()
                    .label(|| s().cancel.into())
                    .on_press(move || {
                        dismiss_keyboard();
                        error.set(None);
                        choosing.set(None);
                    })
                    .px_2(),
            )
            .child(done.flex_grow(1.0)),
    );
    let select = move |next| {
        staged.set(next);
        nested.set(None);
    };
    view()
        .child(form.style_when(move || nested.get().is_some(), |s| s.hidden()))
        .child(dynamic(move || {
            let choice = nested.get();
            let Some(choice) = choice else {
                return view();
            };
            let list = untracked(move || match choice {
                Choice::Account { index, destination } => {
                    accounts::picker(staged, select, index, destination).into_element()
                }
                Choice::Category(index) => {
                    accounts::category_picker(staged, select, index).into_element()
                }
                Choice::Value(_) => {
                    unreachable!("a value editor can only open an account or category")
                }
            });
            view()
                .child(
                    Btn::ghost()
                        .icon(crate::ui::Icon::ChevronLeft)
                        .label(|| s().back.into())
                        .on_press(move || {
                            dismiss_keyboard();
                            nested.set(None);
                        }),
                )
                .child(list)
        }))
        .into_element()
}
