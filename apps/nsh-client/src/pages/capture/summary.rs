//! Readable record previews. No inputs until the owner chooses a correction.
use crate::{
    data::{finance, weights},
    domain::{
        capture::{Draft, Record, Status},
        format,
    },
    i18n::s,
    ui::{Icon, Lift, Type, Typo, color, icon, theme::shadow},
};
use navi_finance::{
    account::Account,
    journal::{Entry, Source},
    recognition::{Kind, Missing},
};
use nsh_core::prelude::*;

pub fn saved_message(draft: &Draft) -> String {
    let [record] = draft.records.as_slice() else {
        return s().capture_saved_count(draft.records.len());
    };
    let (_, label, value) = super::details::headline(record);
    s().capture_saved_detail(label, &value)
}

pub(in crate::pages) fn record_brief(records: &[Record]) -> String {
    records
        .iter()
        .take(2)
        .map(|record| {
            let (_, kind, amount) = super::details::headline(record);
            let name = match record {
                Record::Money { draft, .. } if !draft.payee.is_empty() => draft.payee.clone(),
                _ => kind.to_owned(),
            };
            format!(
                "{name} · {amount} · {}",
                s().short_date(super::details::day(record))
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The latest edit is briefly marked when its draft card comes back into view.
#[derive(Clone, Copy)]
struct Revisions(Signal<Vec<usize>>);

#[derive(Clone, Copy)]
struct Figures {
    draft: Signal<Draft>,
    shown: Stored<Vec<String>>,
}

pub(super) fn track_revisions(draft: Signal<Draft>) {
    let initial = draft.with_untracked(|d| {
        d.records
            .iter()
            .map(|r| super::details::headline(r).2)
            .collect()
    });
    provide_context(Figures {
        draft,
        shown: stored(initial),
    });
    let records = computed(move || draft.with(|d| d.records.clone()));
    let previous = stored(records.get_untracked());
    let changed = signal(Vec::new());
    provide_context(Revisions(changed));
    effect(move || {
        let next = records.get();
        let marks = previous.with(|old| {
            if old.is_empty() {
                return Vec::new();
            }
            next.iter()
                .enumerate()
                .filter_map(|(i, r)| (old.get(i) != Some(r)).then_some(i))
                .collect()
        });
        previous.replace(next);
        let marked = !marks.is_empty();
        changed.set(marks);
        if marked {
            set_timeout(std::time::Duration::from_millis(1500), move || {
                changed.set(Vec::new())
            });
        }
    });
}

pub fn records(
    draft: &Draft,
    choosing: Signal<Option<super::accounts::Choice>>,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> AnyElement {
    let revisions = use_context::<Revisions>();
    if !draft.records.is_empty() {
        super::flight::first_card();
    }
    view()
        .gap_4()
        .children(draft.records.iter().enumerate().map(|(index, record)| {
            let editable = draft.status == Status::Ready && draft.pending_ask_user().is_none();
            crate::ui::surface::card()
                .element_ref(&super::flight::origin(index))
                .style_when(move || editable, |s| s.lift(&shadow::CONTACT))
                .border_color(move || {
                    if revisions.is_some_and(|r| r.0.with(|ids| ids.contains(&index))) {
                        color::ACCENT_INK.opacity(0.45)
                    } else {
                        color::LINE
                    }
                })
                .p_4()
                .gap_2()
                .child(record_view(draft, record, index, choosing, editable))
                .child(super::details::issue(draft, index))
                .child(
                    (editable && draft.records.len() > 1)
                        .then(|| remove_row(index, record, live, input, error)),
                )
                .child(
                    editable
                        .then(|| super::evidence::field_sources(draft, index, live, input, error)),
                )
        }))
        .into_element()
}

fn remove_row(
    index: usize,
    record: &Record,
    draft: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> AnyElement {
    use crate::i18n::catalog::copy;
    let expected = record.clone();
    let (_, kind, figure) = super::details::headline(record);
    let label = format!(
        "{} · {kind} · {figure}",
        copy("Remove from draft", "从草稿中移除")
    );
    nsh_base::button()
        .accessibility_label(Some(label.into()))
        .self_end()
        .flex_row()
        .items_center()
        .gap_1()
        .min_h(px(48.0))
        .px_2()
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .child(icon(Icon::Minus, 14.0, color::MUTED))
        .child(
            text(copy("Remove", "移除"))
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
        .on_press(move || {
            let mut next = draft.get_untracked();
            if next.status != Status::Ready
                || next.pending_ask_user().is_some()
                || next.records.len() < 2
                || next.records.get(index) != Some(&expected)
            {
                return;
            }
            let previous = next.clone();
            next.records.remove(index);
            if index < next.evidence.len() {
                next.evidence.remove(index);
            }
            next.correction = input.get_untracked();
            if let Err(cause) = crate::data::capture::put(next.clone()) {
                log::error!("capture: removing a draft row failed: {cause}");
                error.set(Some(s().error_transaction_storage.into()));
                return;
            }
            error.set(None);
            draft.set(next.clone());
            crate::ui::toast::show_toast(
                copy("Removed from draft", "已从草稿中移除"),
                Some((
                    s().undo.into(),
                    std::rc::Rc::new(move || {
                        if crate::data::capture::get(&next.id).as_ref() != Some(&next) {
                            crate::ui::toast::show_toast(
                                copy(
                                    "The draft changed. Your newer changes were kept.",
                                    "草稿已变更，已保留较新的修改。",
                                ),
                                None,
                            );
                            return;
                        }
                        let (expected, previous) = (next.clone(), previous.clone());
                        crate::ui::feedback::undo_write(std::rc::Rc::new(move || {
                            crate::data::capture::restore_edit(&expected, &previous)
                        }));
                    }),
                )),
            );
        })
        .into_element()
}

pub(super) fn line(label: impl IntoReactive<SharedString>, value: String, missing: bool) -> View {
    view()
        .flex_row()
        .gap_3()
        .items_start()
        .child(text(label).typo(Type::Subhead).text_color(color::MUTED))
        .child(
            text(value)
                .typo(Type::Body)
                .text_color(if missing { color::CAUTION } else { color::INK })
                .flex_1()
                .text_right(),
        )
}

fn account(account: &Option<Account>) -> String {
    match account {
        None => s().capture_unspecified.to_owned(),
        Some(a) if finance::archived_accounts().contains(a) => {
            s().capture_choose_account.to_owned()
        }
        Some(a) if finance::accounts_snapshot().contains(a) => {
            crate::pages::finance::selected_account_label(a)
        }
        Some(a) => format!("{} · {}", a.name(), s().capture_new_account),
    }
}

pub(super) fn account_line(
    label: &'static str,
    value: &Option<Account>,
    index: usize,
    destination: bool,
    choosing: Signal<Option<super::accounts::Choice>>,
    editable: bool,
) -> AnyElement {
    if !editable {
        return line(label, account(value), value.is_none()).into_element();
    }
    let missing = value.is_none();
    let value = value
        .as_ref()
        .map(|_| account(value))
        .unwrap_or_else(|| s().capture_choose_account.into());
    choice_line(
        label,
        value,
        missing,
        choosing,
        super::accounts::Choice::Account { index, destination },
    )
}

/// A labelled value that opens its picker in the same sheet.
fn choice_line(
    label: &'static str,
    value: String,
    attention: bool,
    choosing: Signal<Option<super::accounts::Choice>>,
    choice: super::accounts::Choice,
) -> AnyElement {
    nsh_base::button()
        .on_press(move || {
            dismiss_keyboard();
            choosing.set(Some(choice));
        })
        .accessibility_label(Some(format!("{label}, {value}").into()))
        .flex_row()
        .gap_2()
        .items_center()
        .min_h(px(48.0))
        .rounded(px(8.0))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .child(text(label).typo(Type::Subhead).text_color(color::MUTED))
        .child(if attention {
            view()
                .flex_1()
                .flex_row()
                .justify_end()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded_full()
                        .bg(color::CAUTION_SOFT)
                        .child(
                            text(value)
                                .typo(Type::Subhead)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::CAUTION),
                        )
                        .child(icon(Icon::ChevronRight, 14.0, color::CAUTION)),
                )
                .into_element()
        } else {
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(value)
                        .typo(Type::Body)
                        .text_color(color::INK)
                        .flex_1()
                        .text_right(),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::MUTED))
                .into_element()
        })
        .into_element()
}

/// A record's main figure; editable, it is the control that edits it, with
/// a pencil so the affordance is visible.
pub(super) fn edit_figure(
    figure: View,
    label: &'static str,
    index: usize,
    choosing: Signal<Option<super::accounts::Choice>>,
    editable: bool,
) -> AnyElement {
    // Fade and lift the actual figure only when its value first arrives or
    // changes. Returning from a picker or reopening a saved draft stays still.
    let changed = use_context::<Figures>().is_some_and(|figures| {
        let value = figures
            .draft
            .with_untracked(|d| d.records.get(index).map(|r| super::details::headline(r).2));
        value.is_some_and(|value| {
            figures.shown.with(|shown| {
                if shown.get(index) == Some(&value) {
                    return false;
                }
                if shown.len() <= index {
                    shown.resize(index + 1, String::new());
                }
                shown[index] = value;
                true
            })
        })
    });
    let figure = if changed && !reduce_motion() {
        let reveal = animated_value(0.0);
        reveal.timing(1.0, crate::ui::motion::FAST, Easing::EaseOut);
        figure
            .bind_opacity(&reveal)
            .bind_translate_y(&reveal.interpolate(&[0.0, 1.0], &[4.0, 0.0]))
    } else {
        figure
    };
    // A correction shows the value it replaced beside the new one.
    let was = use_context::<Figures>().and_then(|figures| {
        figures.draft.with_untracked(|d| {
            let current = d.records.get(index)?;
            let old = crate::data::capture::previous(&d.id, index)?;
            if std::mem::discriminant(&old) != std::mem::discriminant(current) {
                return None;
            }
            let (before, now) = (
                super::details::headline(&old).2,
                super::details::headline(current).2,
            );
            (before != now).then_some(before)
        })
    });
    let was = was.map(|before| {
        text(format!(
            "{} {before}",
            crate::i18n::catalog::copy("Was", "原为")
        ))
        .typo(Type::Caption)
        .tabular_nums()
        .text_color(color::MUTED)
    });
    if !editable {
        return view().child(figure).child(was).into_element();
    }
    let control = nsh_base::button()
        .on_press(move || {
            dismiss_keyboard();
            choosing.set(Some(super::accounts::Choice::Value(index)));
        })
        .accessibility_label(Some(label.into()))
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(48.0))
        .rounded(px(8.0))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .child(figure.flex_1().min_w(px(0.0)))
        .child(icon(Icon::Pencil, 18.0, color::MUTED));
    view().child(control).child(was).into_element()
}

fn record_view(
    batch: &Draft,
    record: &Record,
    index: usize,
    choosing: Signal<Option<super::accounts::Choice>>,
    editable: bool,
) -> AnyElement {
    match record {
        Record::Money { day, draft } => {
            let title = match draft.kind {
                Kind::Expense => s().spending,
                Kind::Income => s().income,
                Kind::Transfer => s().transfer,
            };
            let missing = draft
                .transaction(
                    Entry {
                        id: "preview".into(),
                        at: day.0.at(12, 0, 0, 0),
                        payee: String::new(),
                        note: String::new(),
                        source: Source::Manual,
                    },
                    day.0,
                )
                .err();
            view()
                .gap_3()
                .child(edit_figure(
                    view()
                        .flex_row()
                        .items_baseline()
                        .gap_3()
                        .child(
                            text(title)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .flex_1(),
                        )
                        .child(
                            text(
                                draft
                                    .amount
                                    .as_ref()
                                    .map(|a| amount_text(&draft.currency, a))
                                    .unwrap_or_else(|| "—".into()),
                            )
                            .typo(Type::Lead)
                            .tabular_nums()
                            .text_color(color::INK),
                        ),
                    s().capture_edit_amount,
                    index,
                    choosing,
                    editable,
                ))
                .child(line(|| s().transaction_date, s().long_date(*day), false))
                .child(account_line(
                    if draft.kind == Kind::Transfer {
                        s().from_account
                    } else {
                        s().own_account
                    },
                    &draft.account,
                    index,
                    false,
                    choosing,
                    editable,
                ))
                .child(if draft.kind == Kind::Transfer {
                    account_line(
                        s().to_account,
                        &draft.other_account,
                        index,
                        true,
                        choosing,
                        editable,
                    )
                    .into_element()
                } else if editable {
                    choice_line(
                        s().category,
                        draft
                            .category
                            .as_ref()
                            .map(super::super::finance::category_label)
                            .unwrap_or_else(|| s().capture_choose_category.into()),
                        draft.category.is_none(),
                        choosing,
                        super::accounts::Choice::Category(index),
                    )
                } else {
                    line(
                        s().category,
                        draft
                            .category
                            .as_ref()
                            .map(super::super::finance::category_label)
                            .unwrap_or_else(|| s().category.into()),
                        draft.category.is_none(),
                    )
                    .into_element()
                })
                .child(
                    (!draft.payee.is_empty())
                        .then(|| line(s().capture_payee, draft.payee.clone(), false)),
                )
                .child((!draft.note.is_empty()).then(|| {
                    text(draft.note.clone())
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                }))
                .child(missing.map(|missing| {
                    text(match missing {
                        Missing::Invalid => s().error_transaction,
                        Missing::Amount => s().capture_need_amount,
                        Missing::Account => s().capture_need_account,
                        Missing::Category => s().capture_need_category,
                        Missing::OtherAccount => s().capture_need_destination,
                    })
                    .typo(Type::Body)
                    .text_color(color::CAUTION)
                }))
                .into_element()
        }
        Record::Meal {
            day,
            slot,
            estimate,
            source_image,
        } => {
            let total = crate::domain::nutrition::total(&estimate.foods);
            view()
                .gap_3()
                .child(
                    text(estimate.title.clone().unwrap_or_else(|| s().meals.into()))
                        .typo(Type::Title)
                        .text_color(color::INK),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        s().long_date(*day),
                        super::super::today::slot_name(s(), *slot)
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::MUTED),
                )
                .child(source_image.number().and_then(|number| {
                    let photo = batch.meal_photo(*source_image).ok()??;
                    Some(
                        view()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .child(
                                image(move || crate::data::photos::uri(&photo).unwrap_or_default())
                                    .size(px(40.0))
                                    .object_fit(ResizeMode::Cover)
                                    .rounded(px(crate::ui::radius::BADGE)),
                            )
                            .child(
                                text(format!(
                                    "{} {number}",
                                    crate::i18n::catalog::copy("Photo", "照片")
                                ))
                                .typo(Type::Caption)
                                .text_color(color::MUTED),
                            ),
                    )
                }))
                .child(edit_figure(
                    view().child(
                        text(format!("{} {}", format::kcal(total.kcal), s().kcal))
                            .typo(Type::Lead)
                            .tabular_nums()
                            .text_color(color::INK),
                    ),
                    s().capture_edit_meal,
                    index,
                    choosing,
                    editable,
                ))
                .child((total.extra.is_some()).then(|| {
                    let extra = total.extra.unwrap_or_default();
                    let complete = estimate
                        .foods
                        .iter()
                        .all(|food| food.per_100g.extra.is_some());
                    text(s().extras_line(&extra, complete))
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::MUTED)
                }))
                .children(estimate.foods.iter().map(|food| {
                    line(
                        food.name.clone(),
                        format!(
                            "{} g · {} {}",
                            format::grams(food.grams),
                            format::kcal(food.amount().kcal),
                            s().kcal
                        ),
                        false,
                    )
                }))
                .child(
                    text(|| s().estimate_hint)
                        .typo(Type::Subhead)
                        .text_color(color::MUTED),
                )
                .into_element()
        }
        Record::Weight { day, kg } => view()
            .gap_3()
            .child(
                text(|| s().weight)
                    .typo(Type::Headline)
                    .text_color(color::INK),
            )
            .child(edit_figure(
                view().child(
                    text(format!("{kg:.1} kg"))
                        .typo(Type::Lead)
                        .tabular_nums()
                        .text_color(color::INK),
                ),
                s().edit_weight,
                index,
                choosing,
                editable,
            ))
            .child(
                text(s().long_date(*day))
                    .typo(Type::Subhead)
                    .text_color(color::MUTED),
            )
            .child(weights::on(*day).map(|_| {
                text(|| s().capture_weight_replace)
                    .typo(Type::Subhead)
                    .text_color(color::CAUTION)
            }))
            .into_element(),
        _ => super::details::extended(batch, index, choosing, editable),
    }
}

/// Edits recognized values locally. Confirmation still owns every ledger/health write.
pub(super) fn edit_value(
    draft: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
    choosing: Signal<Option<super::accounts::Choice>>,
    index: usize,
) -> AnyElement {
    let Some(record) = draft.with_untracked(|d| d.records.get(index).cloned()) else {
        return view().into_element();
    };
    use crate::domain::meal::{Day, MealSlot};
    use navi_finance::{assets, holdings, money};
    let (label, field, current) = match &record {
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
        Record::Account { account, .. } => (
            crate::i18n::catalog::copy("Account name", "账户名称"),
            "name",
            account.name().to_owned(),
        ),
        Record::Budget { monthly, .. } => (
            crate::i18n::catalog::copy("Monthly budget", "每月预算"),
            "monthly",
            monthly.map(money::format).unwrap_or_default(),
        ),
    };
    let value = signal(current);
    // Secondary inline fields so owners can fix meal slot/grams or money payee/date locally.
    let extra_payee = signal(match &record {
        Record::Money { draft, .. } => draft.payee.clone(),
        _ => String::new(),
    });
    let extra_day = signal(match &record {
        Record::Money { day, .. } => day.0.to_string(),
        Record::Weight { day, .. } => day.0.to_string(),
        Record::Meal { day, .. } => day.0.to_string(),
        _ => String::new(),
    });
    let meal_slot = signal(match &record {
        Record::Meal { slot, .. } => *slot,
        _ => MealSlot::Lunch,
    });
    let meal_grams: Vec<(String, Signal<String>)> = match &record {
        Record::Meal { estimate, .. } => estimate
            .foods
            .iter()
            .map(|f| (f.name.clone(), signal(format::grams(f.grams))))
            .collect(),
        _ => Vec::new(),
    };
    let meal_gram_signals: Vec<Signal<String>> = meal_grams.iter().map(|(_, s)| *s).collect();
    let is_money = matches!(record, Record::Money { .. });
    let is_meal = matches!(record, Record::Meal { .. });
    let is_weight = matches!(record, Record::Weight { .. });
    let mut form = view().gap_4().child(crate::ui::field::field(
        label,
        crate::ui::field::text_input(value).label(label),
    ));
    if is_money {
        form = form
            .child(crate::ui::field::field(
                || s().transaction_payee,
                crate::ui::field::text_input(extra_payee).label(|| s().transaction_payee),
            ))
            .child(crate::ui::field::field(
                || s().transaction_date,
                crate::ui::field::text_input(extra_day)
                    .label(|| s().transaction_date)
                    .placeholder("YYYY-MM-DD"),
            ));
    }
    if is_weight {
        form = form.child(crate::ui::field::field(
            || s().transaction_date,
            crate::ui::field::text_input(extra_day)
                .label(|| s().transaction_date)
                .placeholder("YYYY-MM-DD"),
        ));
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
                        move || super::super::today::slot_name(s(), slot).into(),
                        move || meal_slot.get() == slot,
                        move || meal_slot.set(slot),
                    )
                }),
            ),
        );
        for (food_name, grams_sig) in meal_grams {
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
                            .text_color(color::INK)
                            .number_of_lines(1),
                    )
                    .child(
                        crate::ui::field::text_input(grams_sig)
                            .w(px(96.0))
                            .keyboard_type(nsh_core::element::KeyboardType::Decimal)
                            .placeholder("g"),
                    ),
            );
        }
        form = form.child(crate::ui::field::field(
            || s().transaction_date,
            crate::ui::field::text_input(extra_day)
                .label(|| s().transaction_date)
                .placeholder("YYYY-MM-DD"),
        ));
    }
    form.child(
        crate::ui::Btn::primary()
            .label(|| s().done.into())
            .on_press(move || {
                let mut next = draft.get_untracked();
                if next.status != Status::Ready || next.pending_ask_user().is_some() {
                    return;
                }
                let written = value.get_untracked();
                let written = written.trim();
                match next.records.get_mut(index) {
                    Some(Record::Money { day, draft, .. })
                        if navi_finance::money::parse(written, false).is_some_and(|n| n > 0) =>
                    {
                        draft.amount = Some(written.into());
                        let p = extra_payee.get_untracked();
                        draft.payee = p.trim().to_owned();
                        if let Ok(parsed_day) = extra_day
                            .get_untracked()
                            .trim()
                            .parse::<jiff::civil::Date>()
                        {
                            *day = Day(parsed_day);
                        }
                    }
                    Some(Record::Meal {
                        estimate,
                        slot,
                        day,
                        ..
                    }) => {
                        if !written.is_empty() {
                            estimate.title = Some(written.into());
                        }
                        *slot = meal_slot.get_untracked();
                        for (food, grams_sig) in
                            estimate.foods.iter_mut().zip(meal_gram_signals.iter())
                        {
                            let raw = grams_sig.get_untracked();
                            if let Ok(parsed) = raw.trim().parse::<f64>()
                                && parsed > 0.0
                                && parsed <= 10_000.0
                            {
                                food.grams = parsed;
                            }
                        }
                        if let Ok(parsed_day) = extra_day
                            .get_untracked()
                            .trim()
                            .parse::<jiff::civil::Date>()
                        {
                            *day = Day(parsed_day);
                        }
                    }
                    Some(Record::Weight { day, kg }) => match written
                        .parse()
                        .ok()
                        .filter(|v| crate::domain::weight::valid_kg(*v))
                    {
                        Some(v) => {
                            *kg = v;
                            if let Ok(parsed_day) = extra_day
                                .get_untracked()
                                .trim()
                                .parse::<jiff::civil::Date>()
                            {
                                *day = Day(parsed_day);
                            }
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
                        let Some(value) = money::parse(written, true)
                            .and_then(|v| assets::book_value(account, v))
                        else {
                            error.set(Some(s().error_transaction.into()));
                            return;
                        };
                        *actual = value;
                    }
                    Some(Record::Note { text, .. }) if crate::data::notes::valid(written) => {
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
                                .filter(|v| crate::domain::capture::valid_budget(*v))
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
                next.mark_owner_field(index, field);
                next.correction = input.get_untracked();
                if let Err(cause) = crate::data::capture::put(next.clone()) {
                    log::error!("capture: could not keep edited value: {cause}");
                    error.set(Some(s().error_transaction_storage.into()));
                    return;
                }
                dismiss_keyboard();
                error.set(None);
                draft.set(next);
                choosing.set(None);
            }),
    )
    .into_element()
}

pub(super) fn amount_text(currency: &str, amount: &str) -> String {
    use navi_finance::{currency::Currency, money};
    match (Currency::parse(currency), money::parse(amount, true)) {
        (Some(currency), Some(value)) => crate::ui::currency::format(value, currency),
        _ => format!("{currency} {amount}"),
    }
}

/// Live model snapshots never expose editable fields or confirmation actions.
pub(super) fn provisional(records: &[Record], seen: Stored<usize>) -> AnyElement {
    let before = seen.replace(records.len());
    if !records.is_empty() {
        super::flight::first_card();
    }
    view()
        .gap_2()
        .children(records.iter().enumerate().map(|(index, record)| {
            let (glyph, label, figure) = super::details::headline(record);
            let card = view()
                .flex_row()
                .gap_3()
                .items_center()
                .bg(color::SURFACE_2)
                .rounded(px(crate::ui::radius::WELL))
                .p_3()
                .child(icon(glyph, 18.0, color::ACCENT_INK))
                .child(text(label).typo(Type::Subhead).text_color(color::BODY))
                .child(
                    text(figure)
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::INK)
                        .flex_1()
                        .text_right()
                        .number_of_lines(2),
                );
            if index >= before {
                crate::ui::feedback::appear((index - before) as u32, card)
            } else {
                card
            }
        }))
        .into_element()
}
