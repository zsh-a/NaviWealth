//! Native host mounts for declarative event kinds. Logging happens only from
//! a visible owner action. The same retained sheet serves value pickers and
//! saved record details.

use std::{collections::BTreeMap, rc::Rc};

use navi_extensions::{EventValue, ValueSpec};
use nsh_core::prelude::*;

use crate::{
    data::{
        clock,
        extensions::{self, EventRecord, EventStat, MountedKind},
    },
    domain::meal::Day,
    i18n::{
        catalog::{copy, is_zh},
        s,
    },
    pages::{detail_kit, rows},
    ui::{
        Btn, Icon, Type, Typo, chip, color,
        field::{field, note, number_input, text_input},
        icon,
        sheet::{record_task_sheet, retained, sheet_header, task_sheet},
        surface::{card, hairline, row_button},
        toast::show_toast,
        toggle::switch_row,
    },
};

#[derive(Clone, PartialEq)]
enum Panel {
    Kinds,
    Scale(MountedKind),
    Detail(EventRecord),
    Manage(String),
    EditKind {
        extension: String,
        kind: Option<MountedKind>,
    },
}

#[derive(Clone, Default, PartialEq)]
struct Active(Option<Panel>);
fn active() -> Signal<Active> {
    global::<Active>()
}
pub fn event_sheet_open() -> bool {
    active().with(|state| state.0.is_some())
}
fn close() {
    active().set(Active(None));
}

fn kind_icon(spec: &ValueSpec) -> Icon {
    match spec {
        ValueSpec::Scale => Icon::Pulse,
        ValueSpec::Duration { .. } => Icon::Watch,
        ValueSpec::Quantity { .. } => Icon::Bolt,
        ValueSpec::Occurrence => Icon::Calendar,
    }
}
fn event_icon(value: EventValue) -> Icon {
    match value {
        EventValue::Scale(_) => Icon::Pulse,
        EventValue::Duration(_) => Icon::Watch,
        EventValue::Quantity(_) => Icon::Bolt,
        EventValue::Occurrence => Icon::Calendar,
    }
}
fn log(kind: &MountedKind, value: EventValue) {
    match extensions::log_event(&kind.extension_id, &kind.kind.id, value) {
        Ok(record) => {
            let value = if matches!(
                record.value,
                EventValue::Quantity(_) | EventValue::Duration(_)
            ) {
                format!("+{}", record.value_label())
            } else {
                record.value_label()
            };
            let message = format!(
                "{} · {}{}{}",
                copy("Logged", "已记录"),
                record.name,
                if value.is_empty() { "" } else { " " },
                value
            );
            show_toast(
                message,
                Some((
                    s().undo.into(),
                    Rc::new(move || match extensions::remove_event(&record) {
                        Ok(_) => show_toast(copy("Undone", "已撤销"), None),
                        Err(e) => crate::ui::feedback::storage_error(e),
                    }),
                )),
            );
        }
        Err(e) => crate::ui::feedback::storage_error(e),
    }
}
fn choose(kind: MountedKind) {
    match &kind.kind.value {
        ValueSpec::Occurrence => {
            close();
            log(&kind, EventValue::Occurrence);
        }
        ValueSpec::Quantity { step, .. } => {
            close();
            log(&kind, EventValue::Quantity(*step));
        }
        ValueSpec::Duration { step_minutes } => {
            close();
            log(&kind, EventValue::Duration(*step_minutes));
        }
        ValueSpec::Scale => active().set(Active(Some(Panel::Scale(kind)))),
    }
}
fn quick_label(kind: &MountedKind) -> String {
    match &kind.kind.value {
        ValueSpec::Quantity { unit, step } => format!("{} +{step} {unit}", kind.kind.name),
        ValueSpec::Duration { step_minutes } => {
            format!("{} +{step_minutes} {}", kind.kind.name, copy("min", "分"))
        }
        _ => kind.kind.name.clone(),
    }
}

pub fn quick_log() -> AnyElement {
    // Activation of an unrelated feature package must not replace a visible
    // quick-log button between pointer down and up.
    let kinds = computed(extensions::writable_kinds);
    dynamic(move || {
        let kinds = kinds.get();
        if kinds.is_empty() {
            return view().into_element();
        }
        let more = kinds.iter().any(|kind| !kind.kind.pinned);
        view()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .children(kinds.into_iter().filter(|k| k.kind.pinned).map(|kind| {
                let glyph = kind_icon(&kind.kind.value);
                let label = quick_label(&kind);
                Btn::secondary()
                    .icon(glyph)
                    .label(move || label.clone().into())
                    .on_press(move || choose(kind.clone()))
            }))
            .child(more.then(|| {
                Btn::secondary()
                    .icon(Icon::Plus)
                    .label(|| copy("All events", "全部事件").into())
                    .on_press(|| active().set(Active(Some(Panel::Kinds))))
            }))
            .into_element()
    })
    .into_element()
}

pub fn event_row(event: EventRecord) -> AnyElement {
    let selected = event.clone();
    let value = event.value_label();
    let glyph = event_icon(event.value);
    let label = format!(
        "{}{}{}",
        event.name,
        if value.is_empty() { "" } else { ", " },
        value
    );
    row_button(move || event_detail(selected.clone()))
        .py(px(10.0))
        .px_2()
        .gap_2()
        .min_h(px(58.0))
        .accessibility_label(move || Some(label.clone().into()))
        .child(rows::time_marker(clock::time_label(event.at_ms)))
        .child(rows::glyph(glyph, rows::ICON_COLUMN, 28.0))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(text(event.name).typo(Type::Headline).text_color(color::INK))
                .child(
                    text(event.extension_name)
                        .typo(Type::Subhead)
                        .text_color(color::MUTED),
                ),
        )
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::INK)
                .flex_shrink_0(),
        )
        .into_element()
}

pub fn event_detail(event: EventRecord) {
    active().set(Active(Some(Panel::Detail(event))));
}

pub fn manage_event_kinds(extension: String) {
    if extensions::can_manage_kinds(&extension) {
        active().set(Active(Some(Panel::Manage(extension))));
    }
}

fn edit_kind(extension: String, kind: Option<MountedKind>) {
    active().set(Active(Some(Panel::EditKind { extension, kind })));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KindType {
    Occurrence,
    Quantity,
    Scale,
    Duration,
}

impl KindType {
    const ALL: [Self; 4] = [
        Self::Occurrence,
        Self::Quantity,
        Self::Scale,
        Self::Duration,
    ];
    fn from(spec: &ValueSpec) -> Self {
        match spec {
            ValueSpec::Occurrence => Self::Occurrence,
            ValueSpec::Quantity { .. } => Self::Quantity,
            ValueSpec::Scale => Self::Scale,
            ValueSpec::Duration { .. } => Self::Duration,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Occurrence => copy("Occurrence", "发生"),
            Self::Quantity => copy("Quantity", "数量"),
            Self::Scale => copy("Level 1–5", "程度 1–5"),
            Self::Duration => copy("Duration", "时长"),
        }
    }
    fn detail(spec: &ValueSpec) -> String {
        match spec {
            ValueSpec::Quantity { unit, step } => {
                format!("{} · +{step} {unit}", Self::Quantity.label())
            }
            ValueSpec::Duration { step_minutes } => format!(
                "{} · +{step_minutes} {}",
                Self::Duration.label(),
                copy("min", "分")
            ),
            _ => Self::from(spec).label().into(),
        }
    }
}

fn manager(extension: String) -> AnyElement {
    let add_to = extension.clone();
    sheet(
        copy("Event kinds", "事件类型").into(),
        view().gap_4()
            .child(text(copy("Kinds define what one tap records. Archive a kind to stop new logs; existing records stay in Records and Review.", "事件类型定义每次点击记录什么。归档类型会停止新增记录，历史仍保留在记录与回顾中。"))
                .typo(Type::Subhead).text_color(color::MUTED))
            .child(dynamic(move || {
                let kinds = extensions::managed_kinds(&extension);
                if kinds.is_empty() {
                    return text(copy("No event kinds yet", "还没有事件类型")).typo(Type::Body).text_color(color::MUTED).into_element();
                }
                card().children(kinds.into_iter().enumerate().map(|(i, kind)| {
                    let detail = format!("{} · {}", KindType::detail(&kind.kind.value), if kind.archived { copy("Archived", "已归档") } else if kind.kind.pinned { copy("Quick log", "快捷记录") } else { copy("All events", "全部事件") });
                    let glyph = kind_icon(&kind.kind.value);
                    let name = kind.kind.name.clone();
                    view().child((i > 0).then(|| hairline(16.0))).child(
                        row_button(move || edit_kind(kind.extension_id.clone(), Some(kind.clone())))
                            .min_h(px(62.0)).px_3().gap_3()
                            .child(icon(glyph, 20.0, color::INK))
                            .child(view().flex_1().min_w(px(0.0)).gap_1()
                                .child(text(name).typo(Type::Body).text_color(color::INK))
                                .child(text(detail).typo(Type::Caption).text_color(color::MUTED)))
                            .child(icon(Icon::ChevronRight, 16.0, color::MUTED))
                    )
                })).into_element()
            })),
        Btn::primary().label(|| copy("Add event kind", "新增事件类型").into()).on_press(move || edit_kind(add_to.clone(), None)).w_full(),
    )
}

fn kind_form(extension: String, existing: Option<MountedKind>) -> AnyElement {
    let name = signal(
        existing
            .as_ref()
            .map(|k| k.kind.name.clone())
            .unwrap_or_default(),
    );
    let kind_type = signal(
        existing
            .as_ref()
            .map(|k| KindType::from(&k.kind.value))
            .unwrap_or(KindType::Occurrence),
    );
    let unit = signal(String::new());
    let step = signal("1".to_owned());
    let pinned = signal(existing.as_ref().is_none_or(|k| k.kind.pinned));
    let archived = signal(existing.as_ref().is_some_and(|k| k.archived));
    let error = signal(None::<String>);
    let existing_spec = existing.as_ref().map(|k| k.kind.value.clone());
    let name_editable = existing.as_ref().is_none_or(|k| k.custom);
    let cancel_to = extension.clone();
    let back = move || manage_event_kinds(cancel_to.clone());
    let save_to = extension.clone();
    let original = existing.clone();
    let submit = move || {
        let label = name.get_untracked().trim().to_owned();
        if label.is_empty() || label.chars().count() > 40 || label.chars().any(char::is_control) {
            error.set(Some(
                copy(
                    "Enter a name of 1–40 characters.",
                    "请输入 1–40 个字符的名称。",
                )
                .into(),
            ));
            return;
        }
        let result = if let Some(kind) = &original {
            extensions::update_owner_kind(
                kind,
                label,
                pinned.get_untracked(),
                archived.get_untracked(),
            )
        } else {
            let step_value = step.get_untracked().trim().parse::<u32>().ok();
            let value = match kind_type.get_untracked() {
                KindType::Occurrence => Some(ValueSpec::Occurrence),
                KindType::Scale => Some(ValueSpec::Scale),
                KindType::Quantity => step_value.filter(|n| (1..=10_000).contains(n)).map(|step| {
                    ValueSpec::Quantity {
                        unit: unit.get_untracked().trim().to_owned(),
                        step,
                    }
                }),
                KindType::Duration => step_value
                    .filter(|n| (1..=1440).contains(n))
                    .map(|step_minutes| ValueSpec::Duration { step_minutes }),
            };
            let Some(value) = value else {
                error.set(Some(
                    copy(
                        "Enter a valid positive whole-number step.",
                        "请输入有效的正整数步长。",
                    )
                    .into(),
                ));
                return;
            };
            if let ValueSpec::Quantity { unit, .. } = &value
                && (unit.is_empty()
                    || unit.chars().count() > 12
                    || unit.chars().any(char::is_control))
            {
                error.set(Some(
                    copy(
                        "Enter a unit of 1–12 characters.",
                        "请输入 1–12 个字符的单位。",
                    )
                    .into(),
                ));
                return;
            }
            extensions::add_owner_kind(&save_to, label, value, pinned.get_untracked())
        };
        match result {
            Ok(()) => manage_event_kinds(save_to.clone()),
            Err(e) => error.set(Some(match e.as_str() {
                "an event kind already uses this name" => {
                    copy("A kind already uses this name.", "已有同名事件类型。").into()
                }
                "event kind limit reached" => copy(
                    "Event kind limit reached (12 custom kinds).",
                    "已达事件类型上限（12 个自定义类型）。",
                )
                .into(),
                _ => copy(
                    "Could not save the event kind. Reopen the editor and try again.",
                    "无法保存事件类型，请重新打开编辑器后重试。",
                )
                .into(),
            })),
        }
    };
    let title = if existing.is_some() {
        copy("Edit event kind", "编辑事件类型")
    } else {
        copy("New event kind", "新增事件类型")
    };
    let body =
        view()
            .gap_4()
            .child(if name_editable {
                field(
                    copy("Name", "名称"),
                    text_input(name)
                        .label(|| copy("Event kind name", "事件类型名称"))
                        .max_length(40),
                )
                .into_element()
            } else {
                detail_kit::identity(
                    kind_icon(existing_spec.as_ref().unwrap()),
                    name.get_untracked(),
                    copy("Package-defined kind", "扩展定义的类型").into(),
                )
                .into_element()
            })
            .child(if let Some(spec) = existing_spec {
                view()
                    .gap_2()
                    .child(
                        text(KindType::detail(&spec))
                            .typo(Type::Headline)
                            .text_color(color::INK),
                    )
                    .child(
                        text(copy(
                            "Type and unit stay fixed so saved values keep their meaning.",
                            "类型与单位固定，已保存的数值不会改变含义。",
                        ))
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                    )
                    .into_element()
            } else {
                view()
                    .gap_3()
                    .child(field(
                        copy("Value type", "记录类型"),
                        view().flex_row().flex_wrap().gap_2().children(
                            KindType::ALL.into_iter().map(|kind| {
                                chip(
                                    move || kind.label().into(),
                                    move || kind_type.get() == kind,
                                    move || {
                                        kind_type.set(kind);
                                        step.set(
                                            if kind == KindType::Duration {
                                                "15"
                                            } else {
                                                "1"
                                            }
                                            .into(),
                                        );
                                    },
                                )
                            }),
                        ),
                    ))
                    .child(when(
                        move || kind_type.get() == KindType::Quantity,
                        move || {
                            field(
                                copy("Unit", "单位"),
                                text_input(unit)
                                    .label(|| copy("Quantity unit", "数量单位"))
                                    .max_length(12),
                            )
                        },
                    ))
                    .child(when(
                        move || matches!(kind_type.get(), KindType::Quantity | KindType::Duration),
                        move || {
                            field(
                                copy("Amount per tap", "每次记录数量"),
                                number_input(
                                    step,
                                    move || -> SharedString {
                                        if kind_type.get() == KindType::Duration {
                                            copy("min", "分").into()
                                        } else {
                                            "".into()
                                        }
                                    },
                                    copy("Amount per tap", "每次记录数量"),
                                ),
                            )
                        },
                    ))
                    .into_element()
            })
            .child(when(
                move || !archived.get(),
                move || switch_row(pinned, || copy("Pin to Today", "固定到今日").into()),
            ))
            .child(
                existing
                    .is_some()
                    .then(|| switch_row(archived, || copy("Archive kind", "归档类型").into())),
            )
            .child(note(move || error.get().map(Into::into), || true));
    let actions = view()
        .gap_2()
        .child(
            Btn::primary()
                .label(|| copy("Save event kind", "保存事件类型").into())
                .on_press(submit)
                .w_full(),
        )
        .child(
            Btn::ghost()
                .label(|| s().cancel.into())
                .on_press(back.clone())
                .w_full(),
        );
    task_sheet(
        || active().with(|a| a.0.is_some()),
        back.clone(),
        sheet_header(move || title.into(), None, || s().cancel.into(), back),
        body,
        actions,
    )
    .into_element()
}

fn sheet(title: String, body: impl IntoElement, actions: impl IntoElement) -> AnyElement {
    let state = active();
    record_task_sheet(
        move || state.with(|a| a.0.is_some()),
        close,
        || false,
        sheet_header(
            move || title.clone().into(),
            None,
            || s().close.into(),
            close,
        ),
        body,
        actions,
    )
    .into_element()
}

/// The owner reviews the exact input and configured destination before the
/// single bounded call. Closing the detail or Stop cancels this scoped task.
fn event_review_action(event: EventRecord) -> AnyElement {
    use crate::data::{assistant, settings};
    let owner = Owner::current();
    let running = signal(false);
    let error = signal(None::<String>);
    let task = stored(None::<Spawned<()>>);
    let selected = event.clone();
    let begin = move || {
        if running.get_untracked() || untracked(assistant::busy) {
            return;
        }
        let Some(snapshot) = untracked(|| extensions::event_review_snapshot(&selected)) else {
            return;
        };
        let Some(account) = settings::ready_account() else {
            close();
            crate::nav::push(crate::nav::Route::ModelSettings);
            return;
        };
        let selected = selected.clone();
        error.set(None);
        running.set(true);
        task.replace(Some(owner.run(|| spawn(async move {
            let lines = snapshot.facts.iter().map(|f| format!("{}: {}", f.label, f.value)).collect::<Vec<_>>().join("\n");
            let answer = nsh_base::alert_dialog()
                .title(copy("Send event review?", "发送事件复盘？"))
                .description(format!("{}\n{} · {}\n\n{} · v{}\n{} {} {}\n{lines}\n\n{}", copy("One model request to:", "一次模型请求发送至："), account.normalized_base_url(), account.model, snapshot.source.name, snapshot.source.version, snapshot.event_name, snapshot.day, snapshot.time, copy("Only this extension identity, event name/time and listed figures are sent. No other records or photos.", "只发送此扩展身份、事件名称与时间及所列数字，不发送其他记录或图片。")))
                .cancel("cancel", s().cancel)
                .action("send", copy("Send review", "发送复盘"))
                .show().await;
            let still_requested = || untracked(|| running.get() && matches!(active().get().0, Some(Panel::Detail(ref current)) if current == &selected));
            if !answer.is_ok_and(|answer| answer.action.as_deref() == Some("send")) || !still_requested() {
                running.try_set(false); return;
            }
            match extensions::review_event(&selected, snapshot, account, still_requested).await {
                Ok(()) => {
                    running.try_set(false);
                    close();
                    crate::nav::push(crate::nav::Route::Assistant);
                }
                Err(problem) => { running.try_set(false); error.try_set(Some(problem)); }
            }
        }))));
    };
    view().gap_2()
        .child(when(move || extensions::event_review_snapshot(&event).is_some(), move || {
            let begin = begin.clone();
            view().gap_1()
                .child(row_button(begin)
                    .disabled(move || running.get() || assistant::busy())
                    .gap_3().min_h(px(56.0)).px_2()
                    .child(icon(Icon::Conversation, 20.0, color::ACCENT_INK))
                    .child(view().flex_1().gap_1().min_w(px(0.0))
                        .child(text(|| if settings::ready_account().is_some() { copy("AI review", "AI 复盘") } else { copy("Set up model for AI review", "设置模型后复盘") }).typo(Type::Headline).text_color(color::INK))
                        .child(text(copy("Selected event and granted context · one model request", "本次事件与已授权上下文 · 1 次模型请求")).typo(Type::Caption).text_color(color::MUTED)))
                    .child(icon(Icon::ChevronRight, 14.0, color::MUTED)))
                .child(when(move || running.get(), move || view().flex_row().items_center().gap_2()
                    .child(text(copy("Reviewing the event…", "正在复盘…")).typo(Type::Subhead).text_color(color::MUTED).flex_1())
                    .child(Btn::tonal().label(|| copy("Stop review", "停止复盘").into()).on_press(move || {
                        running.set(false);
                        if let Some(task) = task.replace(None) { task.cancel(); }
                    }))))
                .child(when(move || error.get().is_some(), move || text(move || error.get().unwrap_or_default()).typo(Type::Subhead).text_color(color::DANGER)))
        }))
        .into_element()
}

pub fn event_host() -> impl IntoElement {
    retained(
        || active().get().0,
        |panel| match panel {
            Panel::Manage(extension) => manager(extension),
            Panel::EditKind { extension, kind } => kind_form(extension, kind),
            Panel::Kinds => {
                let kinds = untracked(extensions::writable_kinds);
                sheet(
                    copy("Choose event", "选择事件").into(),
                    view().gap_2().children(kinds.into_iter().map(|kind| {
                        let title = quick_label(&kind);
                        let icon_ = kind_icon(&kind.kind.value);
                        row_button(move || choose(kind.clone()))
                            .gap_3()
                            .min_h(px(48.0))
                            .child(icon(icon_, 18.0, color::INK))
                            .child(text(title).typo(Type::Body).text_color(color::INK).flex_1())
                            .child(icon(Icon::ChevronRight, 14.0, color::MUTED))
                    })),
                    view(),
                )
            }
            Panel::Scale(kind) => {
                let title = format!("{} · {}", kind.kind.name, copy("Level", "程度"));
                sheet(
                    title,
                    view()
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .children((1_u8..=5).map(|n| {
                                    let selected = kind.clone();
                                    Btn::secondary()
                                        .label(move || n.to_string().into())
                                        .on_press(move || {
                                            close();
                                            log(&selected, EventValue::Scale(n));
                                        })
                                })),
                        )
                        .child(
                            view()
                                .flex_row()
                                .justify_between()
                                .child(
                                    text(copy("Mild", "轻微"))
                                        .typo(Type::Caption)
                                        .text_color(color::MUTED),
                                )
                                .child(
                                    text(copy("Severe", "剧烈"))
                                        .typo(Type::Caption)
                                        .text_color(color::MUTED),
                                ),
                        ),
                    view(),
                )
            }
            Panel::Detail(event) => {
                let value = event.value_label();
                let detail = event.clone();
                let title = copy("Event", "事件").into();
                sheet(
                    title,
                    view()
                        .gap_4()
                        .child(detail_kit::identity(
                            event_icon(event.value),
                            event.name.clone(),
                            format!(
                                "{} · {}",
                                s().short_date(event.day),
                                clock::time_label(event.at_ms)
                            ),
                        ))
                        .child(
                            text(if value.is_empty() {
                                copy("Recorded", "已记录").into()
                            } else {
                                value
                            })
                            .typo(Type::Display)
                            .text_color(color::INK),
                        )
                        .child(detail_kit::facts(
                            copy("Details", "详情"),
                            vec![
                                (
                                    copy("Time", "时间").into(),
                                    format!(
                                        "{} {}",
                                        s().short_date(event.day),
                                        clock::time_label(event.at_ms)
                                    ),
                                ),
                                (copy("Source", "来源").into(), event.extension_name.clone()),
                            ],
                        ))
                        .child(event_review_action(event.clone()))
                        .child(record_extensions(&event)),
                    detail_kit::delete_action(
                        || copy("Delete record", "删除记录").into(),
                        || false,
                        move || {
                            let record = detail.clone();
                            spawn(async move {
                                if crate::ui::confirm::destructive(
                                    copy("Delete record?", "删除记录？"),
                                    copy(
                                        "Only this event will be removed.",
                                        "只删除这条事件，不影响其他记录。",
                                    ),
                                    s().cancel,
                                    copy("Delete record", "删除记录"),
                                )
                                .await
                                {
                                    match extensions::remove_event(&record) {
                                        Ok(receipt) => {
                                            close();
                                            show_toast(
                                                copy("Deleted", "已删除"),
                                                Some((
                                                    s().undo.into(),
                                                    Rc::new(
                                                        move || match extensions::restore_event(
                                                            &receipt,
                                                        ) {
                                                            Ok(()) => show_toast(
                                                                copy("Restored", "已恢复"),
                                                                None,
                                                            ),
                                                            Err(error) => {
                                                                crate::ui::feedback::storage_error(
                                                                    error,
                                                                )
                                                            }
                                                        },
                                                    ),
                                                )),
                                            );
                                        }
                                        Err(e) => crate::ui::feedback::storage_error(e),
                                    }
                                }
                            });
                        },
                    ),
                )
            }
        },
    )
}

fn record_extensions(event: &EventRecord) -> AnyElement {
    let owner = event.extension_id.clone();
    let id = event.id.clone();
    let requested = active();
    super::record_slot(
        navi_extensions::Scope::Event {
            owner: owner.clone(),
            id: id.clone(),
        },
        move || {
            requested.try_get().is_some_and(|a| matches!(a.0, Some(Panel::Detail(current)) if current.extension_id==owner && current.id==id))
            && extensions::selected_event(&owner,&id).is_some()
        },
    )
}

fn review_row(stat: EventStat, from: Day) -> impl IntoElement {
    let unit = stat.unit_label();
    let delta = stat.current - stat.previous;
    let comparison = if delta == 0 {
        copy("Same as previous", "与上期持平").into()
    } else {
        format!("{}{delta:+}", copy("vs previous ", "比上期 "))
    };
    let quantity = matches!(
        stat.mounted.kind.value,
        ValueSpec::Quantity { .. } | ValueSpec::Duration { .. }
    );
    view()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    text(stat.mounted.kind.name)
                        .typo(Type::Headline)
                        .text_color(color::INK),
                )
                .child(
                    text(format!("{} {unit}", stat.current))
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::INK),
                ),
        )
        .child(stat.weekly.then(|| {
            view()
                .flex_row()
                .gap_1()
                .children(stat.daily.into_iter().enumerate().map(|(i, n)| {
                    let day = from.plus_days(i as i32);
                    let spoken = match n {
                        Some(n) => format!("{}: {n} {unit}", s().weekday_short(day)),
                        None => format!("{}: {}", s().weekday_short(day), copy("Not yet", "未到")),
                    };
                    view()
                        .flex_1()
                        .gap_1()
                        .items_center()
                        .child(
                            text(s().weekday_short(day))
                                .typo(Type::Caption)
                                .text_color(color::MUTED),
                        )
                        .child(
                            view()
                                .w_full()
                                .min_h(px(24.0))
                                .rounded(px(6.0))
                                .items_center()
                                .justify_center()
                                .bg(if n.is_some_and(|v| v > 0) {
                                    color::ACCENT_SOFT
                                } else {
                                    color::SURFACE_2
                                })
                                .opacity(if n.is_none() { 0.45 } else { 1.0 })
                                .accessible(true)
                                .label(spoken)
                                .child(n.filter(|value| quantity && (1..=99).contains(value)).map(
                                    |value| {
                                        text(value.to_string())
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::ACCENT_INK)
                                    },
                                )),
                        )
                }))
        }))
        .child(
            text(comparison)
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
}

pub fn event_review(from: Day, to: Day, previous_from: Day, previous_to: Day) -> AnyElement {
    dynamic(move || {
        let mut grouped: BTreeMap<String, (String, Vec<EventStat>)> = BTreeMap::new();
        let weekly = previous_to.days_since(previous_from) < 7;
        for stat in extensions::review_stats(from, to, previous_from, previous_to, weekly) {
            if !stat.mounted.kind.pinned && stat.current == 0 && stat.previous == 0 {
                continue;
            }
            grouped
                .entry(stat.mounted.extension_id.clone())
                .or_insert_with(|| (stat.mounted.extension_name.clone(), Vec::new()))
                .1
                .push(stat);
        }
        view()
            .gap_3()
            .children(grouped.into_iter().map(|(id, (name, stats))| {
                card()
                    .p_4()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(copy("Events", "事件"))
                                    .typo(Type::Headline)
                                    .text_color(color::INK),
                            )
                            .child(text(name).typo(Type::Caption).text_color(color::MUTED)),
                    )
                    .children(stats.into_iter().enumerate().map(|(i, stat)| {
                        view()
                            .gap_3()
                            .child((i > 0).then(|| hairline(0.0)))
                            .child(review_row(stat, from))
                    }))
                    .children(
                        (id == "events" && weekly)
                            .then(|| sleep_observation(from, to))
                            .flatten(),
                    )
            }))
            .into_element()
    })
    .into_element()
}

fn sleep_observation(from: Day, to: Day) -> Option<AnyElement> {
    let observation = extensions::headache_sleep_observation(from, to)?;
    let duration = |minutes: u32| {
        if is_zh() {
            format!("{} 小时 {:02} 分", minutes / 60, minutes % 60)
        } else {
            format!("{}h {:02}m", minutes / 60, minutes % 60)
        }
    };
    let a = duration(observation.headache_minutes);
    let b = duration(observation.other_minutes);
    let hd = observation.headache_days;
    let other = observation.other_days;
    let delta = observation
        .headache_minutes
        .abs_diff(observation.other_minutes);
    let delta = duration(delta);
    let comparison = match observation.headache_minutes.cmp(&observation.other_minutes) {
        std::cmp::Ordering::Less => {
            if is_zh() {
                format!("少 {delta}")
            } else {
                format!("{delta} less")
            }
        }
        std::cmp::Ordering::Greater => {
            if is_zh() {
                format!("多 {delta}")
            } else {
                format!("{delta} more")
            }
        }
        std::cmp::Ordering::Equal => copy("the same", "持平").into(),
    };
    let observation = if is_zh() {
        format!(
            "有头疼记录的 {hd} 天，前一晚平均睡眠 {a}；其余有睡眠记录的 {other} 天平均 {b}（{comparison}）。"
        )
    } else {
        format!(
            "On {hd} days with headache logs, sleep the night before averaged {a}; on {other} days with sleep data and no headache log, it averaged {b} ({comparison} on headache days)."
        )
    };
    Some(
        view()
            .gap_2()
            .child(hairline(0.0))
            .child(
                text(copy("Sleep and headache logs", "睡眠与头疼记录"))
                    .typo(Type::Headline)
                    .text_color(color::INK),
            )
            .child(text(observation).typo(Type::Body).text_color(color::BODY))
            .child(
                text(copy(
                    "Small sample · Garmin sleep data · observation only, not a causal finding.",
                    "小样本 · Garmin 睡眠数据 · 仅作观察，不代表因果。",
                ))
                .typo(Type::Caption)
                .text_color(color::MUTED),
            )
            .into_element(),
    )
}
