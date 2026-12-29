//! Message actions never execute a previous model turn or replay a tool.
use super::*;

pub(super) fn copy_text(value: String) {
    drop(set_clipboard_text(value));
    crate::ui::toast::show_toast(copy("Copied", "已复制"), None);
}

pub(super) fn fold(id: &str, folded: bool) -> Result<(), String> {
    if assistant::busy() {
        return Err(copy("Wait for the reply", "请等待回复完成").into());
    }
    let mut session = assistant::current().ok_or("session_missing")?;
    let message = session
        .messages
        .iter_mut()
        .find(|m| m.id == id)
        .ok_or("message_missing")?;
    message.folded = folded;
    assistant::local(|c| assistant::store::save_session(c, &session))?;
    assistant::publish(session);
    Ok(())
}
fn draft(content: String, branch: bool) -> Result<(), String> {
    let current = assistant::composer_text();
    let content = if branch || current.is_empty() {
        content
    } else {
        format!("{current}\n{content}")
    };
    assistant::conversation::validate_composer(&content)?;
    if branch {
        assistant::new_topic()?;
    }
    assistant::set_composer(content)
}

pub(super) fn menu(
    row: ReadSignal<DisplayRow>,
    messages: ThreadView,
    tools: ComposerTools,
    error: Signal<Option<String>>,
) {
    let item = row.get_untracked();
    let value = item.message.text.clone();
    if value.is_empty() {
        return;
    }
    crate::ui::haptics::selection();
    let user = item.message.role == Role::User;
    let owner = messages.rows.with_untracked(|rows| {
        let index = rows
            .iter()
            .position(|r| r.segment_id == item.segment_id && r.message.id == item.message.id)?;
        rows[..=index]
            .iter()
            .rev()
            .take_while(|r| r.segment_id == item.segment_id)
            .find(|r| r.message.role == Role::User)
            .map(|r| r.message.clone())
    });
    let selection = use_context::<TextSelection>()
        .expect("conversation selection")
        .0;
    let mut sources = Vec::new();
    let mut memories = Vec::new();
    if let Some(owner) = &owner {
        sources.extend(owner.references.iter().map(work::Lens::title));
        if let Some(lens) = &owner.lens {
            sources.push(lens.title());
        }
        if let Some(day) = owner.record_day {
            sources.push(record_date_label(day));
        }
        if let Some(selection) = &owner.turn_context {
            sources.extend_from_slice(&selection.notes);
        }
        for source in &owner.retrieved {
            use assistant::model::ContextSource;
            sources.push(match source {
                ContextSource::Skill(run) => {
                    let Some(source) = &run.source else { continue };
                    format!(
                        "{} · {} v{}",
                        copy("Command", "指令"),
                        run.title,
                        source.version
                    )
                }
                ContextSource::RecordRange(span) => {
                    format!("{} · {}", copy("Records", "记录"), span.label())
                }
                ContextSource::Metrics { span, metrics } => format!(
                    "{} · {}",
                    span.label(),
                    metrics
                        .iter()
                        .map(|m| m.title())
                        .collect::<Vec<_>>()
                        .join("、")
                ),
                ContextSource::Insights(day) => {
                    format!("{} · {day}", copy("Local insights", "本机洞察"))
                }
                ContextSource::Goal { id, revision } => {
                    let Some(goal) = crate::features::goals::all().ok().and_then(|goals| {
                        goals
                            .into_iter()
                            .find(|g| &g.id == id && g.revision == *revision)
                    }) else {
                        continue;
                    };
                    if !goal.plan.active(clock::today()) || !goal.plan.spec.available() {
                        continue;
                    }
                    format!(
                        "{} · {} · v{revision}",
                        copy("Goal", "目标"),
                        goal.plan.label()
                    )
                }
                ContextSource::Records(kind, day) => {
                    format!("{} · {} · {day}", copy("Checked", "已查询"), kind.label())
                }
            });
        }
        if !owner.recalled.is_empty() {
            memories.extend(
                assistant::memories()
                    .into_iter()
                    .filter(|m| owner.recalled.iter().any(|id| id == m.receipt_id()))
                    .map(|m| (m.revision, m.text)),
            );
        }
    }
    let skill = owner
        .as_ref()
        .and_then(|m| m.skill.as_ref()?.source.as_ref())
        .and_then(|source| {
            work::workspace()
                .skills
                .iter()
                .find(|s| s.id == source.id)
                .cloned()
        });
    let mut sheet = Actions::new(copy("Message", "消息"))
        .action("copy", copy("Copy", "复制全文"))
        .action("select", copy("Select text", "选择文字"));
    if !sources.is_empty() || !memories.is_empty() {
        sheet = sheet.action("sources", copy("Shared context", "查看引用内容"));
    }
    if assistant::can_compose() && !assistant::busy() {
        sheet = sheet.action("quote", copy("Quote", "引用回复"));
        if !item.historical
            && item.message.role == Role::Assistant
            && owner.as_ref().is_some_and(|m| !m.text.trim().is_empty())
        {
            let label = if skill.is_some() {
                copy("Improve this command", "改进此指令")
            } else {
                copy("Draft a command", "生成常用指令草稿")
            };
            sheet = sheet.action("skill", label);
        }
        if user {
            sheet = sheet
                .action("edit", copy("Edit as draft", "重新编辑"))
                .action("save-command", copy("Save as command", "保存为常用指令"));
        }
    }
    if !assistant::busy() {
        sheet = sheet.action("branch", copy("Continue in a new topic", "引用到新专题"));
        if item.message.role == Role::Assistant
            && owner
                .as_ref()
                .is_some_and(|m| !m.text.is_empty() && m.images.is_empty())
        {
            sheet = sheet.action(
                "retry",
                copy("Ask again in a new topic", "在新专题重新提问"),
            );
        }
        sheet = sheet.action("memory", copy("Save as memory…", "存为记忆…"));
    }
    if !item.historical
        && !assistant::busy()
        && item.message.role != Role::Tool
        && item.message.capture_id.is_none()
    {
        sheet = sheet.action("hide", copy("Hide message text", "隐藏消息正文"));
    }
    let answer = sheet.show();
    spawn(async move {
        let Ok(action) = answer.await else {
            return;
        };
        match action {
            "hide" => report(error, fold(&item.message.id, true)),
            "copy" => copy_text(value),
            "save-command" => selection.set(Some(Selection::Command(value))),
            "select" => selection.set(Some(Selection::Text(value))),
            "sources" => selection.set(Some(Selection::Sources { sources, memories })),
            "skill" => {
                let mut prompt=match skill {
                    Some(skill)=>studio::improve_prompt(&skill),
                    None=>copy("Turn this request and my feedback into a reusable command. Keep one-off details out and preview the instructions.",
                        "把这次请求和我的反馈提炼为可复用指令，去掉仅适用于本次的细节，先给我预览指令。").to_owned(),
                };
                if let Some(m) = owner {
                    prompt.push_str(copy("\nOriginal request: ", "\n原始请求："));
                    prompt.push_str(&m.text);
                }
                let result = work::start_question(prompt);
                if result.is_ok() {
                    tools.focus.focus();
                }
                report(error, result);
            }
            "memory" => {
                let confirm = alert_dialog()
                    .title(copy("Save memory?", "保存为记忆？"))
                    .description(copy(
                        "Saved memories may be used in later conversations.",
                        "之后的对话可以使用这条记忆。",
                    ))
                    .input(
                        nsh_base::AlertDialogInput::new()
                            .default_value(value)
                            .required(true),
                    )
                    .action("save", copy("Save memory", "保存记忆"))
                    .cancel("cancel", s().cancel)
                    .show()
                    .await;
                if let Ok(r) = confirm
                    && r.action.as_deref() == Some("save")
                    && let Some(v) = r.value
                {
                    let result = assistant::save_memory(v.trim().to_owned(), None);
                    if result.is_ok() {
                        crate::ui::toast::show_toast(copy("Memory saved", "已保存记忆"), None);
                    }
                    report(error, result);
                }
            }
            "edit" | "quote" | "branch" | "retry" => {
                let fill = match action {
                    "retry" => owner.map(|m| m.text.clone()).unwrap_or_default(),
                    "edit" => value,
                    _ => format!("> {}\n\n", value.replace('\n', "\n> ")),
                };
                let mut branch = matches!(action, "branch" | "retry");
                if action == "edit"
                    && (!assistant::composer_text().is_empty()
                        || !assistant::attachments().is_empty()
                        || !work::draft().references.is_empty()
                        || assistant::composer_day().is_some())
                {
                    let confirm = alert_dialog()
                        .title(copy("Keep the current draft?", "保留当前草稿？"))
                        .description(copy(
                            "Edit this message in a new topic.",
                            "将在新专题中编辑这条消息。",
                        ))
                        .action("new", copy("New topic", "新建专题"))
                        .cancel("cancel", s().cancel)
                        .show()
                        .await;
                    if !confirm.is_ok_and(|v| v.action.as_deref() == Some("new")) {
                        return;
                    }
                    branch = true;
                }
                let result = draft(fill, branch);
                if result.is_ok() {
                    tools.focus.focus();
                }
                report(error, result);
            }
            _ => {}
        }
    });
}

#[derive(Clone, PartialEq)]
pub(super) enum Selection {
    Text(String),
    Command(String),
    Sources {
        sources: Vec<String>,
        memories: Vec<(String, String)>,
    },
}

#[derive(Clone, Copy)]
pub(super) struct TextSelection(pub Signal<Option<Selection>>);

pub(super) fn selection_sheet(value: Signal<Option<Selection>>) -> impl IntoElement {
    use crate::ui::sheet::{SheetMode, retained, sheet_header, task_sheet};
    let close = move || value.set(None);
    retained(
        move || value.get(),
        move |selection| {
            let (title, content, memories) = match selection {
                Selection::Command(text) => {
                    return studio::command_sheet(text, move || value.with(Option::is_some), close)
                        .into_element();
                }
                Selection::Text(text) => (copy("Select text", "选择文字"), text, Vec::new()),
                Selection::Sources { sources, memories } => (
                    copy("Shared context", "查看引用内容"),
                    sources.join("\n\n"),
                    memories,
                ),
            };
            let all = std::iter::once(&content)
                .chain(memories.iter().map(|(_, text)| text))
                .filter(|part| !part.is_empty())
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n\n");
            let body = view()
                .gap_2()
                .child((!content.is_empty()).then(|| {
                    text(content)
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .selectable(true)
                }))
                .children(memories.into_iter().map(|(revision, value)| {
                    crate::ui::surface::row_button(move || {
                        close();
                        nav::push(Route::SavedMemories(Some(revision.clone())));
                    })
                    .min_h(px(48.))
                    .gap_2()
                    .child(
                        text(value)
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_1(),
                    )
                    .child(icon(Icon::ChevronRight, 16., color::muted()))
                }));
            task_sheet(
                move || value.with(Option::is_some),
                close,
                || SheetMode::Detail,
                sheet_header(move || title.into(), None, || s().close.into(), close),
                body,
                Btn::tonal()
                    .label(|| copy("Copy all", "复制全文").into())
                    .on_press(move || {
                        copy_text(all.clone());
                        close();
                    }),
            )
            .into_element()
        },
    )
}
