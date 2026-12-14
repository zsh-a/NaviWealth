//! One inspection surface for a memory, including its use and provenance.
use super::*;

pub(super) fn sheet(page: Page) -> impl IntoElement {
    let edit_next = signal(false);
    crate::ui::sheet::retained_after_close(
        move || page.detail.with(|m| m.as_ref().map(|m| m.id.clone())),
        move |_| {
            let close = move || {
                page.detail.set(None);
                page.error.set(None);
            };
            let paused = page.detail.with_untracked(|item| {
                page.paused
                    .with_untracked(|rows| item.as_ref().is_some_and(|m| rows.contains(m)))
            });
            let edit = move || {
                if let Some(m) = page.detail.get_untracked() {
                    page.input.set(m.text.clone());
                    page.editing.set(Some(m));
                    page.correction.set(false);
                    edit_next.set(true);
                    close();
                }
            };
            task_sheet(
                move || page.detail.with(Option::is_some),
                close,
                || SheetMode::Compact,
                sheet_header(
                    || copy("Memory details", "记忆详情").into(),
                    None,
                    || s().close.into(),
                    close,
                ),
                view()
                    .gap_2()
                    .child(dynamic(move || {
                        page.detail.get().map(|m| content(page, m, paused))
                    }))
                    .child(page.problem()),
                if paused {
                    Btn::primary()
                        .label(|| copy("View history", "查看历史").into())
                        .on_press(move || history(page))
                        .into_element()
                } else {
                    Btn::primary()
                        .label(|| copy("Edit memory", "编辑记忆").into())
                        .disabled(move || page.locked())
                        .on_press(edit)
                        .into_element()
                },
            )
            .into_element()
        },
        move || {
            if edit_next.get_untracked() {
                edit_next.set(false);
                page.open.set(true);
            }
        },
    )
}

fn history(page: Page) {
    page.inspecting.set(page.detail.get_untracked());
    page.detail.set(None);
    page.error.set(None);
}

pub(super) fn setting(
    title: &'static str,
    value: String,
    action: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    crate::ui::compact::row(action)
        .min_h(px(48.))
        .child(text(title).typo(Type::Body).text_color(color::ink()))
        .child(
            text(value)
                .flex_1()
                .min_w(px(0.))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .text_right(),
        )
        .child(icon(Icon::ChevronRight, 15., color::muted()))
}

#[derive(Clone, Copy)]
enum Policy {
    Scope,
    Preference,
    Expiry,
}

fn change(page: Page, field: Policy) {
    let Some(old) = page.detail.get_untracked() else {
        return;
    };
    let mut next = old.clone();
    let action = match field {
        Policy::Scope if old.thread.is_some() => {
            next.thread = None;
            copy("Use in all threads", "用于全部主题")
        }
        Policy::Scope => {
            next.thread = Some(
                assistant::selected_thread().unwrap_or_else(|| assistant::MAIN_THREAD_ID.into()),
            );
            copy("Only this thread", "仅当前主题")
        }
        Policy::Expiry if old.through.is_some() => {
            next.through = None;
            copy("Remove expiry", "取消有效期")
        }
        Policy::Expiry => {
            next.through = Some(clock::today().plus_days(6));
            copy("Keep for 7 days", "仅使用 7 天")
        }
        Policy::Preference if old.rule.is_none() => {
            next.preference = !old.preference;
            return apply(page, old, next);
        }
        Policy::Preference => {
            next.preference = false;
            next.rule = None;
            copy("Remove default", "移除默认规则")
        }
    };
    let description = format!(
        "{}\n{} → {}",
        old.text,
        studio::memory_scope(&old),
        studio::memory_scope(&next)
    );
    let answer = alert_dialog()
        .title(action)
        .description(description)
        .action("apply", action)
        .cancel("cancel", s().cancel)
        .show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|a| a.action.as_deref() == Some("apply"))
        {
            apply(page, old, next);
        }
    });
}

fn apply(page: Page, old: Memory, next: Memory) {
    let result = assistant::set_memory_policy(&old, next.thread, next.through, next.preference);
    if result.is_ok() {
        if list::expired(&old) && next.through.is_none() {
            page.close_search();
            page.detail.try_set(None);
            page.inactive.try_set(false);
        } else {
            page.detail
                .try_set(assistant::memories().into_iter().find(|m| m.id == old.id));
        }
    }
    report(page.error, result);
}

fn content(page: Page, m: Memory, paused: bool) -> View {
    let mut body = view().gap_1().child(
        text(m.text.clone())
            .typo(Type::Headline)
            .text_color(color::ink()),
    );
    if let Some(rule) = &m.rule {
        body = body.child(
            text(rule.label())
                .typo(Type::Subhead)
                .text_color(color::accent_ink()),
        );
    }
    let usage = match assistant::memory_usage(&m) {
        Ok((n, Some(day))) => {
            let day = s().axis_date(day, true);
            if s().lang == Lang::Zh {
                format!("本版本已使用 {n} 次 · 最近使用 {day}")
            } else {
                format!("Used in {n} turns · Last used {day}")
            }
        }
        Ok(_) => copy("No uses in saved chats", "尚未在已保存的对话中使用").into(),
        Err(e) => e,
    };
    body = body
        .child(text(usage).typo(Type::Caption).text_color(color::muted()))
        .child(view().pt_2().child(hairline(0.)));
    if paused {
        body = body
            .child(
                text(copy(
                    "Paused · Restore a version to use it again.",
                    "已暂停使用，可从历史中恢复。",
                ))
                .typo(Type::Body)
                .text_color(color::muted())
                .py_2(),
            )
            .child(
                text(studio::memory_scope(&m))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            );
    } else {
        let expires = match m.through {
            None => copy("No expiry", "长期有效").into(),
            Some(d) if list::expired(&m) => {
                format!("{} · {}", copy("Expired", "已过期"), s().axis_date(d, true))
            }
            Some(d) => s().axis_date(d, true),
        };
        for (label, value, field) in [
            (
                copy("Scope", "使用范围"),
                studio::memory_topic(&m),
                Policy::Scope,
            ),
            (copy("Expires", "有效期"), expires, Policy::Expiry),
        ] {
            body = body.child(
                setting(label, value, move || change(page, field)).disabled(move || page.locked()),
            );
        }
        let label = copy("Preference", "个人偏好");
        if m.rule.is_some() {
            body = body.child(
                setting(
                    label,
                    copy("Default rule", "默认规则").into(),
                    move || change(page, Policy::Preference),
                )
                .disabled(move || page.locked()),
            );
        } else {
            let checked = m.preference;
            body = body.child(crate::ui::toggle::bound_switch(
                move || checked,
                move |_| {
                    if !page.locked() {
                        change(page, Policy::Preference);
                    }
                },
                move || label.into(),
            ));
        }
    }
    let source = m
        .source_session
        .as_deref()
        .and_then(assistant::thread_title_for_segment);
    body = body.child(hairline(0.));
    let label = copy("Source", "来源");
    if let (Some(name), Some(id)) = (source, m.source_session.clone()) {
        body = body.child(
            setting(label, name, move || {
                let result = assistant::select_segment(&id);
                if result.is_ok() {
                    page.detail.set(None);
                    // The directory opens memories above its already-mounted chat.
                    if let Some(index) = nav::open().iter().position(|r| *r == Route::Assistant) {
                        nav::truncate(index + 1);
                    } else {
                        nav::push(Route::Assistant);
                    }
                }
                report(page.error, result);
            })
            .disabled(assistant::busy),
        );
    } else {
        let value = if m.source_session.is_none() {
            copy("Added manually", "手动添加")
        } else {
            copy("Chat unavailable", "原对话不可用")
        };
        body = body.child(
            view()
                .flex_row()
                .items_center()
                .min_h(px(44.))
                .gap_2()
                .child(
                    text(label)
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(text(value).typo(Type::Subhead).text_color(color::muted())),
        );
    }
    if !paused {
        match memory::version_count(&m) {
            Ok(n) => {
                let count = if s().lang == Lang::Zh {
                    format!("{n} 个版本")
                } else if n == 1 {
                    "1 version".into()
                } else {
                    format!("{n} versions")
                };
                body = body.child(setting(copy("History", "记忆历史"), count, move || {
                    history(page)
                }));
            }
            Err(e) => body = body.child(text(e).typo(Type::Subhead).text_color(color::danger())),
        }
    }
    let mut actions = view()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_wrap();
    if !paused && !list::expired(&m) {
        actions = actions.child(
            Btn::ghost()
                .label(|| copy("Pause memory", "暂停使用").into())
                .disabled(move || page.locked())
                .on_press(move || history::confirm(page, None)),
        );
    }
    body.child(hairline(0.)).child(
        actions.child(
            crate::ui::compact::row(move || {
                let old = m.clone();
                delete_confirmation(
                    copy("Delete this memory?", "删除这条记忆？"),
                    history::forget_notice(&old),
                    move || {
                        assistant::delete_memory(&old)?;
                        page.detail.try_set(None);
                        if paused {
                            page.refresh_paused();
                        }
                        if page.paused.with_untracked(Vec::is_empty)
                            && !assistant::memories().iter().any(list::expired)
                        {
                            page.inactive.try_set(false);
                        }
                        Ok(())
                    },
                    page.error,
                );
            })
            .disabled(move || page.locked())
            .px_3()
            .child(
                text(copy("Delete memory", "永久删除"))
                    .typo(Type::Body)
                    .text_color(color::danger()),
            ),
        ),
    )
}
