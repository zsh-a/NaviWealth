//! Readable record previews. No inputs until the owner chooses a correction.
use super::evidence::{Sources, source_row};
use crate::features::capture::capture_evidence::FieldEvidence;
use crate::{
    features::{
        capture::model::{Draft, Record, Status},
        finance::ledger as finance,
        health::weights,
    },
    i18n::{format, s},
    ui::{Icon, Type, Typo, color, icon, surface::hairline},
};
use navi_finance::{
    account::Account,
    journal::{Entry, Source},
    recognition::{Kind, Missing},
};
use nsh_core::prelude::*;

/// Subtotal only homogeneous batches; mixed transfers, currencies and
/// incomplete amounts must not be presented as one spend figure.
pub(super) fn batch_total(records: &[Record]) -> Option<String> {
    use navi_finance::{currency::Currency, money};
    if records.len() < 2 {
        return None;
    }
    let Record::Money { draft: first, .. } = records.first()? else {
        return None;
    };
    if first.kind == Kind::Transfer {
        return None;
    }
    let currency = Currency::parse(&first.currency)?;
    let mut total = 0_i128;
    for record in records {
        let Record::Money { draft, .. } = record else {
            return None;
        };
        if draft.kind != first.kind || Currency::parse(&draft.currency) != Some(currency) {
            return None;
        }
        total += i128::from(money::parse(draft.amount.as_deref()?, false)?);
    }
    Some(crate::i18n::money_format::format_wide(total, currency))
}

pub(crate) fn record_brief(records: &[Record]) -> String {
    records
        .iter()
        .take(2)
        .map(|record| {
            let (_, kind, amount) = super::details::headline(record);
            let name = match record {
                Record::Money { draft, .. } if !draft.payee.is_empty() => draft.payee.clone(),
                _ => kind.to_owned(),
            };
            format!("{name} · {amount} · {}", s().short_date(record.day()))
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
    requested: Option<navi_health::meal::Day>,
) -> AnyElement {
    let revisions = use_context::<Revisions>();
    view()
        .gap_2()
        .children(draft.records.iter().enumerate().map(|(index, record)| {
            let editable = draft.status == Status::Ready && draft.pending_ask_user().is_none();
            let batch = draft.records.len() > 1;
            let mut sources = Sources::new(draft, index, live, input, error);
            let modified = move || revisions.is_some_and(|r| r.0.with(|ids| ids.contains(&index)));
            view().child((index > 0).then(|| hairline(0.0))).child(
                view()
                    .relative()
                    .gap_1()
                    .child((batch && editable).then(|| {
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(format!("{:02} / {:02}", index + 1, draft.records.len()))
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::muted()),
                            )
                            .child(remove_row(index, record, live, input, error))
                    }))
                    .child(
                        view()
                            .absolute()
                            .top(px(8.0))
                            .left(px(-9.0))
                            .w(px(2.0))
                            .h(px(32.0))
                            .rounded_full()
                            .pointer_events(PointerEvents::None)
                            .transition_colors()
                            .duration(crate::ui::motion::FAST)
                            .bg(move || {
                                if modified() {
                                    color::accent()
                                } else {
                                    AdaptiveColor::TRANSPARENT
                                }
                            }),
                    )
                    .child(record_view(
                        draft,
                        record,
                        index,
                        choosing,
                        editable,
                        &mut sources,
                    ))
                    .child(match record {
                        Record::Meal {
                            portion: Some(basis),
                            ..
                        } if editable => Some(portion_review(basis, index, live, input, error)),
                        _ => None,
                    })
                    .child(match record {
                        Record::Meal {
                            payment: Some(link),
                            day,
                            ..
                        } => Some(
                            payment_review(link, *day, index, editable, live, input, error)
                                .into_element(),
                        ),
                        Record::Meal {
                            day,
                            time,
                            payment: None,
                            ..
                        } if editable && !batch && draft.extension_origin.is_none() => {
                            payment_picker(*day, *time, live, input, error)
                        }
                        _ => None,
                    })
                    .child(if editable && draft.extension_origin.is_none() {
                        super::pricing::preview(record, index, live, input, error)
                    } else {
                        None
                    })
                    .child(photo_links(draft, index, editable, live, input, error))
                    .child(
                        draft
                            .conflicting_day(index, requested)
                            .filter(|_| editable)
                            .map(|selected| {
                                super::evidence::choose_day(
                                    selected,
                                    record.day(),
                                    index,
                                    live,
                                    error,
                                )
                            }),
                    )
                    .child(super::details::issue(draft, index))
                    .child(editable.then(|| super::evidence::field_sources(sources))),
            )
        }))
        .children(meal_progress(draft))
        .into_element()
}

/// A preview is not a booking. Sum every meal of a batch once per day, using
/// the very same confirmed-day reading as the goal page.
fn meal_progress(draft: &Draft) -> Vec<AnyElement> {
    use crate::{
        features::{
            goals,
            metrics::{Metric, Sample},
        },
        i18n::catalog::copy,
    };
    use navi_health::nutrition::{Nutrients, total};
    if draft.status != Status::Ready || draft.pending_ask_user().is_some() {
        return Vec::new();
    }
    let mut days = std::collections::BTreeMap::new();
    for record in &draft.records {
        if let Record::Meal { day, estimate, .. } = record {
            *days.entry(*day).or_insert(Nutrients::ZERO) += total(&estimate.foods);
        }
    }
    let Some((&first, _)) = days.first_key_value() else {
        return Vec::new();
    };
    let with_year = days.keys().any(|day| day.0.year() != first.0.year());
    let mut rows = Vec::new();
    for current in goals::all().unwrap_or_default() {
        let metric = current.plan.spec.metric;
        // Existing calorie feedback has its own place on Today.
        if !matches!(metric, Metric::Protein | Metric::Carbs | Metric::Fat) {
            continue;
        }
        let versions = if current.revision > 1 && current.effective.is_some_and(|d| first < d) {
            goals::history(&current.id).unwrap_or_default()
        } else {
            vec![current]
        };
        for (&day, &nutrients) in &days {
            let Some(g) = goals::daily_on(&versions, day) else {
                continue;
            };
            let p = &g.plan;
            let Some(extra) = metric.nutrient(nutrients) else {
                continue;
            };
            let Some(progress) = g.progress(day) else {
                continue;
            };
            let used = match progress.point.value {
                Some(Sample::Observed(n)) => n,
                None => 0.,
                _ => continue,
            };
            let unit = p.spec.unit();
            let Some(value) = Sample::Observed(used + extra).scaled(unit) else {
                continue;
            };
            let after = copy("After saving", "保存后");
            let prefix = if days.len() > 1 {
                format!("{after} · {}", s().axis_date(day, with_year))
            } else {
                after.into()
            };
            rows.push(
                text(format!(
                    "{prefix} · {} {} / {}",
                    p.label(),
                    unit.display(value),
                    p.target()
                ))
                .typo(Type::Callout)
                .tabular_nums()
                .text_color(color::accent_ink())
                .test_id("meal-goal-preview")
                .into_element(),
            );
        }
    }
    rows
}

fn photo_links(
    draft: &Draft,
    index: usize,
    editable: bool,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> Option<AnyElement> {
    let record = &draft.records[index];
    if !matches!(
        record,
        Record::Meal { .. } | Record::Money { .. } | Record::Weight { .. }
    ) {
        return None;
    }
    let sent = draft.sent_images();
    if sent.is_empty() {
        return None;
    }
    use crate::features::records::ui::gallery;
    if !editable {
        let files = draft.photos_for(record).ok()?;
        return (!files.is_empty()).then(|| gallery::preview(files, 84.).into_element());
    }
    let selected = stored(record.image_numbers().to_vec());
    let keys = stored(sent.clone());
    Some(
        gallery::choices(
            sent,
            move |i| selected.with(|v| v.contains(&((i + 1) as u8))),
            move |i| {
                let n = (i + 1) as u8;
                let mut next = live.get_untracked();
                if next.status != Status::Ready
                    || next.pending_ask_user().is_some()
                    || next.sent_images() != keys.get()
                {
                    return;
                }
                let Some(
                    Record::Meal { images, .. }
                    | Record::Money { images, .. }
                    | Record::Weight { images, .. },
                ) = next.records.get_mut(index)
                else {
                    return;
                };
                if images.contains(&n) {
                    images.retain(|v| *v != n);
                } else {
                    images.push(n);
                }
                next.correction = input.get_untracked();
                super::evidence::save_approval(next, live, error);
            },
        )
        .into_element(),
    )
}

pub(crate) fn portion_formula(basis: &crate::features::capture::model::PortionBasis) -> String {
    use crate::features::finance::ui::currency;
    let amount = |n| {
        basis.currency.map_or_else(
            || navi_finance::money::format(n),
            |unit| currency::format(n, unit),
        )
    };
    format!(
        "{} ÷ {} × {} g",
        amount(basis.amount),
        amount(basis.price),
        basis.basis_grams
    )
}

fn portion_review(
    basis: &crate::features::capture::model::PortionBasis,
    index: usize,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> AnyElement {
    use crate::{
        features::assistant,
        i18n::catalog::copy,
        shell::nav::{self, Route},
        ui::{Btn, Size, surface},
    };
    let expected = basis.clone();
    let open = signal(false);
    let calculation = portion_formula(basis);
    let revision = basis.memory_revision.clone();
    let body = view()
        .gap_1()
        .child(
            text(calculation)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::ink()),
        )
        .child(dynamic(move || {
            let id = revision.clone()?;
            let current = assistant::memories()
                .into_iter()
                .any(|m| m.receipt_id() == id);
            Some(if current {
                Btn::ghost()
                    .size(Size::Small)
                    .label(|| copy("Review pricing memory", "核对计价记忆").into())
                    .on_press(move || nav::push(Route::SavedMemories(Some(id.clone()))))
                    .self_start()
                    .into_element()
            } else {
                text(copy(
                    "Pricing memory changed. Check the portion.",
                    "计价记忆已变更，请核对分量。",
                ))
                .typo(Type::Subhead)
                .text_color(color::caution())
                .into_element()
            })
        }))
        .child(
            Btn::ghost()
                .size(Size::Small)
                .label(|| copy("Use original estimate", "恢复原始估算").into())
                .on_press(move || {
                    let mut next = live.get_untracked();
                    if next.status != Status::Ready || next.pending_ask_user().is_some() {
                        return;
                    }
                    let Some(record) = next.records.get_mut(index) else { return; };
                    if !matches!(record, Record::Meal {portion:Some(basis), ..} if **basis == expected)
                        || !record.restore_estimate() { return; }
                    next.mark_owner_field(index, "grams");
                    next.correction = input.get_untracked();
                    super::evidence::save_approval(next, live, error);
                })
                .self_start(),
        );
    surface::reveal(
        open,
        body,
        surface::disclosure(open, || copy("Portion calculation", "份量依据").into()),
    )
    .into_element()
}

/// A local fallback when a photo or the conversation didn't identify a payment.
/// Choosing edits only this single-meal draft; the save transaction rechecks the snapshot.
fn payment_picker(
    day: navi_health::meal::Day,
    at: Option<jiff::civil::Time>,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> Option<AnyElement> {
    use crate::{
        features::{
            dining,
            finance::ui::{currency, transactions::transaction_title},
        },
        i18n::catalog::copy,
        ui::surface,
    };
    let entries = finance::transactions_snapshot();
    let bills = dining::bills_in_window(day, day).ok()?;
    let available: Vec<_> = dining::payment_candidates(&entries, day, at)
        .into_iter()
        .filter(|t| !bills.contains_key(&t.id))
        .cloned()
        .collect();
    available.first()?;
    let open = signal(false);
    let limit = signal(6usize);
    let choices = dynamic(move || {
        let shown = limit.get();
        view()
            .children(available.iter().take(shown).map(|entry| {
                let expected = entry.clone();
                let (unit, paid) = entry.purchase().expect("purchase candidate");
                let title = transaction_title(entry);
                let label = if entry.time_unknown {
                    title
                } else {
                    format!("{:02}:{:02} · {title}", entry.at.hour(), entry.at.minute())
                };
                surface::row_button(move || {
                    let mut next = live.get_untracked();
                    if next.status != Status::Ready
                        || next.pending_ask_user().is_some()
                        || next.extension_origin.is_some()
                    {
                        return;
                    }
                    let [
                        Record::Meal {
                            day: current,
                            payment,
                            portion,
                            ..
                        },
                    ] = next.records.as_mut_slice()
                    else {
                        return;
                    };
                    if *current != day || payment.is_some() {
                        return;
                    }
                    let Some(link) = dining::PaymentProposal::prepare(&expected.id, 1, false)
                        .ok()
                        .filter(|p| p.entry == expected)
                    else {
                        error.set(Some(
                            copy(
                                "Payment changed. Review the payment again.",
                                "付款已变更，请重新核对。",
                            )
                            .into(),
                        ));
                        return;
                    };
                    if let Some(basis) = portion
                        && (basis.amount > paid || basis.currency.is_some_and(|c| c != unit))
                    {
                        error.set(Some(copy(
                            "The weighed charge does not fit this payment. Check the portion or choose another payment.",
                            "称重金额与这笔付款不符，请核对份量或选择其他付款。",
                        ).into()));
                        return;
                    }
                    *payment = Some(link);
                    next.correction = input.get_untracked();
                    super::evidence::save_approval(next, live, error);
                })
                .min_h(px(48.))
                .gap_2()
                .child(
                    text(label)
                        .typo(Type::Callout)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(
                    text(currency::format(paid, unit))
                        .typo(Type::Amount)
                        .text_color(color::accent_ink()),
                )
            }))
            .child((available.len() > shown).then(|| {
                crate::ui::Btn::ghost()
                    .label(|| copy("More payments", "更多付款").into())
                    .on_press(move || limit.update(|n| *n += 6))
            }))
    });
    Some(
        surface::reveal(
            open,
            choices,
            surface::disclosure(open, || {
                copy("Link a payment · 1 diner", "关联付款 · 单人用餐").into()
            }),
        )
        .into_element(),
    )
}

fn payment_review(
    link: &crate::features::dining::PaymentProposal,
    meal_day: navi_health::meal::Day,
    index: usize,
    editable: bool,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> impl IntoElement + use<> {
    use crate::{
        features::finance::ui::{currency, transactions::transaction_title},
        i18n::catalog::copy,
    };
    let expected = link.clone();
    let amount = link
        .entry
        .purchase()
        .map(|(unit, paid)| currency::format(paid, unit))
        .unwrap_or_default();
    let mut detail = copy("Linked payment", "关联付款").to_string();
    if link.entry.at.date() != meal_day.0 {
        detail.push_str(&format!(" · {}", link.entry.at.date()));
    }
    if link.diners > 1 {
        detail.push_str(&format!(" · {} {}", link.diners, copy("diners", "人分摊")));
    }
    if link.delivery {
        detail.push_str(copy(" · Delivery", " · 外卖"));
    }
    view()
        .gap_1()
        .child(hairline(0.0))
        .child(text(detail).typo(Type::Subhead).text_color(color::muted()))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(transaction_title(&link.entry))
                        .typo(Type::Callout)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(
                    text(amount)
                        .typo(Type::Amount)
                        .tabular_nums()
                        .text_color(color::ink()),
                ),
        )
        .child(editable.then(|| {
            crate::ui::Btn::ghost()
                .size(crate::ui::Size::Small)
                .label(|| copy("Remove payment link", "移除付款关联").into())
                .on_press(move || {
                    let mut next = live.get_untracked();
                    if next.status != Status::Ready || next.pending_ask_user().is_some() {
                        return;
                    }
                    let Some(Record::Meal { payment, .. }) = next.records.get_mut(index) else {
                        return;
                    };
                    if payment.as_deref() != Some(&expected) {
                        return;
                    }
                    *payment = None;
                    let record = &mut next.records[index];
                    if matches!(record, Record::Meal {portion: Some(basis), ..} if basis.from_payment)
                        && record.restore_estimate() {
                        next.mark_owner_field(index, "grams");
                    }
                    next.correction = input.get_untracked();
                    super::evidence::save_approval(next, live, error);
                })
                .self_start()
        }))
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
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(icon(Icon::Minus, 14.0, color::muted()))
        .child(
            text(copy("Remove", "移除"))
                .typo(Type::Caption)
                .text_color(color::muted()),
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
            if let Err(cause) = crate::features::capture::workflow::put(next.clone()) {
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
                        if crate::features::capture::workflow::get(&next.id).as_ref() != Some(&next)
                        {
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
                            crate::features::capture::workflow::restore_edit(&expected, &previous)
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
        .flex_wrap()
        .items_baseline()
        .justify_between()
        .gap_x(px(12.0))
        .gap_y(px(2.0))
        .child(
            text(label)
                .max_w_full()
                .typo(Type::Subhead)
                .text_color(color::muted()),
        )
        .child(
            text(value)
                .max_w_full()
                .typo(Type::Body)
                .tabular_nums()
                .text_color(if missing {
                    color::caution()
                } else {
                    color::ink()
                }),
        )
}

fn meal_extras(extra: &navi_health::nutrition::ExtraNutrients, complete: bool) -> View {
    let [fiber, sugars, sodium, sat_fat] = s().extra_readings(extra);
    view()
        .flex_row()
        .flex_wrap()
        .gap_x(px(8.0))
        .gap_y(px(2.0))
        .child((!complete).then(|| {
            text(crate::i18n::catalog::copy(
                "These totals cover only some foods",
                "以下各项仅统计部分食物",
            ))
            .w_full()
            .typo(Type::Subhead)
            .text_color(color::muted())
        }))
        .children([[fiber, sugars], [sodium, sat_fat]].map(|column| {
            view()
                .max_w_full()
                .flex_grow(1.0)
                .gap(px(2.0))
                .children(column.map(|reading| {
                    text(reading)
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::muted())
                }))
        }))
}

fn account(account: &Option<Account>) -> String {
    match account {
        None => s().capture_unspecified.to_owned(),
        Some(a) if finance::archived_accounts().contains(a) => {
            s().capture_choose_account.to_owned()
        }
        Some(a) if finance::accounts_snapshot().contains(a) => {
            crate::features::finance::ui::transactions::selected_account_label(a)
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
    field: super::evidence::AccountField<'_>,
) -> AnyElement {
    if !editable {
        return line(label, account(value), value.is_none()).into_element();
    }
    let missing = value.is_none();
    let value = value
        .as_ref()
        .map(|_| account(value))
        .unwrap_or_else(|| s().capture_choose_account.into());
    let picker = choice_line(
        label,
        value,
        missing,
        choosing,
        super::accounts::Choice::Account { index, destination },
        field.source,
    );
    let Some(approval) = field.approval else {
        return picker;
    };
    view()
        .flex_row()
        .items_start()
        .gap_2()
        .child(view().flex_1().min_w(px(0.0)).child(picker))
        .child(approval)
        .into_element()
}

/// A labelled value that opens its picker in the same sheet.
fn choice_line(
    label: &'static str,
    value: String,
    attention: bool,
    choosing: Signal<Option<super::accounts::Choice>>,
    choice: super::accounts::Choice,
    source: Option<&FieldEvidence>,
) -> AnyElement {
    let picker = nsh_base::button()
        .on_press(move || {
            dismiss_keyboard();
            choosing.set(Some(choice));
        })
        .accessibility_label(Some(format!("{label}, {value}").into()))
        .flex_row()
        .gap_3()
        .items_center()
        .min_h(px(48.0))
        .rounded(px(8.0))
        .active(|s| s.bg(color::sunken()))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .when(source.is_some(), |s| s.flex_1().min_w(px(0.0)))
        .child(if attention {
            let question = match choice {
                super::accounts::Choice::Category(_) => s().capture_need_category,
                super::accounts::Choice::Account {
                    destination: true, ..
                } => s().capture_need_destination,
                _ => s().capture_need_account,
            };
            view()
                .flex_1()
                .flex_row()
                .min_w(px(0.0))
                .gap_3()
                .items_center()
                .child(
                    text(question)
                        .typo(Type::Callout)
                        .text_color(color::caution())
                        .flex_1(),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::caution()))
        } else {
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    source
                        .is_none()
                        .then(|| text(label).typo(Type::Body).text_color(color::muted())),
                )
                .child(
                    text(value)
                        .typo(Type::Callout)
                        .text_color(color::ink())
                        .flex_1()
                        .text_right(),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::faint()))
        })
        .into_element();
    match source {
        Some(item) => source_row(item, label, Some(picker)),
        None => picker,
    }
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
            let old = crate::features::capture::workflow::previous(&d.id, index)?;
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
        .text_color(color::muted())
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
        .active(|s| s.bg(color::sunken()))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(figure.flex_1().min_w(px(0.0)))
        .child(icon(Icon::Pencil, 18.0, color::muted()));
    view().child(control).child(was).into_element()
}

pub(super) fn money_fields(
    draft: &navi_finance::recognition::MoneyDraft,
    index: usize,
    choosing: Signal<Option<super::accounts::Choice>>,
    editable: bool,
    sources: &mut Sources<'_>,
) -> View {
    view()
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
            sources.account("account"),
        ))
        .child(if draft.kind == Kind::Transfer {
            account_line(
                s().to_account,
                &draft.other_account,
                index,
                true,
                choosing,
                editable,
                sources.account("other_account"),
            )
            .into_element()
        } else if editable {
            choice_line(
                s().category,
                draft
                    .category
                    .as_ref()
                    .map(crate::features::finance::ui::transactions::category_label)
                    .unwrap_or_else(|| s().capture_choose_category.into()),
                draft.category.is_none(),
                choosing,
                super::accounts::Choice::Category(index),
                sources.take("category"),
            )
        } else {
            line(
                s().category,
                draft
                    .category
                    .as_ref()
                    .map(crate::features::finance::ui::transactions::category_label)
                    .unwrap_or_else(|| s().category.into()),
                draft.category.is_none(),
            )
            .into_element()
        })
}

fn record_view(
    batch: &Draft,
    record: &Record,
    index: usize,
    choosing: Signal<Option<super::accounts::Choice>>,
    editable: bool,
    sources: &mut Sources<'_>,
) -> AnyElement {
    match record {
        Record::Money { day, draft, .. } => {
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
            let date = if day.0.year() == crate::infrastructure::clock::today().0.year() {
                s().short_date(*day)
            } else {
                s().axis_date(*day, true)
            };
            let date = dated(date, record.time());
            let show_payee = !draft.payee.is_empty() && draft.payee != title;
            let name = if !show_payee {
                title.to_owned()
            } else {
                draft.payee.clone()
            };
            let context = if !show_payee {
                date
            } else {
                format!("{title} · {date}")
            };
            let amount = money_amount_text(draft);
            view()
                .gap_1()
                .child(edit_figure(
                    view()
                        .gap_1()
                        .child(crate::features::finance::ui::currency::headline(
                            amount,
                            Type::Lead,
                            color::ink(),
                            // Card insets, plus the pencil and its gap when editable.
                            2.0 * crate::ui::space::CARD + if editable { 18.0 + 8.0 } else { 0.0 },
                        ))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(text(name).typo(Type::Headline).text_color(color::ink()))
                                .child(
                                    text(context).typo(Type::Caption).text_color(color::muted()),
                                ),
                        ),
                    s().capture_edit_amount,
                    index,
                    choosing,
                    editable,
                ))
                .child(money_fields(draft, index, choosing, editable, sources))
                .child((!draft.note.is_empty()).then(|| {
                    text(draft.note.clone())
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                }))
                .child(
                    missing
                        .filter(|reason| {
                            !editable
                                || match reason {
                                    Missing::Account => draft.account.is_some(),
                                    Missing::OtherAccount => draft.other_account.is_some(),
                                    Missing::Category => draft.category.is_some(),
                                    _ => true,
                                }
                        })
                        .map(|missing| {
                            text(match missing {
                                Missing::Invalid => s().error_transaction,
                                Missing::Amount => s().capture_need_amount,
                                Missing::Account => s().capture_need_account,
                                Missing::Category => s().capture_need_category,
                                Missing::OtherAccount => s().capture_need_destination,
                            })
                            .typo(Type::Body)
                            .text_color(color::caution())
                        }),
                )
                .into_element()
        }
        Record::Meal {
            day,
            slot,
            estimate,
            ..
        } => {
            let total = navi_health::nutrition::total(&estimate.foods);
            let single = estimate.foods.len() == 1;
            let same_name = single
                && estimate
                    .title
                    .as_deref()
                    .is_some_and(|title| title.trim() == estimate.foods[0].name.trim());
            let estimate_hint = if estimate.foods.len() > 1 || same_name {
                let grams = estimate.foods.iter().map(|food| food.grams).sum();
                format!("{} g · {}", format::grams(grams), s().estimate_hint)
            } else {
                s().estimate_hint.to_owned()
            };
            view()
                .gap_2()
                .child(
                    text(estimate.title.clone().unwrap_or_else(|| s().meals.into()))
                        .typo(Type::Title)
                        .text_color(color::ink()),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        dated(s().long_date(*day), record.time()),
                        crate::features::health::ui::today::slot_name(s(), *slot)
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
                )
                .child(edit_figure(
                    view().child(
                        text(format!("{} {}", format::kcal(total.kcal), s().kcal))
                            .typo(Type::Lead)
                            .tabular_nums()
                            .text_color(color::ink()),
                    ),
                    s().edit_meal,
                    index,
                    choosing,
                    editable,
                ))
                .child(total.extra.map(|extra| {
                    meal_extras(
                        &extra,
                        navi_health::nutrition::extras_complete(&estimate.foods),
                    )
                }))
                .children(estimate.foods.iter().filter(|_| !same_name).map(|food| {
                    let grams = format!("{} g", format::grams(food.grams));
                    let value = if single {
                        grams
                    } else {
                        format!(
                            "{grams} · {} {}",
                            format::kcal(food.amount().kcal),
                            s().kcal
                        )
                    };
                    line(food.name.clone(), value, false)
                }))
                .child((estimate.skipped > 0).then(|| {
                    text(s().skipped(estimate.skipped))
                        .typo(Type::Caption)
                        .text_color(color::muted())
                }))
                .child(
                    text(estimate_hint)
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .into_element()
        }
        Record::Weight { day, kg, .. } => view()
            .gap_1()
            .child(
                text(|| s().weight)
                    .typo(Type::Headline)
                    .text_color(color::ink()),
            )
            .child(edit_figure(
                view().child(
                    text(format!("{kg:.1} kg"))
                        .typo(Type::Lead)
                        .tabular_nums()
                        .text_color(color::ink()),
                ),
                s().edit_weight,
                index,
                choosing,
                editable,
            ))
            .child(
                text(dated(s().long_date(*day), record.time()))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            )
            .child(weights::on(*day).map(|_| {
                text(|| s().capture_weight_replace)
                    .typo(Type::Subhead)
                    .text_color(color::caution())
            }))
            .into_element(),
        _ => super::details::extended(batch, index, choosing, editable, sources),
    }
}

pub(super) fn amount_text(currency: &str, amount: &str) -> String {
    use navi_finance::{currency::Currency, money};
    match (Currency::parse(currency), money::parse(amount, true)) {
        (Some(currency), Some(value)) => {
            crate::features::finance::ui::currency::format(value, currency)
        }
        _ => format!("{currency} {amount}"),
    }
}

/// The proposed money change: expense and income have the same signed
/// presentation as committed Records; a transfer is its unsigned magnitude.
pub(super) fn money_amount_text(draft: &navi_finance::recognition::MoneyDraft) -> String {
    use navi_finance::{currency::Currency, money};
    let Some(amount) = &draft.amount else {
        return "—".into();
    };
    let (Some(currency), Some(value)) = (
        Currency::parse(&draft.currency),
        money::parse(amount, false),
    ) else {
        return amount_text(&draft.currency, amount);
    };
    match draft.kind {
        Kind::Expense => crate::features::finance::ui::currency::format(-value, currency),
        Kind::Income => crate::features::finance::ui::currency::signed(value, currency),
        Kind::Transfer => crate::features::finance::ui::currency::format(value, currency),
    }
}

pub(super) fn dated(date: String, time: Option<jiff::civil::Time>) -> String {
    match time {
        Some(t) => format!("{date} {:02}:{:02}", t.hour(), t.minute()),
        None => date,
    }
}
