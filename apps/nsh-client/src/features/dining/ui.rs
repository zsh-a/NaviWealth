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
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color, feedback::storage_error, surface::hairline,
        toggle::checkbox_row,
    },
};
use navi_finance::journal::Transaction;
use navi_health::meal::{Day, Meal};
use nsh_core::prelude::*;

pub(crate) fn completion(day: Day) -> impl IntoElement {
    dynamic(move || {
        let summary = meals::summary(day);
        let title = if summary.complete {
            copy("Full day logged", "全天已记全")
        } else {
            copy("Partial day", "部分记录")
        };
        let action = if summary.complete {
            copy("Reopen day", "改为部分记录")
        } else {
            copy("Mark day complete", "确认全天已记全")
        };
        view()
            .gap_1()
            .child(kit::fact(
                format!("{} · {title}", s().short_date(day)),
                format!(
                    "{} {} · {} {}",
                    summary.meals,
                    copy("meals", "餐"),
                    format::kcal(summary.total.kcal),
                    s().kcal
                ),
            ))
            .child(
                Btn::secondary()
                    .label(move || action.into())
                    .on_press(move || {
                        if let Err(error) = meals::set_complete(day, !summary.complete) {
                            storage_error(error)
                        }
                    }),
            )
            .into_element()
    })
}

fn hint(label: impl Into<SharedString>) -> impl IntoElement {
    text(label.into())
        .typo(Type::Subhead)
        .text_color(color::muted())
}

fn minutes(meal: &Meal, entry: &Transaction) -> i32 {
    let logged = clock::zoned(meal.logged_at_ms);
    let Some(at) = meal.occurrence.time(|| logged.time()) else {
        return i32::MAX;
    };
    if entry.time_unknown
        || (meal.occurrence == navi_health::meal::Occurrence::Logged && meal.day.0 != logged.date())
        || meal.day.0 != entry.at.date()
    {
        return i32::MAX;
    }
    ((i32::from(at.hour()) - i32::from(entry.at.hour())) * 60 + i32::from(at.minute())
        - i32::from(entry.at.minute()))
    .abs()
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
            let stamp = if self.from_meal {
                Day(self.payment.at.date())
            } else {
                self.meal.day
            };
            let kind = if bill.delivery {
                copy("Delivery · ", "外卖 · ")
            } else {
                ""
            };
            row = row.child(hint(format!(
                "{} · {kind}{} {} · {} {}",
                s().short_date(stamp),
                bill.diners,
                copy("diners", "人"),
                copy("Meal share", "本餐分摊"),
                currency::format(cost, unit)
            )));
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

pub(crate) fn links(
    source: Detail,
    day: Day,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let date = signal(day);
    let expanded = signal(false);
    let selected = signal(None::<(String, String)>);
    let limit = signal(8usize);
    let reset = move || {
        selected.set(None);
        expanded.set(false);
        date.set(day);
        limit.set(8);
    };
    dynamic(move || {
        super::observe_changes();
        let entries = ledger::transactions_snapshot();
        let from_meal = matches!(source, Detail::Meal(_));
        let Some(Ok(linked)) = db::with(|c| match &source {
            Detail::Meal(id) => super::for_meal(c, id),
            Detail::Transaction(id) => super::for_payment(c, id),
        }) else {
            return hint(copy("Could not load links", "无法读取关联")).into_element();
        };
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
                } else {
                    let start = entries.partition_point(|t| t.at.date() < day.0);
                    candidates.extend(
                        entries[start..]
                            .iter()
                            .take_while(|t| t.at.date() == day.0)
                            .filter(|t| t.purchase().is_some())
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
        candidates.sort_by_key(|p| minutes(&p.meal, &p.payment));
        let open = expanded.get();
        let mut content = view().gap_1();
        let row = |p: Pair, confirmed: bool| {
            let key = (p.meal.id.clone(), p.payment.id.clone());
            let active = editing.as_ref() == Some(&key);
            let mut controls =
                view().child(p.row(if confirmed { linked.as_ref() } else { None }, close));
            if active {
                let Some(Ok(old)) = db::with(|c| super::for_payment(c, &p.payment.id)) else {
                    return controls.child(hint(copy("Could not load links", "无法读取关联")));
                };
                controls = controls.child(p.edit(old, confirmed, reset));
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
        if !from_meal || !has_links {
            if open {
                content = content.child(date_selector(date, editing.is_some()));
            } else {
                candidates.retain(|p| minutes(&p.meal, &p.payment) <= 15);
            }
            let total = candidates.len();
            if total > 0 {
                content = content.child(kit::group(
                    if !open {
                        copy("Around the same time", "同一时间")
                    } else if from_meal {
                        copy("Choose a payment", "选择付款")
                    } else {
                        copy("Choose a meal", "选择餐食")
                    },
                    view().children(
                        candidates
                            .into_iter()
                            .take(if open { limit.get() } else { 1 })
                            .map(|p| row(p, false)),
                    ),
                ));
            } else if open {
                content = content.child(hint(if from_meal {
                    copy(
                        "No eligible payments on this date.",
                        "当天没有可关联的付款。",
                    )
                } else {
                    copy("No unlinked meals on this date.", "当天没有未关联的餐食。")
                }));
            }
            if open && total > limit.get() {
                content = content.child(
                    Btn::ghost()
                        .label(|| copy("Show more", "查看更多").into())
                        .on_press(move || limit.update(|n| *n += 8)),
                );
            }
            if editing.is_some() {
                return content.into_element();
            }
            content = content.child(hairline(0.0)).child(
                Btn::ghost()
                    .label(move || {
                        if open {
                            copy("Close list", "收起列表")
                        } else if from_meal {
                            copy("Choose a payment", "选择付款")
                        } else if has_links {
                            copy("Link another meal", "再关联一餐")
                        } else {
                            copy("Choose a meal", "选择餐食")
                        }
                        .into()
                    })
                    .on_press(move || {
                        if open {
                            reset()
                        } else {
                            selected.set(None);
                            expanded.set(true)
                        }
                    }),
            );
        }
        content.into_element()
    })
}
