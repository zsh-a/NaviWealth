//! Local reports use native journal typography and disclose their exact rows.
//! No model request is started by a selection, drill-down, or saved routine.
use super::{DisplayRow, copy, report, work};
use crate::{
    features::{assistant, assistant::model::Memory},
    i18n::s,
    infrastructure::clock,
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color,
        field::{field, text_input},
        icon,
        segmented::{Segment, segmented},
        surface::{hairline, row_button},
        toast::show_toast,
    },
};
use navi_finance::currency::Currency;
use nsh_base::alert_dialog;
use nsh_core::{element::NavPage, prelude::*};
use serde_json::json;
use work::{Dimension, Exhibit, Plan, Report, Request, Total};

pub(super) fn open() {
    dismiss_keyboard();
    let w = work::workspace();
    nav::push(if w.plan.is_some() {
        Route::Commands
    } else if w.pause_memory && work::draft().lens.is_none() {
        Route::SavedMemories(None)
    } else {
        Route::LocalAnalysis
    });
}
fn show(result: Result<(), String>) {
    if let Err(reason) = result {
        show_toast(reason, None);
    }
}
fn finish(result: Result<(), String>) {
    crate::ui::haptics::outcome(result.is_ok());
    match result {
        Ok(()) => {
            dismiss_keyboard();
            nav::pop();
            if !matches!(nav::open().last(), Some(Route::Assistant)) {
                nav::push(Route::Assistant);
            }
        }
        Err(e) => show_toast(e, None),
    }
}
fn action(title: String, press: impl Fn() + 'static) -> impl IntoElement {
    Btn::ghost()
        .size(Size::Small)
        .label(move || title.clone().into())
        .on_press(press)
        .min_h(px(48.))
}
fn heading(label: &'static str) -> impl IntoElement {
    text(label).typo(Type::Headline).text_color(color::ink())
}
fn note(label: String) -> impl IntoElement {
    text(label)
        .typo(Type::Caption)
        .text_color(color::muted())
        .tabular_nums()
}
fn choice(
    label: String,
    chosen: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(press)
        .px_0()
        .min_h(px(48.))
        .child(
            text(label)
                .typo(Type::Body)
                .text_color(color::ink())
                .flex_1()
                .min_w(px(0.)),
        )
        .child(dynamic(move || {
            if chosen() {
                icon(Icon::Check, 18., color::accent_ink())
            } else {
                icon(Icon::Minus, 18., color::muted())
            }
        }))
}
mod skills;
pub(super) use skills::{command_sheet, improve_prompt};
pub(crate) mod views;

pub(super) fn context_bar(error: Signal<Option<String>>) -> impl IntoElement {
    let ws = assistant::reads().workspace;
    let context = computed(work::draft);
    view()
        .gap_1()
        .child(dynamic(move || context.get().skill.map(skills::active)))
        .child(when(
            move || context.with(|w| !w.references.is_empty()),
            move || {
                crate::ui::surface::form_scroll()
                    .max_h(px(104.))
                    .child(dynamic(move || {
                        view()
                            .gap_1()
                            .children(context.get().references.into_iter().map(move |lens| {
                                let label = lens.title();
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .pl_3()
                                    .rounded(px(crate::ui::theme::radius::FIELD))
                                    .bg(color::accent_soft())
                                    .child(icon(Icon::Link, 15., color::accent_ink()))
                                    .child(
                                        text(label)
                                            .typo(Type::Subhead)
                                            .text_color(color::accent_ink())
                                            .number_of_lines(2)
                                            .flex_1(),
                                    )
                                    .child(
                                        {
                                            let title = lens.title();
                                            IconBtn::new(Icon::Close, move || {
                                                format!(
                                                    "{} · {title}",
                                                    copy("Remove reference", "移除引用")
                                                )
                                                .into()
                                            })
                                            .disabled(assistant::busy)
                                        }
                                        .on_press(
                                            move || {
                                                report(
                                                    error,
                                                    work::edit_draft(|w| {
                                                        w.references.retain(|r| r != &lens)
                                                    }),
                                                )
                                            },
                                        ),
                                    )
                            }))
                    }))
            },
        ))
        .child(dynamic(move || {
            let w = ws.get();
            let lens = context.get().lens;
            if lens.is_none() && !w.pause_memory && w.plan.is_none() {
                return None;
            }
            let mut parts = Vec::new();
            if let Some(l) = &lens {
                parts.push(l.title());
            }
            if let Some(p) = &w.plan {
                let summary = if let Some(next) = p.steps.get(p.done) {
                    format!("{}/{} · {}", p.done, p.steps.len(), next.title())
                } else {
                    format!("{} · {}", p.title, copy("Complete", "已完成"))
                };
                parts.insert(0, summary);
            }
            if w.pause_memory {
                parts.push(copy("Memory paused", "记忆已暂停").into());
            }
            let label = parts.join(" · ");
            Some(
                view()
                    .flex_row()
                    .items_center()
                    .rounded(px(crate::ui::theme::radius::FIELD))
                    .bg(color::accent_soft())
                    .pl_2()
                    .pr_1()
                    .child(
                        row_button(open)
                            .px_1()
                            .min_h(px(48.))
                            .flex_1()
                            .min_w(px(0.))
                            .gap_2()
                            .child(icon(Icon::Chart, 17., color::accent_ink()))
                            .child(
                                text(label)
                                    .typo(Type::Subhead)
                                    .text_color(color::accent_ink())
                                    .number_of_lines(2)
                                    .flex_1()
                                    .min_w(px(0.)),
                            )
                            .child(icon(Icon::ChevronRight, 14., color::muted()))
                            .test_id("assistant-scope"),
                    )
                    .child(
                        w.plan
                            .as_ref()
                            .filter(|p| {
                                p.done < p.steps.len()
                                    && !p.unmet()
                                    && p.prerequisite().is_none_or(|cp| cp.leader.is_some())
                            })
                            .map(|_| {
                                Btn::inline()
                                    .label(|| copy("Continue", "继续").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || report(error, work::advance()))
                                    .test_id("continue-in-thread")
                            }),
                    )
                    .child(lens.map(|lens| {
                        IconBtn::new(Icon::Close, || copy("Remove context", "移除上下文").into())
                            .disabled(assistant::busy)
                            .on_press(move || {
                                let text = assistant::composer_text();
                                if lens.source == "review"
                                    && !lens.selection.is_empty()
                                    && let Some(clean) = text.strip_suffix(&lens.selection)
                                    && let Err(e) =
                                        assistant::set_composer(clean.trim_end().to_owned())
                                {
                                    error.set(Some(e));
                                    return;
                                }
                                report(error, work::edit_draft(|w| w.lens = None));
                            })
                    })),
            )
        }))
}

impl work::Spending {
    fn summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(category) = &self.category {
            parts.push(crate::features::records::record_labels::category_label(
                category,
            ));
        }
        if let Some(name) = &self.merchant {
            parts.push(format!("{} · {name}", copy("Merchant", "商家")));
        }
        if !self.filter.is_empty() {
            parts.push(format!("{} {}", copy("Matching", "包含"), self.filter));
        }
        if !self.exclude.is_empty() {
            parts.push(format!("{} {}", copy("Excluding", "排除"), self.exclude));
        }
        if self.omit_largest {
            parts.push(copy("Largest expense omitted per period", "各期排除最大一笔").into());
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

mod routines;
mod steps;
mod workspace;
pub(crate) use workspace::{analysis_page, commands_page};

pub(super) fn memory_topic(m: &Memory) -> String {
    m.thread
        .as_ref()
        .map(|id| {
            assistant::thread_list()
                .into_iter()
                .find(|t| t.id == *id)
                .map(|t| {
                    if t.main {
                        super::title().into()
                    } else {
                        t.title
                    }
                })
                .unwrap_or_else(|| copy("Deleted topic", "主题已删除").into())
        })
        .unwrap_or_else(|| copy("All threads", "全部主题").into())
}

pub(super) fn memory_scope(m: &Memory) -> String {
    let topic = memory_topic(m);
    let topic = if let Some(rule) = &m.rule {
        format!("{} · {topic}", rule.label())
    } else if m.preference {
        format!("{} · {topic}", copy("Preference", "偏好"))
    } else {
        topic
    };
    match m.through {
        None => topic,
        Some(day) => format!(
            "{topic} · {} {day}",
            if day < clock::today() {
                copy("Expired", "已过期")
            } else {
                copy("Through", "截至")
            }
        ),
    }
}

pub(super) fn content(message: ReadSignal<DisplayRow>) -> impl IntoElement {
    let meta = computed(move || {
        message.with(|r| {
            (
                r.message.id.clone(),
                r.message.lens.clone(),
                r.message.recalled.clone(),
                r.message
                    .turn_context
                    .as_ref()
                    .map(|s| s.notes.clone())
                    .unwrap_or_default(),
                r.message.exhibit.clone(),
                r.historical,
            )
        })
    });
    dynamic(move || {
        let (id, lens, recalled, shared, exhibit, history) = meta.get();
        if let Some(item) = exhibit {
            return Some(match *item {
                Exhibit::Actions(items) => shortcuts(items).into_element(),
                Exhibit::Skill(skill) => skills::preview(id, skill, None, history).into_element(),
                Exhibit::SkillChange(change) => {
                    skills::preview(id, change.next.clone(), Some(*change), history).into_element()
                }
                Exhibit::Goals(card) if card.receipt == work::CardReceipt::Dismissed => {
                    return None;
                }
                Exhibit::Goals(card) => {
                    crate::features::goals::ui::proposal(id, card, history).into_element()
                }
                Exhibit::View(board) => views::card(board, history).into_element(),
                Exhibit::Portfolio(p) => reports::portfolio(*p).into_element(),
                Exhibit::Report(r) | Exhibit::HealthOverview(r) => {
                    analysis(r, history).into_element()
                }
                Exhibit::Edit(e) if e.receipt == work::EditState::Discarded => return None,
                Exhibit::Edit(e) => edits(id, e, history).into_element(),
                Exhibit::Reminder(c) if c.receipt == work::CardReceipt::Dismissed => {
                    return None;
                }
                Exhibit::Reminder(c) => {
                    crate::features::reminders::ui::card(id, *c, history).into_element()
                }
            });
        }
        (lens.is_some() || !recalled.is_empty() || !shared.is_empty()).then(|| {
            view()
                .items_end()
                .pt_1()
                .child(lens.map(|l| note(l.title())))
                .child((!shared.is_empty()).then(|| {
                    action(
                        copy("Shared observations", "已附带的数据").into(),
                        move || {
                            let _dialog = alert_dialog()
                                .title(copy("Shared observations", "已附带的数据"))
                                .description(shared.join("\n\n"))
                                .cancel("close", s().close)
                                .show();
                        },
                    )
                }))
                .child((!recalled.is_empty()).then(|| {
                    action(
                        format!(
                            "{} · {}",
                            copy("Memories retrieved", "已检索记忆"),
                            recalled.len()
                        ),
                        move || {
                            let mut items = assistant::memories()
                                .into_iter()
                                .filter(|m| recalled.iter().any(|id| id == m.receipt_id()))
                                .map(|m| m.text)
                                .collect::<Vec<_>>();
                            if items.len() < recalled.len() {
                                items.push(format!(
                                    "{} · {}",
                                    copy("Changed or deleted", "已变更或删除"),
                                    recalled.len() - items.len()
                                ));
                            }
                            let answer = alert_dialog()
                                .title(copy("Retrieved memories", "本次检索的记忆"))
                                .description(items.join("\n\n"))
                                .action("manage", copy("Manage", "管理"))
                                .cancel("close", s().close)
                                .show();
                            spawn(async move {
                                if answer.await.ok().and_then(|a| a.action).as_deref()
                                    == Some("manage")
                                {
                                    nav::push(Route::SavedMemories(None));
                                }
                            });
                        },
                    )
                }))
                .into_element()
        })
    })
}

mod reports;
use reports::analysis;
mod edits;
use edits::edits;

pub(crate) mod insights;
pub(super) mod thread_memory;
/// What the owner pinned to Today.
pub(crate) fn today_view() -> impl IntoElement {
    view()
        .child(crate::features::goals::ui::today())
        .child(views::today())
        .child(skills::today())
}

fn shortcuts(items: Vec<crate::app::actions::Shortcut>) -> impl IntoElement {
    crate::ui::surface::card().children(items.into_iter().enumerate().map(|(index, item)| {
        let label = item.label();
        view().child((index > 0).then(|| hairline(0.0))).child(
            row_button(move || {
                dismiss_keyboard();
                show(item.open());
            })
            .test_id(&format!("assistant-action-{index}"))
            .child(
                text(label)
                    .typo(Type::Body)
                    .text_color(color::accent_ink())
                    .flex_1()
                    .min_w(px(0.)),
            )
            .child(icon(Icon::ChevronRight, 16., color::muted())),
        )
    }))
}
