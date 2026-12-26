//! Both receipts use the same explicit link editor. A close time only
//! promotes a candidate; following a row is always read-only.
use super::{Bill, db};
use crate::{
    features::{
        finance::{
            ledger,
            ui::{currency, transactions::transaction_title},
        },
        health::{
            meal_labels::{meal_title, slot_name},
            meals,
        },
    },
    i18n::{catalog::copy, format, s},
    infrastructure::clock,
    shell::{
        components::detail_kit as kit,
        presentation::{self, Detail, Link},
    },
    ui::{Btn, Icon, IconBtn, Type, Typo, color, feedback::storage_error, toggle::checkbox_row},
};
use navi_finance::journal::Transaction;
use navi_health::meal::{Day, Meal};
use nsh_core::prelude::*;

fn hint(label: impl Into<SharedString>) -> impl IntoElement {
    text(label.into())
        .typo(Type::Subhead)
        .text_color(color::muted())
}

#[derive(Clone)]
struct Pair {
    meal: Meal,
    payment: Transaction,
    from_meal: bool,
}

impl Pair {
    fn row(&self, bill: Option<&Bill>, close: impl Fn() + Copy + 'static) -> impl IntoElement {
        let (unit, paid) = self.payment.purchase().expect("purchase candidate");
        let meal = Detail::Meal(self.meal.id.clone());
        let payment = Detail::Transaction(self.payment.id.clone());
        let (source, target, title, value) = if self.from_meal {
            (
                meal,
                payment,
                transaction_title(&self.payment),
                format!(
                    "{} · {}",
                    clock::transaction_time(&self.payment),
                    currency::format(paid, unit)
                ),
            )
        } else {
            (
                payment,
                meal,
                meal_title(&self.meal),
                format!(
                    "{} · {} {}",
                    slot_name(s(), self.meal.slot),
                    format::kcal(self.meal.total().kcal),
                    s().kcal
                ),
            )
        };
        let mut row = view().child(kit::linked_fact(title, value, move || {
            presentation::follow(source.clone(), Link::Detail(target.clone()), close)
        }));
        if let Some(bill) = bill {
            let cost = bill.cost(paid, &self.meal.id).expect("linked meal");
            let paid_on = Day(self.payment.at.date());
            let mut details = Vec::new();
            if paid_on != self.meal.day {
                let other_day = if self.from_meal {
                    paid_on
                } else {
                    self.meal.day
                };
                details
                    .push(s().axis_date(other_day, other_day.0.year() != clock::today().0.year()));
            }
            if bill.delivery {
                details.push(copy("Delivery", "外卖").into());
            }
            if bill.diners > 1 {
                details.push(format!("{} {}", bill.diners, copy("diners", "人")));
            }
            if bill.diners > 1 || bill.meals.len() > 1 || cost != paid {
                details.push(format!(
                    "{} {}",
                    copy("Meal share", "本餐分摊"),
                    currency::format(cost, unit)
                ));
            }
            if !details.is_empty() {
                row = row.child(hint(details.join(" · ")));
            }
        }
        row
    }

    fn edit(
        &self,
        old: Option<Bill>,
        linked: bool,
        cancel: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let bill = old
            .clone()
            .unwrap_or_else(|| Bill::new(self.payment.id.clone()));
        let diners = signal(bill.diners);
        let delivery = signal(bill.delivery);
        let mut next = bill.clone();
        if !linked {
            next.meals.push(self.meal.id.clone());
            next.meals.sort();
        }
        let (unit, paid) = self.payment.purchase().expect("purchase candidate");
        let id = self.meal.id.clone();
        let preview = next.clone();
        let entry = self.payment.clone();
        let meal = self.meal.clone();
        let apply = move |bill: &Bill| {
            if meals::get(&meal.id).as_ref() != Some(&meal) {
                storage_error("meal changed");
                return;
            }
            match super::save(&entry, old.as_ref(), bill) {
                Ok(()) => cancel(),
                Err(e) => storage_error(e),
            }
        };
        let unlink = apply.clone();
        let mut without = bill;
        without.meals.retain(|m| m != &self.meal.id);
        view()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(copy("Split between", "用餐人数"))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_1(),
                    )
                    .child(
                        IconBtn::new(Icon::Minus, || copy("One fewer diner", "减少一人").into())
                            .disabled(move || diners.get() == 1)
                            .on_press(move || diners.update(|v| *v -= 1)),
                    )
                    .child(
                        text(move || diners.get().to_string())
                            .tabular_nums()
                            .typo(Type::Headline)
                            .text_color(color::ink()),
                    )
                    .child(
                        IconBtn::new(Icon::Plus, || copy("One more diner", "增加一人").into())
                            .disabled(move || diners.get() == 99)
                            .on_press(move || diners.update(|v| *v += 1)),
                    ),
            )
            .child(checkbox_row(delivery, || {
                copy("Delivery order", "这笔是外卖").into()
            }))
            .child(
                text(move || {
                    let mut updated = preview.clone();
                    updated.diners = diners.get();
                    let cost = updated.cost(paid, &id).expect("included meal");
                    format!(
                        "{} ÷ {} {} · {} {} · {} {}",
                        currency::format(paid, unit),
                        updated.diners,
                        copy("diners", "人"),
                        updated.meals.len(),
                        copy("meals", "餐"),
                        copy("This meal", "本餐"),
                        currency::format(cost, unit)
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::ink()),
            )
            .child(hint(if next.meals.len() > 1 {
                copy(
                    "All linked meals share this bill equally. The ledger stays unchanged.",
                    "此笔付款的所有关联餐食均分个人份额，账本金额不变。",
                )
            } else {
                copy(
                    "This will not add another expense.",
                    "只建立关联，不会再记一笔支出。",
                )
            }))
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                    .child(Btn::ghost().label(|| s().cancel.into()).on_press(cancel))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if linked {
                                    copy("Save split", "保存分摊")
                                } else {
                                    copy("Confirm link", "确认关联")
                                }
                                .into()
                            })
                            .on_press(move || {
                                let mut updated = next.clone();
                                updated.diners = diners.get();
                                updated.delivery = delivery.get();
                                apply(&updated);
                            })
                            .flex_1(),
                    ),
            )
            .child(linked.then(|| {
                Btn::ghost()
                    .label(|| copy("Unlink meal", "解除关联").into())
                    .on_press(move || unlink(&without))
            }))
    }
}

fn date_selector(day: Signal<Day>, editing: bool) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            IconBtn::new(Icon::ChevronLeft, || copy("Previous day", "前一天").into())
                .disabled(move || editing)
                .on_press(move || day.update(|d| *d = d.plus_days(-1))),
        )
        .child(
            text(move || s().long_date(day.get()))
                .typo(Type::Subhead)
                .text_color(color::ink()),
        )
        .child(
            IconBtn::new(Icon::ChevronRight, || copy("Next day", "后一天").into())
                .disabled(move || editing || day.get() >= clock::today())
                .on_press(move || day.update(|d| *d = d.plus_days(1))),
        )
}

pub(crate) fn manage_label(source: &Detail) -> &'static str {
    super::observe_changes();
    match source {
        Detail::Meal(id) if matches!(db::with(|c| super::for_meal(c, id)), Some(Ok(Some(_)))) => {
            copy("Split or unlink", "分摊或解除关联")
        }
        Detail::Meal(_) => copy("Choose a payment", "关联付款"),
        Detail::Transaction(id)
            if matches!(db::with(|c| super::for_payment(c, id)), Some(Ok(Some(_)))) =>
        {
            copy("Manage linked meals", "管理关联餐食")
        }
        Detail::Transaction(_) => copy("Choose a meal", "关联餐食"),
    }
}

pub(crate) fn links(
    source: Detail,
    day: Day,
    close: impl Fn() + Copy + 'static,
    manage: bool,
    done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let date = signal(day);
    let selected = signal(None::<(String, String)>);
    let limit = signal(8usize);
    dynamic(move || {
        super::observe_changes();
        let from_meal = matches!(source, Detail::Meal(_));
        let Some(Ok(linked)) = db::with(|c| match &source {
            Detail::Meal(id) => super::for_meal(c, id),
            Detail::Transaction(id) => super::for_payment(c, id),
        }) else {
            return hint(copy("Could not load links", "无法读取关联")).into_element();
        };
        if !manage && linked.is_none() {
            return view().into_element();
        }
        let entries = ledger::transactions_snapshot();
        let mut pairs = Vec::<Pair>::new();
        let mut candidates = Vec::<Pair>::new();
        let day = date.get();
        let editing = selected.get();
        match &source {
            Detail::Meal(id) => {
                let Some(meal) = meals::get(id) else {
                    return view().into_element();
                };
                let pair = |t: &Transaction| Pair {
                    meal: meal.clone(),
                    payment: t.clone(),
                    from_meal,
                };
                if let Some(bill) = &linked {
                    if let Some(t) = entries.iter().find(|t| t.id == bill.payment) {
                        pairs.push(pair(t));
                    }
                } else if manage {
                    let at = (meal.day == day).then(|| super::meal_time(&meal)).flatten();
                    candidates.extend(
                        super::payment_candidates(&entries, day, at)
                            .into_iter()
                            .map(pair),
                    );
                }
            }
            Detail::Transaction(id) => {
                let Some(t) = entries
                    .iter()
                    .find(|t| t.id == *id && t.purchase().is_some())
                else {
                    return view().into_element();
                };
                let pair = |meal| Pair {
                    meal,
                    payment: t.clone(),
                    from_meal,
                };
                if let Some(bill) = &linked {
                    pairs.extend(bill.meals.iter().filter_map(|m| meals::get(m)).map(pair));
                }
                if manage {
                    candidates.extend(
                        meals::on(day)
                            .into_iter()
                            .filter(|m| {
                                matches!(db::with(|c| super::for_meal(c, &m.id)), Some(Ok(None)))
                            })
                            .map(pair),
                    );
                }
            }
        }
        if !from_meal {
            candidates.sort_by_key(|p| {
                let at = (p.meal.day.0 == p.payment.at.date())
                    .then(|| super::meal_time(&p.meal))
                    .flatten();
                super::minutes_from((!p.payment.time_unknown).then(|| p.payment.at.time()), at)
            });
        }

        let mut content = view().gap_1();
        let row = |p: Pair, confirmed: bool| {
            let key = (p.meal.id.clone(), p.payment.id.clone());
            let active = editing.as_ref() == Some(&key);
            let mut controls =
                view().child(p.row(if confirmed { linked.as_ref() } else { None }, close));
            if !manage {
                return controls;
            }
            if active || (confirmed && from_meal) {
                let Some(Ok(old)) = db::with(|c| super::for_payment(c, &p.payment.id)) else {
                    return controls.child(hint(copy("Could not load links", "无法读取关联")));
                };
                controls = controls.child(p.edit(old, confirmed, done));
            } else {
                controls = controls.child(
                    Btn::ghost()
                        .icon(if confirmed { Icon::Sliders } else { Icon::Link })
                        .label(move || {
                            if confirmed {
                                copy("Split or unlink", "分摊或解除关联")
                            } else if from_meal {
                                copy("Link payment", "关联这笔付款")
                            } else {
                                copy("Link meal", "关联这餐")
                            }
                            .into()
                        })
                        .on_press(move || selected.set(Some(key.clone()))),
                );
            }
            controls
        };
        let has_links = !pairs.is_empty();
        if has_links {
            content = content.child(kit::group(
                if from_meal {
                    copy("Linked payment", "已关联付款")
                } else {
                    copy("Linked meals", "已关联餐食")
                },
                view().children(pairs.into_iter().map(|p| row(p, true))),
            ));
        }
        if manage && (!from_meal || !has_links) {
            content = content.child(date_selector(date, editing.is_some()));
            let total = candidates.len();
            if total > 0 {
                content = content.child(kit::group(
                    if from_meal {
                        copy("Choose a payment", "选择付款")
                    } else {
                        copy("Choose a meal", "选择餐食")
                    },
                    view().children(
                        candidates
                            .into_iter()
                            .take(limit.get())
                            .map(|p| row(p, false)),
                    ),
                ));
            } else {
                content = content.child(hint(if from_meal {
                    copy(
                        "No eligible payments on this date.",
                        "当天没有可关联的付款。",
                    )
                } else {
                    copy("No unlinked meals on this date.", "当天没有未关联的餐食。")
                }));
            }
            if total > limit.get() {
                content = content.child(
                    Btn::ghost()
                        .label(|| copy("Show more", "查看更多").into())
                        .on_press(move || limit.update(|n| *n += 8)),
                );
            }
        }
        content.into_element()
    })
}

/// Keep the queue on one sheet. The same split editor and transactional
/// checks as an individual receipt own every confirmation.
pub(crate) fn review_sheet(
    period: (Day, Day),
    unit: navi_finance::currency::Currency,
    closed: impl Fn() + 'static,
) -> impl IntoElement {
    use crate::ui::sheet::{self, SheetMode};
    let open = signal(true);
    sheet::retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            let meal = signal(None::<String>);
            let payment = signal(None::<String>);
            let limit = signal(12usize);
            let back = move || {
                if payment.get_untracked().is_some() {
                    payment.set(None);
                } else if meal.get_untracked().is_some() {
                    meal.set(None);
                } else {
                    open.set(false);
                }
            };
            let header = dynamic(move || {
                if meal.get().is_none() {
                    return sheet::sheet_header(
                        || copy("Review meal payments", "核对餐费").into(),
                        None,
                        || s().close.into(),
                        back,
                    );
                }
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(sheet::sheet_back(|| s().back.into(), back))
                    .child(sheet::header_title(
                        move || {
                            if payment.get().is_some() {
                                copy("Link payment", "关联付款").into()
                            } else {
                                copy("Choose a payment", "选择付款").into()
                            }
                        },
                        None,
                    ))
            });
            let body = dynamic(move || {
                let Ok(snapshot) = super::report::Snapshot::capture(period.0, period.1) else {
                    return view().child(hint(copy("Could not load links", "无法读取关联")));
                };
                let pending = snapshot.pending(period, unit);
                let mut body = view().gap_2().test_id("dining-review-queue");
                if pending.is_empty() {
                    return body.child(hint(copy(
                        "No more payments to review",
                        "暂无其他待核对的餐费",
                    )));
                }
                let date = |m: &Meal| {
                    format!(
                        "{} · {}",
                        s().axis_date(m.day, m.day.0.year() != clock::today().0.year()),
                        slot_name(s(), m.slot)
                    )
                };
                let value = |t: &Transaction| {
                    let (_, paid) = t.purchase().expect("purchase candidate");
                    format!(
                        "{} · {}",
                        clock::transaction_time(t),
                        currency::format(paid, unit)
                    )
                };
                let mut total = pending.len();
                let shown = limit.get();
                if let Some((m, choices)) = pending
                    .iter()
                    .find(|(m, _)| meal.get().as_ref() == Some(&m.id))
                {
                    body = body.child(kit::fact(meal_title(m), date(m)));
                    if let Some(t) = choices
                        .iter()
                        .find(|t| payment.get().as_ref() == Some(&t.id))
                    {
                        let pair = Pair {
                            meal: (*m).clone(),
                            payment: (*t).clone(),
                            from_meal: true,
                        };
                        return body.child(kit::fact(transaction_title(t), value(t))).child(
                            pair.edit(None, false, move || {
                                payment.set(None);
                                meal.set(None);
                            }),
                        );
                    }
                    total = choices.len();
                    for t in choices.iter().take(shown) {
                        let id = t.id.clone();
                        body = body.child(kit::linked_fact(
                            transaction_title(t),
                            value(t),
                            move || payment.set(Some(id.clone())),
                        ));
                    }
                } else {
                    for (m, _) in pending.iter().take(shown) {
                        let id = m.id.clone();
                        body = body.child(kit::linked_fact(meal_title(m), date(m), move || {
                            payment.set(None);
                            meal.set(Some(id.clone()));
                        }));
                    }
                }
                body.child((total > shown).then(|| {
                    Btn::inline()
                        .label(|| copy("Show more", "显示更多").into())
                        .on_press(move || limit.update(|n| *n += 12))
                }))
            });
            sheet::task_sheet(
                move || open.get(),
                back,
                || SheetMode::Detail,
                header,
                body,
                view(),
            )
            .into_element()
        },
        closed,
    )
}
