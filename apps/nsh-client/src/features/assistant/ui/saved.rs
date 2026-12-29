//! Editing and scoping approved memories.
use super::*;
use crate::features::assistant::{memory, model::Memory};
use crate::ui::{
    sheet::{SheetMode, initial_focus, retained, sheet_header, task_sheet},
    surface::{form_scroll, row_button, viewport},
    toolbar::ToolbarIcon,
};
mod detail;
mod history;
mod list;

/// An approximate match only changes the choice offered to the owner.
pub(super) fn choose_update(
    text: &str,
    rule: Option<&assistant::MemoryRule>,
    save: impl FnOnce(Option<Memory>) + 'static,
) {
    let Some(old) = assistant::related_memory(text, rule) else {
        return save(None);
    };
    let answer = alert_dialog()
        .title(copy("Update a similar memory?", "更新相似记忆？"))
        .description(format!(
            "{}\n{}\n\n{}\n{}",
            if old.rule.is_some() && rule.is_none() {
                format!(
                    "{}\n{}",
                    studio::memory_scope(&old),
                    copy(
                        "Updating removes this default.",
                        "更新原记忆将移除这条默认规则。"
                    )
                )
            } else {
                studio::memory_scope(&old)
            },
            old.text,
            copy("New text", "新内容"),
            text
        ))
        .action("replace", copy("Update existing", "更新原记忆"))
        .action(
            "keep",
            copy("Save separately in all threads", "另存为全部主题记忆"),
        )
        .cancel("cancel", s().cancel)
        .show();
    spawn(async move {
        match answer.await.ok().and_then(|r| r.action).as_deref() {
            Some("replace") => save(Some(old)),
            Some("keep") => save(None),
            _ => {}
        }
    });
}

/// The one management page, opened by Settings or the History shortcut.
#[derive(Clone, Default, PartialEq)]
struct MemoryForm {
    input: String,
    editing: Option<Memory>,
    correction: bool,
}

#[derive(Clone, Copy)]
struct Page {
    inactive: Signal<bool>,
    searching: Signal<bool>,
    query: Signal<String>,
    lookup: history::Lookup,
    paused: Signal<Vec<Memory>>,
    detail: Signal<Option<Memory>>,
    inspecting: Signal<Option<Memory>>,
    error: Signal<Option<String>>,
    input: Signal<String>,
    editing: Signal<Option<Memory>>,
    correction: Signal<bool>,
    open: Signal<bool>,
}

impl Page {
    fn has_draft(self) -> bool {
        self.editing.with(Option::is_some) || self.input.with(|s| !s.is_empty())
    }

    fn show_draft(self) -> bool {
        !self.open.get() && self.has_draft()
    }

    fn locked(self) -> bool {
        assistant::busy() || self.has_draft()
    }

    fn refresh_paused(self) {
        match memory::revoked() {
            Ok(rows) => {
                self.paused.try_set(rows);
            }
            Err(e) => {
                self.error.try_set(Some(e));
            }
        }
    }

    fn close_editor(self) {
        dismiss_keyboard();
        self.open.set(false);
        if self.editing.with_untracked(|old| {
            self.input
                .with_untracked(|s| s.trim() == old.as_ref().map_or("", |m| &m.text))
        }) {
            self.input.set(String::new());
            self.editing.set(None);
            self.correction.set(false);
        }
        self.error.set(None);
    }

    fn close_search(self) {
        dismiss_keyboard();
        self.query.set(String::new());
        self.searching.set(false);
    }

    fn back(self) {
        self.error.set(None);
        if self.open.get_untracked() {
            self.close_editor();
        } else if self.detail.with_untracked(Option::is_some) {
            self.detail.set(None);
        } else if self.inspecting.with_untracked(Option::is_some) {
            self.inspecting.set(None);
            self.lookup.date.set(None);
        } else if self.searching.get_untracked() {
            self.close_search();
        } else if self.inactive.get_untracked() {
            self.inactive.set(false);
        } else {
            nav::pop();
        }
    }

    fn title(self) -> &'static str {
        if self.inspecting.with(Option::is_some) {
            copy("Memory history", "记忆历史")
        } else if self.inactive.get() {
            copy("Inactive memories", "已失效的记忆")
        } else {
            copy("Saved memories", "记忆")
        }
    }

    fn problem(self) -> impl IntoElement {
        when(
            move || self.error.with(Option::is_some),
            move || {
                text(move || self.error.get().unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(color::danger())
            },
        )
    }
}

pub(crate) fn memories_page(revision: Option<String>) -> NavPage {
    let in_chat = nav::open().iter().rev().nth(1) == Some(&Route::Assistant);
    let detail = revision.and_then(|id| {
        assistant::memories()
            .into_iter()
            .find(|m| m.receipt_id() == id)
    });
    // A dismissed sheet keeps its unsaved text in memory, never in storage.
    let form = global::<MemoryForm>();
    let previous = form.get_untracked();
    let page = Page {
        inactive: signal(false),
        searching: signal(false),
        query: signal(String::new()),
        lookup: history::Lookup::new(),
        paused: signal(Vec::new()),
        detail: signal(detail),
        inspecting: signal(None),
        error: signal(None),
        input: signal(previous.input),
        editing: signal(previous.editing),
        correction: signal(previous.correction),
        open: signal(false),
    };
    page.refresh_paused();
    effect(move || {
        form.set(MemoryForm {
            input: page.input.get(),
            editing: page.editing.get(),
            correction: page.correction.get(),
        });
    });
    let has_active = computed(|| assistant::memories().iter().any(|m| !list::expired(m)));
    let actions = dynamic(move || {
        if page.inspecting.with(Option::is_some) {
            return page.lookup.button().into_element();
        }
        if page.searching.get() || !(page.inactive.get() || has_active.get()) {
            return view().into_element();
        }
        let search = ToolbarIcon::new(Icon::Search, || copy("Search memories", "搜索记忆").into())
            .on_press(move || page.searching.set(true));
        view()
            .flex_row()
            .gap_2()
            .child(search)
            .child(when(
                move || !page.inactive.get() && !page.show_draft(),
                move || {
                    ToolbarIcon::new(Icon::Plus, || copy("Add memory", "添加记忆").into())
                        .on_press(move || page.open.set(true))
                        .disabled(assistant::busy)
                },
            ))
            .into_element()
    });
    nav_page()
        .title(move || SharedString::from(page.title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(move || page.back())
        .child(
            viewport()
                .child(top_bar(
                    move || page.title().into(),
                    move || page.back(),
                    Some(actions.into_element()),
                ))
                .child(when(
                    move || page.searching.get() && page.inspecting.with(Option::is_none),
                    move || {
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .child(crate::ui::field::search_field(
                                page.query,
                                "memory-search",
                                || copy("Search memories", "搜索记忆"),
                                copy("Search text or topic", "搜索内容或主题"),
                                true,
                                None::<fn()>,
                                move || page.query.set(String::new()),
                            ))
                    },
                ))
                .child(
                    form_scroll()
                        .test_id("settings-scroll")
                        .flex_1()
                        .min_h(px(0.0))
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_3()
                                .pb_safe_area_plus(px(24.0))
                                .gap_3()
                                .child(when(
                                    move || {
                                        in_chat
                                            && !page.inactive.get()
                                            && !page.searching.get()
                                            && page.inspecting.with(Option::is_none)
                                    },
                                    super::studio::thread_memory::controls,
                                ))
                                .child(when(
                                    move || {
                                        !page.inactive.get()
                                            && !page.searching.get()
                                            && page.inspecting.with(Option::is_none)
                                    },
                                    super::learning::panel,
                                ))
                                .child(when(
                                    move || !page.open.get() && page.detail.with(Option::is_none),
                                    move || page.problem(),
                                ))
                                .child(
                                    when(
                                        move || page.inspecting.with(Option::is_some),
                                        move || history::panel(page),
                                    )
                                    .otherwise(move || list::panel(page)),
                                ),
                        ),
                )
                .child(page.lookup.sheet())
                .child(detail::sheet(page))
                .child(editor(page)),
        )
}

fn effective_date(correction: Signal<bool>) -> impl IntoElement {
    dynamic(move || {
        let value = if correction.get() {
            copy("Correct original", "更正原来的记忆")
        } else {
            copy("From today", "从今天起")
        };
        detail::setting(copy("Effective date","生效时间"),value.into(),move || {
            let answer=alert_dialog()
                .title(copy("When does this change apply?","这次修改从何时生效？"))
                .description(copy(
                    "Start today if your situation changed. Correct the original if it was wrong from the start.",
                    "情况有变化，选「从今天起」。之前记错了，选「更正原来的记忆」，从原生效日起更正。",
                ))
                .action("today",copy("From today","从今天起"))
                .action("correct",copy("Correct original","更正原来的记忆"))
                .cancel("cancel",s().cancel).show();
            spawn(async move {
                if let Some(choice @ ("today" | "correct"))=answer.await.ok().and_then(|a|a.action).as_deref() {
                    correction.try_set(choice=="correct");
                }
            });
        }).into_element()
    })
}

fn discard(page: Page) {
    page.input.set(String::new());
    page.editing.set(None);
    page.correction.set(false);
    page.close_editor();
}

fn save(page: Page) {
    let text = page.input.get_untracked();
    let save = move |previous: Option<Memory>| {
        let result = match previous {
            Some(ref old) if page.correction.get_untracked() => memory::correct_memory(old, text),
            _ => assistant::save_memory(text, previous),
        };
        crate::ui::haptics::outcome(result.is_ok());
        match result {
            Ok(()) => {
                page.close_search();
                discard(page);
            }
            Err(problem) => page.error.set(Some(problem)),
        }
    };
    if let Some(old) = page.editing.get_untracked() {
        save(Some(old))
    } else {
        choose_update(&page.input.get_untracked(), None, save)
    }
}

fn editor(page: Page) -> impl IntoElement {
    let Page {
        input,
        editing,
        correction,
        open,
        ..
    } = page;
    let close = move || page.close_editor();
    let title = move || {
        if editing.with(Option::is_some) {
            copy("Edit memory", "编辑记忆").into()
        } else {
            copy("Add memory", "添加记忆").into()
        }
    };
    retained(
        move || open.get().then_some(()),
        move |_| {
            let focus = initial_focus();
            let changed = computed(move || {
                editing.with(|old| input.with(|s| s.trim() != old.as_ref().map_or("", |m| &m.text)))
            });
            let body = view()
                .gap_3()
                .child(field(
                    || copy("Memory text", "记忆内容"),
                    crate::ui::field::text_area(input)
                        .label(|| copy("Memory text", "记忆内容"))
                        .placeholder(|| copy("A preference or useful fact", "偏好或有用的信息"))
                        .min_h(px(112.))
                        .element_ref(&focus),
                ))
                .child(when(
                    move || editing.with(Option::is_some),
                    move || effective_date(correction),
                ))
                .child(dynamic(move || {
                    editing
                        .get()
                        .filter(|_| changed.get())
                        .and_then(|m| m.rule)
                        .map(|rule| {
                            let warning = copy(
                                "Editing the text removes this default.",
                                "修改内容后将移除这条默认规则。",
                            );
                            text(format!("{}\n{warning}", rule.label()))
                                .typo(Type::Subhead)
                                .text_color(color::muted())
                        })
                }))
                .child(page.problem());
            let footer = view()
                .gap_2()
                .child(
                    Btn::primary()
                        .label(|| copy("Save memory", "保存记忆").into())
                        .disabled(move || {
                            !changed.get()
                                || input.with(|s| s.trim().is_empty())
                                || assistant::busy()
                        })
                        .on_press_silent(move || save(page)),
                )
                .child(when(
                    move || changed.get(),
                    move || {
                        Btn::ghost()
                            .label(|| copy("Discard draft", "放弃草稿").into())
                            .on_press(move || discard(page))
                    },
                ));
            task_sheet(
                move || open.get(),
                close,
                || SheetMode::Compact,
                sheet_header(title, None, || s().close.into(), close),
                body,
                footer,
            )
            .into_element()
        },
    )
}

fn overlap_control(error: Signal<Option<String>>) -> impl IntoElement {
    let ignored = signal(Vec::<(String, String)>::new());
    let scanning = signal(false);
    Btn::ghost()
        .size(Size::Small)
        .label(move || {
            if scanning.get() {
                copy("Comparing…", "正在对比…").into()
            } else {
                copy("Check similar memories", "核对相似记忆").into()
            }
        })
        .disabled(move || scanning.get() || assistant::busy())
        .on_press(move || {
            scanning.set(true);
            error.set(None);
            spawn(async move {
                let pair = assistant::review_overlap(ignored.get_untracked()).await;
                scanning.set(false);
                let (new, old) = match pair {
                    Err(e) => {
                        error.set(Some(e));
                        return;
                    }
                    Ok(None) => {
                        crate::ui::toast::show_toast(
                            copy(
                                "No more similar memories in this thread.",
                                "当前主题没有其他相似记忆。",
                            ),
                            None,
                        );
                        return;
                    }
                    Ok(Some(pair)) => pair,
                };
                let answer = alert_dialog()
                    .title(copy(
                        "Possible overlap · deletion removes all versions",
                        "可能重复 · 删除将移除全部版本",
                    ))
                    .description(format!(
                        "{}\n\n{}\n{}\n\n{}\n{}",
                        studio::memory_scope(&new),
                        copy("Newer", "较新"),
                        new.text,
                        copy("Older", "较早"),
                        old.text
                    ))
                    .destructive("old", copy("Delete older", "删除较早的一条"))
                    .destructive("new", copy("Delete newer", "删除较新的一条"))
                    .cancel("keep", copy("Keep both", "都保留"))
                    .show();
                match answer.await.ok().and_then(|r| r.action).as_deref() {
                    Some("old") => report(error, assistant::resolve_overlap(&new, &old)),
                    Some("new") => report(error, assistant::resolve_overlap(&old, &new)),
                    Some("keep") => ignored.update(|list| list.push((new.id, old.id))),
                    _ => {}
                }
            });
        })
        .test_id("review-memories")
}
