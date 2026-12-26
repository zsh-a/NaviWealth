use super::*;
use crate::features::assistant::{
    self,
    studio::{
        CardReceipt as Receipt, can_undo_edit,
        goals::{self, Card},
    },
};

pub(crate) fn proposal(message: String, card: Card, history: bool) -> impl IntoElement {
    let can_undo = !history && card.receipt == Receipt::Completed && can_undo_edit(&message);
    let pending = !history && card.receipt == Receipt::Pending;
    let message = stored(message);
    let expected = stored(card.clone());
    let editing = signal(None::<Draft>);
    let decide = move |changes: Vec<Change>, receipt| {
        message.with(|id| expected.with(|expected| goals::decide(id, expected, changes, receipt)))
    };
    let complete = move |receipt| {
        if let Err(e) = decide(expected.with(|c| c.changes.clone()), receipt) {
            show_toast(problem(&e).to_owned(), None);
            false
        } else {
            true
        }
    };
    let many = card.changes.len() > 1;
    let mut body = surface::card().test_id("assistant-goals").p_3().gap_2();
    for (index, change) in card.changes.into_iter().enumerate() {
        let plan = &change.after.plan;
        let label = if let Some(before) = &change.before {
            let previous = &before.plan;
            if previous.condition() != plan.condition() {
                format!("{} → {}", previous.condition(), plan.condition())
            } else if previous.state != plan.state {
                format!(
                    "{} → {}",
                    previous.status(clock::today()),
                    plan.status(clock::today())
                )
            } else {
                plan.condition()
            }
        } else {
            plan.condition()
        };
        let mut item = view()
            .flex_1()
            .min_w(px(0.))
            .gap_1()
            .child(
                text(plan.label())
                    .typo(Type::Headline)
                    .text_color(color::ink()),
            )
            .child(
                text(label)
                    .typo(Type::Body)
                    .tabular_nums()
                    .text_color(color::ink()),
            )
            .child((plan.spec.basis() != plan.label()).then(|| secondary(plan.spec.basis())))
            .child(plan.dates().map(secondary))
            .child(plan.source().map(secondary));
        if plan.state != State::Active {
            item = item.child(secondary(plan.status(clock::today()).into()));
        }
        if let Some(v) = plan.baseline {
            item = item.child(secondary(format!(
                "{} {}",
                copy("Starting point", "起点"),
                plan.spec.unit().display(i128::from(v))
            )));
        }
        if index != 0 {
            body = body.child(surface::hairline(0.))
        }
        if pending {
            body = body.child(
                view()
                    .flex_row()
                    .gap_1()
                    .items_center()
                    .child(
                        row_button(move || editing.set(Some(Draft::pending(change.clone()))))
                            .test_id(&format!("goal-proposal-{index}"))
                            .disabled(assistant::busy)
                            .px_0()
                            .flex_1()
                            .min_w(px(0.))
                            .child(item)
                            .child(icon(Icon::ChevronRight, 16., color::muted())),
                    )
                    .child(many.then(|| {
                        IconBtn::new(Icon::Close, || {
                            copy("Remove from proposal", "从提案中移除").into()
                        })
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let mut rows = expected.with(|c| c.changes.clone());
                            rows.remove(index);
                            if let Err(e) = decide(rows, Receipt::Pending) {
                                show_toast(problem(&e), None)
                            }
                        })
                        .test_id(&format!("goal-remove-{index}"))
                    })),
            );
        } else if card.receipt == Receipt::Completed {
            let id = change.after.id;
            body = body.child(
                row_button(move || open(id.clone()))
                    .px_0()
                    .child(item)
                    .child(icon(Icon::ChevronRight, 16., color::muted())),
            );
        } else {
            body = body.child(item);
        }
    }
    if pending {
        body = body
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Btn::primary()
                            .label(|| copy("Save goals", "确认保存").into())
                            .disabled(assistant::busy)
                            .on_save(move || complete(Receipt::Completed))
                            .test_id("goal-confirm"),
                    )
                    .child(
                        Btn::quiet()
                            .label(|| copy("Discard", "放弃").into())
                            .disabled(assistant::busy)
                            .on_press(move || {
                                complete(Receipt::Dismissed);
                            })
                            .test_id("goal-discard"),
                    ),
            )
            .child(editor::host(
                editing,
                move |item| {
                    let mut rows = expected.with(|c| c.changes.clone());
                    let row = rows
                        .iter_mut()
                        .find(|c| c.after.id == item.after.id)
                        .ok_or("goal_changed")?;
                    *row = item;
                    decide(rows, Receipt::Pending)
                },
                || {},
            ));
    } else if can_undo {
        body = body.child(when(
            move || {
                let Ok(current) = all() else { return false };
                expected.with(|card| {
                    card.changes
                        .iter()
                        .all(|change| current.contains(&change.after))
                })
            },
            move || {
                Btn::link()
                    .label(|| copy("Undo", "撤销").into())
                    .disabled(assistant::busy)
                    .on_press(move || {
                        complete(Receipt::Undone);
                    })
                    .test_id("goal-undo")
            },
        ));
    }
    body
}
