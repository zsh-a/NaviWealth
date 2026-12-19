use super::*;
use crate::{
    features::{
        finance::ledger, health::meal_labels::slot_name, records::record_labels::category_label,
    },
    ui::field::{editing_input, select_input},
};
use navi_finance::account::{Account, AccountKind};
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

fn allocation(
    patch: Signal<Patch>,
    row: usize,
    i: usize,
    category: Account,
    amount: String,
) -> impl IntoElement {
    let currency = category.currency();
    let current = signal(category);
    let picker = select_input(move || current.with(category_label))
        .items(move || {
            ledger::accounts()
                .into_iter()
                .filter(|a| a.kind() == AccountKind::Expenses && a.currency() == currency)
                .map(|a| SelectItem::new(a.to_string(), category_label(&a)))
                .collect::<Vec<_>>()
        })
        .value(move || Some(SharedString::from(current.with(ToString::to_string))))
        .on_change(move |choice: &Option<SharedString>| {
            if let Some(category) = choice.as_deref().and_then(|s| Account::parse(s).ok()) {
                current.set(category.clone());
                patch.update(|p| {
                    if let Patch::Transaction {
                        parts: Some(parts), ..
                    } = p
                    {
                        parts[i].category = category;
                    }
                });
            }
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

fn editor(patch: Signal<Patch>, index: usize) -> impl IntoElement {
    let mut fields = view().gap_2();
    match patch.get_untracked() {
        Patch::Transaction {
            payee, note, parts, ..
        } => {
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
        Patch::Meal { title, slot, .. } => {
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
                let current = signal(active);
                fields = fields.child(segmented(
                    MealSlot::ALL
                        .into_iter()
                        .map(|v| Segment::new(v, move || slot_name(s(), v).into()))
                        .collect(),
                    move || current.get(),
                    move |v| {
                        current.set(v);
                        patch.update(|p| {
                            if let Patch::Meal { slot, .. } = p {
                                *slot = Some(v);
                            }
                        });
                    },
                ));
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
    let pending = e.committed.is_none() && !historical;
    let categories = e.category.is_some();
    let patches: Vec<_> = e
        .rows
        .iter()
        .filter_map(|r| r.patch().cloned().map(signal))
        .collect();
    let selected = signal(
        e.committed
            .clone()
            .unwrap_or_else(|| e.rows.iter().map(|t| t.key()).collect()),
    );
    let error = signal(None::<String>);
    let cancel = id.clone();
    let allow_undo = !historical
        && e.undone_at_ms.is_none()
        && e.committed.as_ref().is_some_and(|v| !v.is_empty())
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
                    e.committed
                        .as_ref()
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
                    let label = if categories {
                        e.label(t)
                    } else {
                        t.original_label()
                    };
                    let mut item = view().gap_1().child(choice(
                        label,
                        move || selected.with(|s| s.contains(&key.get())),
                        move || {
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
                    if let Some(&patch) = patches.get(index) {
                        item = item.child(when(
                            move || selected.with(|ids| ids.contains(&key.get())),
                            move || editor(patch, index),
                        ));
                    }
                    item.into_element()
                }),
        )
        .child(allow_undo.then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if categories {
                        copy("Undo category changes", "撤销分类修改")
                    } else {
                        copy("Undo changes", "撤销修改")
                    }
                    .into()
                })
                .disabled(assistant::busy)
                .on_press(move || {
                    let id = undo_id.clone();
                    let count = selected.get_untracked().len();
                    let answer = alert_dialog()
                        .title(if categories {
                            copy("Restore original categories?", "恢复原分类？")
                        } else {
                            copy("Restore original records?", "恢复原记录？")
                        })
                        .description(format!(
                            "{} {count}",
                            if categories {
                                copy("Expenses affected:", "涉及支出笔数：")
                            } else {
                                copy("Records affected:", "涉及记录数：")
                            }
                        ))
                        .action(
                            "undo",
                            if categories {
                                copy("Restore categories", "恢复分类")
                            } else {
                                copy("Restore", "恢复")
                            },
                        )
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
                    error
                        .get()
                        .map(|reason| text(reason).typo(Type::Body).text_color(color::danger()))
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
