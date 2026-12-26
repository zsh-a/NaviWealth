use super::*;
use crate::{
    features::{
        finance::ledger, health::meal_labels::slot_name, records::record_labels::category_label,
    },
    ui::{
        date_picker,
        field::{editing_input, select_input},
    },
};
use navi_finance::account::Account;
use navi_health::meal::MealSlot;
use nsh_base::SelectItem;
use nsh_core::element::KeyboardType;
use work::Patch;

fn input(
    patch: Signal<Patch>,
    index: usize,
    name: &str,
    label: impl Into<String>,
    value: String,
    update: impl Fn(&mut Patch, &str) + 'static,
) -> impl IntoElement {
    field(
        label.into(),
        editing_input(signal(value), move |v| patch.update(|p| update(p, v)))
            .test_id(&format!("change-{index}-{name}")),
    )
}

fn account_picker(category: Account, update: impl Fn(Account) + 'static) -> impl IntoElement {
    let cash = category.is_cash();
    let kind = category.kind();
    let currency = category.currency();
    let label = move |a: &Account| {
        if cash {
            a.to_string()
        } else {
            category_label(a)
        }
    };
    let current = signal(category);
    select_input(move || current.with(label))
        .items(move || {
            ledger::active_accounts()
                .into_iter()
                .filter(|a| {
                    a.currency() == currency && if cash { a.is_cash() } else { a.kind() == kind }
                })
                .map(|a| SelectItem::new(a.to_string(), label(&a)))
                .collect::<Vec<_>>()
        })
        .value(move || Some(SharedString::from(current.with(ToString::to_string))))
        .on_change(move |choice: &Option<SharedString>| {
            if let Some(category) = choice.as_deref().and_then(|s| Account::parse(s).ok()) {
                current.set(category.clone());
                update(category);
            }
        })
}

fn allocation(
    patch: Signal<Patch>,
    row: usize,
    i: usize,
    category: Account,
    amount: String,
) -> impl IntoElement {
    let picker = account_picker(category, move |category| {
        patch.update(|p| {
            if let Patch::Transaction {
                parts: Some(parts), ..
            } = p
            {
                parts[i].category = category;
            }
        })
    });
    let amount = editing_input(signal(amount), move |v| {
        patch.update(|p| {
            if let Patch::Transaction {
                parts: Some(parts), ..
            } = p
            {
                parts[i].amount = v.to_owned();
            }
        })
    })
    .keyboard_type(KeyboardType::Decimal)
    .test_id(&format!("change-{row}-amount-{i}"));
    view()
        .flex_row()
        .gap_2()
        .child(view().flex_1().min_w(px(0.)).child(picker))
        .child(view().flex_1().min_w(px(0.)).child(amount))
}

fn slot_picker(active: MealSlot, patch: Signal<Patch>) -> impl IntoElement {
    let current = signal(active);
    segmented(
        MealSlot::ALL
            .into_iter()
            .map(|v| Segment::new(v, move || slot_name(s(), v).into()))
            .collect(),
        move || current.get(),
        move |v| {
            current.set(v);
            patch.update(|p| match p {
                Patch::Meal { slot, .. } => *slot = Some(v),
                Patch::LogFavorite { slot, .. } => *slot = v,
                _ => {}
            });
        },
    )
}

fn editor(patch: Signal<Patch>, index: usize) -> impl IntoElement {
    let mut fields = view().gap_2();
    if let Patch::Transaction { day, time, .. }
    | Patch::Meal { day, time, .. }
    | Patch::Weight { day, time, .. } = patch.get_untracked()
    {
        if day.is_some() {
            let label = || copy("Date", "日期").into();
            fields = fields.child(
                field(
                    label,
                    date_picker::field(
                        label,
                        move || {
                            patch.with(|p| match p {
                                Patch::Transaction { day, .. }
                                | Patch::Meal { day, .. }
                                | Patch::Weight { day, .. } => day.as_deref()?.parse().ok(),
                                _ => None,
                            })
                        },
                        || date_picker::Limits {
                            quick: true,
                            include_year: true,
                            ..Default::default()
                        },
                        move |date| {
                            patch.update(|p| {
                                if let Patch::Transaction { day, .. }
                                | Patch::Meal { day, .. }
                                | Patch::Weight { day, .. } = p
                                {
                                    *day = Some(date.to_string());
                                }
                            })
                        },
                    ),
                )
                .test_id(&format!("change-{index}-day")),
            );
        }
        if let Some(value) = time {
            fields = fields.child(input(
                patch,
                index,
                "time",
                copy("Time · HH:MM", "时间 · HH:MM"),
                value,
                |p, v| {
                    if let Patch::Transaction { time, .. }
                    | Patch::Meal { time, .. }
                    | Patch::Weight { time, .. } = p
                    {
                        *time = Some(v.into());
                    }
                },
            ));
        }
    }
    match patch.get_untracked() {
        Patch::Mapping { account, .. }
        | Patch::ImportRow {
            category: account, ..
        } => {
            if let Some(old) = account {
                fields = fields.child(field(
                    copy("Account or category", "账户或分类"),
                    account_picker(old, move |v| {
                        patch.update(|p| {
                            if let Patch::Mapping { account, .. }
                            | Patch::ImportRow {
                                category: account, ..
                            } = p
                            {
                                *account = Some(v);
                            }
                        })
                    }),
                ));
            }
        }
        Patch::LogTracker(log) => {
            if let Some(value) = log.amount {
                fields = fields.child(input(
                    patch,
                    index,
                    "amount",
                    copy("Value", "数值"),
                    value,
                    |p, v| {
                        if let Patch::LogTracker(log) = p {
                            log.amount = Some(v.into());
                        }
                    },
                ));
            }
        }
        Patch::Asset { mut intent } => {
            for (key, label, value) in intent.fields() {
                fields = fields.child(input(
                    patch,
                    index,
                    key,
                    label,
                    value.clone(),
                    move |p, v| {
                        if let Patch::Asset { intent } = p
                            && let Some((_, _, field)) = intent
                                .fields()
                                .into_iter()
                                .find(|(name, _, _)| *name == key)
                        {
                            *field = v.to_owned();
                        }
                    },
                ));
            }
        }
        Patch::LogFavorite { slot, .. } => {
            fields = fields.child(slot_picker(slot, patch));
        }
        Patch::Archive { .. } | Patch::RemoveFavorite { .. } => {}
        Patch::SaveFavorite { title, .. } => {
            fields = fields.child(input(
                patch,
                index,
                "title",
                copy("Favorite name (optional)", "常用餐名称（选填）"),
                title.unwrap_or_default(),
                |p, v| {
                    if let Patch::SaveFavorite { title, .. } = p {
                        *title = (!v.is_empty()).then(|| v.into());
                    }
                },
            ));
        }
        Patch::RenameFavorite { title, .. } => {
            fields = fields.child(input(
                patch,
                index,
                "title",
                copy("Favorite name", "常用餐名称"),
                title,
                |p, v| {
                    if let Patch::RenameFavorite { title, .. } = p {
                        *title = v.into();
                    }
                },
            ));
        }
        Patch::Purpose { account, purpose } | Patch::CreateAccount { account, purpose } => {
            use crate::features::records::record_labels::purpose_label;
            use navi_finance::account::AccountPurpose;
            let current = signal(purpose);
            fields = fields.child(field(
                copy("Account purpose", "账户用途"),
                select_input(move || purpose_label(current.get()).to_owned())
                    .items(move || {
                        AccountPurpose::ALL
                            .into_iter()
                            .filter(|p| p.kind() == account.kind())
                            .map(|p| SelectItem::new(purpose_label(p), purpose_label(p)))
                            .collect::<Vec<_>>()
                    })
                    .value(move || Some(SharedString::from(purpose_label(current.get()))))
                    .on_change(move |choice: &Option<SharedString>| {
                        if let Some(value) = AccountPurpose::ALL
                            .into_iter()
                            .find(|p| Some(purpose_label(*p)) == choice.as_deref())
                        {
                            current.set(value);
                            patch.update(|p| {
                                if let Patch::Purpose { purpose, .. }
                                | Patch::CreateAccount { purpose, .. } = p
                                {
                                    *purpose = value;
                                }
                            });
                        }
                    }),
            ));
        }
        Patch::Transfer { amount, .. } => {
            fields = fields.child(input(
                patch,
                index,
                "amount",
                copy("Transfer amount", "转账金额"),
                amount,
                |p, v| {
                    if let Patch::Transfer { amount, .. } = p {
                        *amount = v.into();
                    }
                },
            ));
        }
        Patch::RemoveRecord { .. } | Patch::Delete { .. } => {}
        Patch::Setting { key, value } => {
            if key.choices().is_empty() {
                fields = fields.child(input(patch, index, "value", key.title(), value, |p, v| {
                    if let Patch::Setting { value, .. } = p {
                        *value = v.into();
                    }
                }));
            } else {
                let current = signal(value);
                fields = fields.child(field(
                    key.title(),
                    select_input(move || current.with(|v| key.display(v)))
                        .items(move || {
                            key.choices()
                                .iter()
                                .map(|v| SelectItem::new(*v, key.display(v)))
                                .collect::<Vec<_>>()
                        })
                        .value(move || Some(SharedString::from(current.get())))
                        .on_change(move |choice: &Option<SharedString>| {
                            if let Some(v) = choice {
                                current.set(v.to_string());
                                patch.update(|p| {
                                    if let Patch::Setting { value, .. } = p {
                                        *value = v.to_string();
                                    }
                                });
                            }
                        }),
                ));
            }
        }
        Patch::Reminder { after } => {
            if let Some(row) = *after {
                fields = fields.child(input(
                    patch,
                    index,
                    "title",
                    copy("Reminder title", "提醒标题"),
                    row.rule.title,
                    |p, v| {
                        if let Patch::Reminder { after } = p
                            && let Some(r) = after.as_mut()
                        {
                            r.rule.title = v.into();
                        }
                    },
                ));
            }
        }
        Patch::Weight { kg, .. } => {
            if let Some(value) = kg {
                fields = fields.child(field(
                    copy("Weight · kg", "体重 · 千克"),
                    editing_input(signal(value), move |v| {
                        patch.update(|p| {
                            if let Patch::Weight { kg, .. } = p {
                                *kg = Some(v.into());
                            }
                        })
                    })
                    .keyboard_type(KeyboardType::Decimal)
                    .test_id(&format!("change-{index}-kg")),
                ));
            }
        }
        Patch::Transaction {
            amount,
            account,
            other_account,
            payee,
            note,
            category,
            parts,
            ..
        } => {
            if let Some(value) = amount {
                fields = fields.child(field(
                    copy("Amount", "金额"),
                    editing_input(signal(value), move |v| {
                        patch.update(|p| {
                            if let Patch::Transaction { amount, .. } = p {
                                *amount = Some(v.into());
                            }
                        })
                    })
                    .keyboard_type(KeyboardType::Decimal)
                    .test_id(&format!("change-{index}-amount")),
                ));
            }
            for (value, destination) in [(account, false), (other_account, true)] {
                if let Some(value) = value {
                    let title = if destination {
                        copy("Transfer to", "转入账户")
                    } else {
                        copy("Account", "账户")
                    };
                    fields = fields.child(field(
                        title,
                        account_picker(value, move |v| {
                            patch.update(|p| {
                                if let Patch::Transaction {
                                    account,
                                    other_account,
                                    ..
                                } = p
                                {
                                    if destination {
                                        *other_account = Some(v);
                                    } else {
                                        *account = Some(v);
                                    }
                                }
                            })
                        }),
                    ));
                }
            }
            if let Some(value) = payee {
                fields = fields.child(input(
                    patch,
                    index,
                    "payee",
                    copy("Merchant", "商家"),
                    value,
                    |p, v| {
                        if let Patch::Transaction { payee, .. } = p {
                            *payee = Some(v.to_owned());
                        }
                    },
                ));
            }
            if let Some(value) = note {
                fields = fields.child(input(
                    patch,
                    index,
                    "note",
                    copy("Note", "备注"),
                    value,
                    |p, v| {
                        if let Patch::Transaction { note, .. } = p {
                            *note = Some(v.to_owned());
                        }
                    },
                ));
            }
            if let Some(category) = category {
                fields = fields.child(field(
                    copy("Category", "分类"),
                    account_picker(category, move |v| {
                        patch.update(|p| {
                            if let Patch::Transaction { category, .. } = p {
                                *category = Some(v);
                            }
                        })
                    }),
                ));
            }
            if let Some(parts) = parts {
                let allocations = view().gap_2().children(
                    parts
                        .into_iter()
                        .enumerate()
                        .map(|(i, part)| allocation(patch, index, i, part.category, part.amount)),
                );
                fields = fields.child(field(
                    copy("Category and amount", "分类与金额"),
                    allocations,
                ));
            }
        }
        Patch::Meal {
            title,
            slot,
            portions,
            ..
        } => {
            for (i, portion) in portions.into_iter().enumerate() {
                fields = fields.child(field(
                    format!("{} · g", portion.name),
                    editing_input(signal(portion.grams), move |value| {
                        patch.update(|p| {
                            if let Patch::Meal { portions, .. } = p {
                                portions[i].grams = value.into();
                            }
                        })
                    })
                    .keyboard_type(KeyboardType::Decimal)
                    .test_id(&format!("change-{index}-grams-{i}")),
                ));
            }
            if let Some(value) = title {
                fields = fields.child(input(
                    patch,
                    index,
                    "title",
                    copy("Meal name", "餐食名称"),
                    value,
                    |p, v| {
                        if let Patch::Meal { title, .. } = p {
                            *title = Some(v.to_owned());
                        }
                    },
                ));
            }
            if let Some(active) = slot {
                fields = fields.child(slot_picker(active, patch));
            }
        }
        Patch::Note { text, .. } => {
            fields = fields.child(input(
                patch,
                index,
                "text",
                copy("Review note", "复盘笔记"),
                text,
                |p, v| {
                    if let Patch::Note { text, .. } = p {
                        *text = v.to_owned();
                    }
                },
            ));
        }
    }
    fields
}

pub(super) fn edits(id: String, e: work::Edit, historical: bool) -> impl IntoElement {
    let pending = e.receipt == work::EditState::Pending && !historical;
    let patches: Vec<_> = e.rows.iter().map(|r| signal(r.patch.clone())).collect();
    let selected = signal(
        e.receipt
            .selected()
            .map(<[_]>::to_vec)
            .unwrap_or_else(|| e.rows.iter().map(|t| t.key()).collect()),
    );
    let error = signal(None::<String>);
    let cancel = id.clone();
    let allow_undo = !historical
        && matches!(e.receipt, work::EditState::Applied { .. })
        && work::can_undo_edit(&id);
    let undo_id = id.clone();
    crate::ui::surface::card()
        .p_3()
        .gap_2()
        .children(
            e.rows
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    e.receipt
                        .selected()
                        .is_none_or(|ids| ids.contains(&t.key()))
                })
                .map(|(index, t)| {
                    if !pending {
                        return text(e.label(t))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .into_element();
                    }
                    let key = stored(t.key());
                    let label = t.original_label();
                    let item = view().gap_1().child(choice(
                        label,
                        move || selected.with(|s| s.contains(&key.get())),
                        move || {
                            error.set(None);
                            selected.update(|s| {
                                let k = key.get();
                                if s.contains(&k) {
                                    s.retain(|id| *id != k)
                                } else {
                                    s.push(k)
                                }
                            })
                        },
                    ));
                    let patch = patches[index];
                    item.child(when(
                        move || selected.with(|ids| ids.contains(&key.get())),
                        move || editor(patch, index),
                    ))
                    .into_element()
                }),
        )
        .child(
            (!historical
                && matches!(e.receipt, work::EditState::Applied { .. })
                && !e.follow_up.is_empty())
            .then(|| super::shortcuts(e.follow_up.clone())),
        )
        .child(pending.then(|| {
            let plan = e.clone();
            when(
                move || selected.with(|ids| plan.prevents_undo(ids)),
                || {
                    text(copy(
                        "This selection cannot be undone as a group.",
                        "本次确认后无法整组撤销。",
                    ))
                    .typo(Type::Body)
                    .text_color(color::ink())
                },
            )
        }))
        .child(allow_undo.then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(|| copy("Undo changes", "撤销修改").into())
                .disabled(assistant::busy)
                .on_press(move || {
                    let id = undo_id.clone();
                    let count = selected.get_untracked().len();
                    let answer = alert_dialog()
                        .title(copy("Undo selected changes?", "撤销已确认的修改？"))
                        .description(format!("{} {count}", copy("Changes:", "修改项数：")))
                        .action("undo", copy("Restore", "恢复"))
                        .cancel("cancel", s().cancel)
                        .show();
                    spawn(async move {
                        if answer.await.ok().and_then(|a| a.action).as_deref() == Some("undo") {
                            show(work::undo_edit(&id));
                        }
                    });
                })
        }))
        .child(pending.then(|| {
            view()
                .gap_2()
                .child(dynamic(move || {
                    error.get().map(|reason| {
                        let prompt=format!("{}\n{reason}",copy(
                            "I couldn't save these changes. Check the latest records and prepare a revised plan for my review.",
                            "刚才的修改没有保存。请核对最新记录，重新生成一个方案供我确认。"
                        ));
                        view().gap_1()
                            .child(text(reason).typo(Type::Body).text_color(color::danger()))
                            .child(action(copy("Ask for a revised plan","请助手调整方案").into(),move||{
                                show(work::start_question(prompt.clone()))
                            }))
                    })
                }))
                .child(
                    Btn::primary()
                        .label(move || {
                            format!(
                                "{} ({})",
                                copy("Confirm changes", "确认修改"),
                                selected.get().len()
                            )
                            .into()
                        })
                        .disabled(move || assistant::busy() || selected.get().is_empty())
                        .on_press(move || {
                            let result = work::apply(
                                &id,
                                selected.get_untracked(),
                                patches.iter().map(|p| p.get_untracked()).collect(),
                            );
                            if let Err(reason) = result {
                                error.set(Some(reason));
                            }
                        }),
                )
                .child(action(copy("Discard", "放弃修改").into(), move || {
                    show(work::apply(&cancel, Vec::new(), Vec::new()))
                }))
        }))
}
