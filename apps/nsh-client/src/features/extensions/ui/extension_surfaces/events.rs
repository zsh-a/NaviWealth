//! Native host mounts for declarative event kinds. Logging happens only from
//! a visible owner action. The same retained sheet serves value pickers and
//! saved record details.

use std::rc::Rc;

mod entry;
mod quick;
use entry::{entry_form, log};
pub use quick::{EventAction, quick_log};
pub(crate) use quick::{open_library, tracking_available};

use navi_extensions::{EventValue, ValueSpec};
use nsh_core::prelude::*;

use crate::{
    extension_host as extensions,
    extension_host::{EventRecord, MountedKind},
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::components::{detail_kit, rows},
    ui::{
        Btn, Icon, Type, Typo, chip, color,
        field::{field, note, number_input, text_input},
        icon,
        sheet::{SheetMode, retained, sheet_header, task_sheet},
        surface::{card, hairline, row_button},
        toast::show_toast,
        toggle::switch_row,
    },
};

#[derive(Clone, PartialEq)]
enum Panel {
    Kinds,
    Libraries,
    Scale(MountedKind),
    Detail(EventRecord),
    Manage(String),
    Entry(MountedKind, Option<Box<EventRecord>>),
    EditKind {
        extension: String,
        kind: Option<MountedKind>,
        from_page: bool,
        template: Option<navi_extensions::RecordKind>,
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
        ValueSpec::Scale => {
            crate::ui::haptics::selection();
            active().set(Active(Some(Panel::Scale(kind))));
        }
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
                .child(
                    text(event.name)
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                )
                .child(
                    text(event.extension_name)
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                ),
        )
        .child(
            text(value)
                .typo(Type::Headline)
                .tabular_nums()
                .text_color(color::ink())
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
    active().set(Active(Some(Panel::EditKind {
        extension,
        kind,
        template: None,
        from_page: false,
    })));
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
        SheetMode::Detail,
        copy("Event kinds", "事件类型").into(),
        view().gap_4()
            .child(text(copy("Kinds define what one tap records. Archive a kind to stop new logs; existing records stay in Records and Review.", "事件类型定义每次点击记录什么。归档类型会停止新增记录，历史仍保留在记录与回顾中。"))
                .typo(Type::Subhead).text_color(color::muted()))
            .child(dynamic(move || {
                let kinds = extensions::managed_kinds(&extension);
                if kinds.is_empty() {
                    return text(copy("No event kinds yet", "还没有事件类型")).typo(Type::Body).text_color(color::muted()).into_element();
                }
                card().children(kinds.into_iter().enumerate().map(|(i, kind)| {
                    let detail = format!("{} · {}", KindType::detail(&kind.kind.value), if kind.archived { copy("Archived", "已归档") } else if kind.kind.pinned { copy("Quick log", "快捷记录") } else { copy("All events", "全部事件") });
                    let glyph = kind_icon(&kind.kind.value);
                    let name = kind.kind.name.clone();
                    view().child((i > 0).then(|| hairline(16.0))).child(
                        row_button(move || edit_kind(kind.extension_id.clone(), Some(kind.clone())))
                            .min_h(px(62.0)).px_3().gap_3()
                            .child(icon(glyph, 20.0, color::ink()))
                            .child(view().flex_1().min_w(px(0.0)).gap_1()
                                .child(text(name).typo(Type::Body).text_color(color::ink()))
                                .child(text(detail).typo(Type::Caption).text_color(color::muted())))
                            .child(icon(Icon::ChevronRight, 16.0, color::muted()))
                    )
                })).into_element()
            })),
        Btn::primary().label(|| copy("Add event kind", "新增事件类型").into()).on_press(move || edit_kind(add_to.clone(), None)).w_full(),
    )
}

fn kind_form(
    extension: String,
    existing: Option<MountedKind>,
    template: Option<navi_extensions::RecordKind>,
    from_page: bool,
) -> AnyElement {
    let seed = existing.as_ref().map(|k| &k.kind).or(template.as_ref());
    let name = signal(seed.map(|k| k.name.clone()).unwrap_or_default());
    let kind_type = signal(
        seed.map(|k| KindType::from(&k.value))
            .unwrap_or(KindType::Occurrence),
    );
    let (initial_unit, initial_step) = match seed.map(|k| &k.value) {
        Some(ValueSpec::Quantity { unit, step }) => (unit.clone(), *step),
        Some(ValueSpec::Duration { step_minutes }) => (String::new(), *step_minutes),
        _ => (String::new(), 1),
    };
    let unit = signal(initial_unit);
    let step = signal(initial_step.to_string());
    let pinned = signal(existing.as_ref().map_or(!from_page, |k| k.kind.pinned));
    let archived = signal(existing.as_ref().is_some_and(|k| k.archived));
    let error = signal(None::<String>);
    let existing_spec = existing.as_ref().map(|k| k.kind.value.clone());
    let name_editable = existing.as_ref().is_none_or(|k| k.custom);
    let cancel_to = extension.clone();
    let back = move || {
        if from_page {
            close()
        } else {
            manage_event_kinds(cancel_to.clone())
        }
    };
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
            return false;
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
                        "Enter a valid whole number per tap.",
                        "请输入有效的快捷记录值。",
                    )
                    .into(),
                ));
                return false;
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
                return false;
            }
            extensions::add_owner_kind(&save_to, label, value, pinned.get_untracked())
        };
        let saved = result.is_ok();
        match result {
            Ok(()) if from_page => {
                close();
                if original.is_none() {
                    crate::shell::nav::pop();
                }
                show_toast(copy("Tracker saved", "已保存追踪项"), None);
            }
            Ok(()) => manage_event_kinds(save_to.clone()),
            Err(e) => error.set(Some(match e.as_str() {
                "an event kind already uses this name" => {
                    copy("A kind already uses this name.", "已有同名追踪项。").into()
                }
                "event kind limit reached" => copy(
                    "Event kind limit reached (12 custom kinds).",
                    "最多可创建 12 个自定义追踪项。",
                )
                .into(),
                _ => copy(
                    "Could not save the event kind. Reopen the editor and try again.",
                    "无法保存追踪项，请重新打开编辑器后重试。",
                )
                .into(),
            })),
        }
        saved
    };
    let title = if existing.is_some() {
        copy("Edit tracker", "编辑追踪")
    } else {
        copy("New tracker", "新建追踪")
    };
    let body =
        view()
            .gap_4()
            .child(if name_editable {
                field(
                    copy("Name", "名称"),
                    text_input(name)
                        .label(|| copy("Tracker name", "追踪名称"))
                        .max_length(40),
                )
                .into_element()
            } else {
                detail_kit::identity(
                    kind_icon(existing_spec.as_ref().unwrap()),
                    name.get_untracked(),
                    copy("Preset tracker", "预设追踪").into(),
                )
                .into_element()
            })
            .child(if let Some(spec) = existing_spec {
                view()
                    .gap_2()
                    .child(
                        text(KindType::detail(&spec))
                            .typo(Type::Headline)
                            .text_color(color::ink()),
                    )
                    .child(
                        text(copy(
                            "Type and unit stay fixed so saved values keep their meaning.",
                            "类型与单位固定，已保存的数值不会改变含义。",
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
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
                                copy("Amount per tap", "快捷记录值"),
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
                move || switch_row(pinned, || copy("Pin to Today", "固定到今天").into()),
            ))
            .child(
                existing
                    .is_some()
                    .then(|| switch_row(archived, || copy("Archive tracker", "归档追踪").into())),
            )
            .child(note(move || error.get().map(Into::into), || true));
    let actions = view()
        .gap_2()
        .child(
            Btn::primary()
                .label(|| copy("Save tracker", "保存追踪").into())
                .on_save(submit)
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
        || SheetMode::Compact,
        sheet_header(move || title.into(), None, || s().cancel.into(), back),
        body,
        actions,
    )
    .into_element()
}

fn sheet(
    mode: SheetMode,
    title: String,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> AnyElement {
    let state = active();
    task_sheet(
        move || state.with(|a| a.0.is_some()),
        close,
        move || mode,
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
    use crate::features::{assistant, settings::preferences as settings};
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
            crate::shell::nav::push(crate::shell::nav::Route::ModelSettings);
            return;
        };
        let selected = selected.clone();
        error.set(None);
        running.set(true);
        task.replace(Some(owner.run(|| spawn(async move {
            use assistant::access::{self,Access};
            let still_requested = || untracked(|| running.get() && matches!(active().get().0, Some(Panel::Detail(ref current)) if current == &selected));
            if untracked(||access::get(&account))==Access::Ask {
                let lines=snapshot.facts.iter().map(|f|format!("{}: {}",f.label,f.value)).collect::<Vec<_>>().join("\n");
                let answer=nsh_base::alert_dialog()
                    .title(copy("Send event review?","发送事件复盘？"))
                    .description(format!("{} · {}\n{} · v{}\n{} {} {}\n{lines}\n\n{}",account.normalized_base_url(),account.model,snapshot.source.name,snapshot.source.version,snapshot.event_name,snapshot.day,snapshot.time,copy(
                        "Allow this service to review selected events and period summaries. Change access in model settings.",
                        "允许此服务复盘所选事件及周期汇总，以后不再询问。可在模型设置中撤销。")))
                    .cancel("cancel",s().cancel)
                    .action("send",copy("Send review","发送复盘")).show().await;
                if !answer.is_ok_and(|answer|answer.action.as_deref()==Some("send")) || !still_requested()
                    || settings::ready_account().as_ref()!=Some(&account)
                    || untracked(||extensions::event_review_snapshot(&selected)).as_ref()!=Some(&snapshot){
                    running.try_set(false);return;
                }
                if access::set(&account,Access::Reviews).is_err(){
                    running.try_set(false);
                    error.try_set(Some(copy("Could not save model access.","无法保存模型授权。").into()));
                    return;
                }
            }
            match extensions::review_event(&selected, snapshot, account, still_requested).await {
                Ok(()) => {
                    running.try_set(false);
                    close();
                    crate::shell::nav::push(crate::shell::nav::Route::Assistant);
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
                    .child(icon(Icon::Conversation, 20.0, color::accent_ink()))
                    .child(view().flex_1().gap_1().min_w(px(0.0))
                        .child(text(|| if settings::ready_account().is_some() { copy("AI review", "AI 复盘") } else { copy("Set up model for AI review", "设置模型后复盘") }).typo(Type::Headline).text_color(color::ink()))
                        .child(text(copy("Selected event and granted context · one model request", "本次事件与已授权上下文 · 1 次模型请求")).typo(Type::Caption).text_color(color::muted())))
                    .child(icon(Icon::ChevronRight, 14.0, color::muted())))
                .child(when(move || running.get(), move || view().flex_row().items_center().gap_2()
                    .child(text(copy("Reviewing the event…", "正在复盘…")).typo(Type::Subhead).text_color(color::muted()).flex_1())
                    .child(Btn::tonal().label(|| copy("Stop review", "停止复盘").into()).on_press(move || {
                        running.set(false);
                        if let Some(task) = task.replace(None) { task.cancel(); }
                    }))))
                .child(when(move || error.get().is_some(), move || text(move || error.get().unwrap_or_default()).typo(Type::Subhead).text_color(color::danger())))
        }))
        .into_element()
}

pub fn event_host() -> impl IntoElement {
    retained(
        || active().get().0,
        |panel| match panel {
            Panel::Manage(extension) => manager(extension),
            Panel::EditKind {
                extension,
                kind,
                template,
                from_page,
            } => kind_form(extension, kind, template, from_page),
            Panel::Entry(kind, original) => entry_form(kind, original.map(|row| *row)),
            Panel::Libraries => quick::picker(),
            Panel::Kinds => {
                let kinds = untracked(extensions::writable_kinds);
                sheet(
                    SheetMode::Compact,
                    copy("Choose event", "选择事件").into(),
                    view().gap_2().children(
                        kinds
                            .into_iter()
                            .filter(|kind| !quick::is_tracker(kind))
                            .map(|kind| {
                                let title = quick_label(&kind);
                                let icon_ = kind_icon(&kind.kind.value);
                                row_button(move || choose(kind.clone()))
                                    .gap_3()
                                    .min_h(px(48.0))
                                    .child(icon(icon_, 18.0, color::ink()))
                                    .child(
                                        text(title)
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .flex_1(),
                                    )
                                    .child(icon(Icon::ChevronRight, 14.0, color::muted()))
                            }),
                    ),
                    view(),
                )
            }
            Panel::Scale(kind) => {
                let title = format!("{} · {}", kind.kind.name, copy("Level", "程度"));
                sheet(
                    SheetMode::Compact,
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
                                    text(copy("Low", "低"))
                                        .typo(Type::Caption)
                                        .text_color(color::muted()),
                                )
                                .child(
                                    text(copy("High", "高"))
                                        .typo(Type::Caption)
                                        .text_color(color::muted()),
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
                    SheetMode::Detail,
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
                            .text_color(color::ink()),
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
                        .child(crate::features::records::ui::gallery::editor(
                            "event",
                            event.id.clone(),
                        ))
                        .child(
                            untracked(extensions::writable_kinds)
                                .into_iter()
                                .find(|k| {
                                    k.extension_id == event.extension_id
                                        && k.kind.id == event.kind_id
                                })
                                .map(|kind| {
                                    let original = event.clone();
                                    Btn::secondary()
                                        .icon(Icon::Pencil)
                                        .label(|| copy("Edit record", "编辑记录").into())
                                        .on_press(move || {
                                            active().set(Active(Some(Panel::Entry(
                                                kind.clone(),
                                                Some(Box::new(original.clone())),
                                            ))))
                                        })
                                        .w_full()
                                }),
                        )
                        .child(event_review_action(event.clone()))
                        .child(record_extensions(&event))
                        .child(crate::ui::surface::hairline(0.0))
                        .child(detail_kit::delete_action(
                            || copy("Delete record", "删除记录").into(),
                            || false,
                            move || {
                                let record = detail.clone();
                                spawn(delete_record(record, true));
                            },
                        )),
                    view(),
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

async fn delete_record(record: EventRecord, close_detail: bool) {
    if crate::ui::confirm::destructive(
        copy("Delete record?", "删除记录？"),
        format!(
            "{} · {} {}",
            record.name,
            s().short_date(record.day),
            clock::time_label(record.at_ms)
        ),
        s().cancel,
        copy("Delete record", "删除记录"),
    )
    .await
    {
        match extensions::remove_event(&record) {
            Ok(receipt) => {
                if close_detail
                    && active().with_untracked(
                        |a| matches!(&a.0, Some(Panel::Detail(event)) if event.id == record.id),
                    )
                {
                    close();
                }
                show_toast(
                    copy("Deleted", "已删除"),
                    Some((
                        s().undo.into(),
                        Rc::new(move || match extensions::restore_event(&receipt) {
                            Ok(()) => show_toast(copy("Restored", "已恢复"), None),
                            Err(error) => crate::ui::feedback::storage_error(error),
                        }),
                    )),
                );
            }
            Err(e) => crate::ui::feedback::storage_error(e),
        }
    }
}

pub(crate) fn request_event_delete(record: EventRecord) {
    crate::shell::record_actions::confirm_delete(delete_record(record, false));
}

/// The package supplies defaults, never a committed kind or record.
#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum TrackingRequest {
    Create {
        template: Option<navi_extensions::RecordKind>,
    },
    Configure {
        kind: String,
    },
    Log {
        kind: String,
    },
    Record {
        id: String,
    },
}

pub(crate) fn tracking_sheet(extension: String, request: TrackingRequest) -> Result<(), String> {
    let lookup = |id: &str| {
        extensions::managed_kinds(&extension)
            .into_iter()
            .find(|k| k.kind.id == id)
            .ok_or("Tracker unavailable")
    };
    let panel = match request {
        TrackingRequest::Create { template } => {
            if let Some(seed) = &template {
                seed.check()?;
            }
            Panel::EditKind {
                extension,
                kind: None,
                template,
                from_page: true,
            }
        }
        TrackingRequest::Configure { kind } => {
            let selected = lookup(&kind)?;
            Panel::EditKind {
                extension,
                kind: Some(selected),
                template: None,
                from_page: true,
            }
        }
        TrackingRequest::Log { kind } => {
            let selected = lookup(&kind)?;
            if selected.archived {
                return Err("Tracker archived".into());
            }
            Panel::Entry(selected, None)
        }
        TrackingRequest::Record { .. } => return Err("Expected an editor request".into()),
    };
    active().set(Active(Some(panel)));
    Ok(())
}
