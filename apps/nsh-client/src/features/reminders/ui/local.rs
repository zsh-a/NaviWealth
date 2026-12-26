//! Manual requests stay on the source page. The list, choices and editor
//! share one native surface; only explicit free-form requests open chat.
use super::*;
use crate::{
    features::reminders::{manual, watch},
    i18n::s,
    shell::components::parts::guarded_back,
    ui::{
        field::{choice_row, time_input},
        toggle::switch_row,
    },
};

#[derive(Clone, Default, PartialEq)]
struct Sheet(Option<Panel>);

#[derive(Clone, PartialEq)]
enum Panel {
    List(Option<String>),
    Choices(Choices),
    New(Box<Rule>, Option<Choices>),
    Edit(Box<Reminder>),
}

#[derive(Clone, PartialEq)]
enum Choices {
    General,
    Holding { id: String, name: String },
}

fn show(panel: Panel) {
    global::<Sheet>().set(Sheet(Some(panel)));
}

fn close() {
    dismiss_keyboard();
    global::<Sheet>().set(Sheet(None));
}

pub(crate) fn open() {
    show(Panel::List(None));
}

pub(super) fn focus(id: String) {
    show(Panel::List(Some(id)));
}

pub(crate) fn holding(security: &Security) {
    show(Panel::Choices(Choices::Holding {
        id: security.id.clone(),
        name: security.name.clone(),
    }));
}

pub(super) fn preview(rule: Rule) {
    show(Panel::New(Box::new(rule), None));
}

pub(super) fn edit(row: Reminder) {
    show(Panel::Edit(Box::new(row)));
}

fn ask(prefill: &'static str, lens: studio::Lens) {
    match assistant::ui::ask_context(prefill.into(), lens) {
        Ok(()) => close(),
        Err(reason) => show_toast(reason, None),
    }
}

fn choices(source: Choices) -> impl IntoElement {
    let (title, rules, prefill, lens) = match &source {
        Choices::General => (
            copy("New reminder", "新提醒").to_owned(),
            general_offers(),
            copy("Remind me ", "提醒我"),
            studio::Lens::object("reminders", copy("Reminders", "提醒").into(), String::new()),
        ),
        Choices::Holding { id, name } => (
            name.clone(),
            holding_offers(id),
            copy("Remind me when it ", "提醒我，当它"),
            studio::Lens::object("holding", name.clone(), id.clone()),
        ),
    };
    let nested = matches!(source, Choices::General);
    let back = move || if nested { open() } else { close() };
    sheet::task_sheet(
        || true,
        back,
        || SheetMode::Compact,
        sheet::step_header(move || title.clone().into(), move || nested, back),
        view().children(rules.into_iter().enumerate().map(|(i, rule)| {
            let heading = rule.heading();
            let from = source.clone();
            surface::row_button(move || {
                show(Panel::New(Box::new(rule.clone()), Some(from.clone())))
            })
            .px_0()
            .min_h(px(52.))
            .test_id(&format!("reminder-offer-{i}"))
            .child(
                text(heading)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1(),
            )
            .child(icon(Icon::ChevronRight, 16., color::muted()))
        })),
        Btn::quiet()
            .label(|| copy("Describe to assistant", "用一句话告诉助手").into())
            .disabled(assistant::busy)
            .on_press(move || ask(prefill, lens.clone()))
            .test_id("reminder-custom"),
    )
}

fn list(selected: Option<String>) -> impl IntoElement {
    let expanded = signal(selected.clone());
    sheet::task_sheet(
        || true,
        close,
        || SheetMode::Detail,
        sheet::sheet_header(
            || copy("Reminders", "提醒").into(),
            None,
            || s().close.into(),
            close,
        ),
        dynamic(move || {
            let mut rows = all();
            if let Some(id) = &selected {
                rows.sort_by_key(|r| r.id != *id);
            }
            if rows.is_empty() {
                return crate::ui::feedback::empty_state(Icon::Bell, || {
                    copy("No reminders", "暂无提醒").into()
                })
                .into_element();
            }
            let notify = rows.iter().any(|r| r.state == State::On && !r.rule.silent);
            view()
                .child(notify.then(delivery))
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    view()
                        .child((index > 0).then(|| surface::hairline(0.)))
                        .child(item(row, expanded))
                }))
                .into_element()
        }),
        Btn::primary()
            .label(|| copy("New reminder", "新提醒").into())
            .on_press(|| show(Panel::Choices(Choices::General)))
            .test_id("reminder-new"),
    )
}

pub(crate) fn host() -> impl IntoElement {
    on_host_event("reminders.open", |_| open());
    watch();
    let state = global::<Sheet>();
    sheet::task_host(
        move || state.with(|s| s.0.is_some()),
        close,
        move || {
            sheet::retained(
                move || state.get().0,
                |panel| match panel {
                    Panel::List(selected) => list(selected).into_element(),
                    Panel::Choices(source) => choices(source).into_element(),
                    Panel::New(rule, source) => editor(*rule, None, source).into_element(),
                    Panel::Edit(row) => editor(row.rule.clone(), Some(*row), None).into_element(),
                },
            )
            .into_element()
        },
    )
}

fn editor(initial: Rule, before: Option<Reminder>, from: Option<Choices>) -> impl IntoElement {
    let editing = before.is_some();
    let nested = editing || from.is_some();
    let in_list = editing || matches!(from, Some(Choices::General));
    let from = stored(from);
    let title = initial.heading();
    let description = condition_text(&initial);
    let has_condition = initial.condition.is_some();
    let starts_at = initial.when.time();
    let repeating = !matches!(initial.when, When::Once { .. });
    let time = signal(starts_at.map(rule::hhmm).unwrap_or_default());
    let once = signal(initial.once);
    let notify = signal(!initial.silent);
    let original = stored(initial);
    // Delivery options have their own controls. They don't change the
    // schedule or evidence, and toggling them must not move the controls.
    let schedule = computed(move || {
        let mut rule = original.get();
        rule.once = false;
        if let Some(start) = starts_at {
            let value = time.get();
            if value != rule::hhmm(start) {
                rule.when = rule
                    .when
                    .at_time(value.parse().expect("native time field returns HH:MM"));
            }
        }
        rule
    });
    let current = computed(move || Rule {
        once: once.get(),
        silent: !notify.get(),
        ..schedule.get()
    });
    let dirty = move || current.with(|rule| original.with(|initial| rule != initial));
    let error = nsh_core::element::linked_signal(move || {
        current.get();
        None::<String>
    });
    let back = guarded_back(
        dirty,
        || false,
        move || {
            dismiss_keyboard();
            if let Some(choices) = from.get() {
                show(Panel::Choices(choices));
            } else if editing {
                open();
            } else {
                close();
            }
        },
    );
    sheet::task_dismiss(guarded_back(dirty, || false, close));
    let paused = before.as_ref().is_some_and(|r| r.state == State::Paused);
    let finished = before.as_ref().is_some_and(|r| r.state == State::Done);
    let submit = if editing && !finished {
        copy("Save", "保存")
    } else {
        copy("Turn on", "开启")
    };
    let label = if editing && !finished {
        copy("Reminder updated", "提醒已更新")
    } else {
        copy("Reminder is on", "提醒已开启")
    };
    let can_save = move || {
        (!editing || dirty())
            && global::<Sheet>().with(|s| matches!(s.0, Some(Panel::Edit(_) | Panel::New(..))))
    };
    let ask_change = before.as_ref().map(|row| {
        let lens = studio::Lens::object("reminder", row.rule.heading(), row.id.clone());
        Btn::link()
            .label(|| copy("Change conditions with assistant", "让助手修改条件").into())
            .disabled(move || assistant::busy() || dirty())
            .on_press(move || {
                ask(
                    copy("Change this reminder: ", "把这条提醒改成"),
                    lens.clone(),
                )
            })
    });
    let confirm = move || {
        if !untracked(can_save) {
            return false;
        }
        let rule = current.get_untracked();
        let rings = !rule.silent && !paused;
        let after = match &before {
            Some(old) if !finished => Reminder {
                rule,
                ..old.clone()
            },
            Some(old) => Reminder::new(old.id.clone(), rule),
            None => Reminder::new(assistant::new_id(), rule),
        };
        let after = Some(after);
        if let Err(reason) = manual(&before, &after, false) {
            error.set(Some(reason));
            return false;
        }
        dismiss_keyboard();
        if in_list {
            open()
        } else {
            close()
        }
        let before = before.clone();
        show_toast(
            label,
            Some((
                copy("Undo", "撤销").into(),
                Rc::new(move || {
                    if let Err(reason) = manual(&after, &before, true) {
                        show_toast(reason, None);
                    }
                }),
            )),
        );
        if rings {
            request_permission();
        }
        true
    };

    sheet::task_sheet(
        || true,
        back,
        || SheetMode::Compact,
        sheet::step_header(move || title.clone().into(), move || nested, back),
        view()
            .test_id("reminder-preview")
            .gap_2()
            .child(
                description
                    .map(|description| text(description).typo(Type::Body).text_color(color::ink())),
            )
            .child(paused.then(|| line(copy("Stays paused after saving", "保存后仍保持暂停"))))
            .child(starts_at.map(|_| {
                let cadence = original.with(|rule| rule.when.cadence());
                choice_row(cadence, time_input(time, || copy("Time", "提醒时间")))
            }))
            .child(repeating.then(|| switch_row(once, || copy("Only once", "只提醒一次").into())))
            .child(switch_row(notify, || {
                copy("System notifications", "系统通知").into()
            }))
            .child(has_condition.then(|| {
                let opened = signal(false);
                view()
                    .child(
                        surface::disclosure(opened, || copy("Trigger details", "触发依据").into())
                            .test_id("reminder-evidence"),
                    )
                    .child(when(
                        move || opened.get(),
                        move || dynamic(move || schedule.with(facts)),
                    ))
            }))
            .child(ask_change),
        view()
            .gap_2()
            .child(crate::ui::field::note(
                move || error.get().map(Into::into),
                || true,
            ))
            .child(
                Btn::primary()
                    .label(move || submit.into())
                    .disabled(move || !can_save())
                    .on_save(confirm)
                    .test_id("reminder-confirm")
                    .w_full(),
            ),
    )
}
