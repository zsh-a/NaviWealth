//! Owner-facing foreground suggestions. Scripts describe the idea; the host
//! displays and confirms the actual private-data operations.
use navi_extensions::PrivateRow;
use nsh_core::prelude::*;

use crate::{
    extension_host::runtime::{
        foreground,
        foreground::{Card, Change},
    },
    i18n::{catalog::copy, s},
    shell::{nav, nav::Tab},
    ui::{
        Btn, Icon, Type, Typo, Variant, color,
        field::note,
        icon,
        sheet::{SheetMode, retained, sheet_header, task_sheet},
        space,
        surface::{card, hairline},
        toast::show_toast,
    },
};

#[derive(Clone, Default, PartialEq)]
struct Selection(Option<u64>);

fn selected() -> Signal<Selection> {
    global::<Selection>()
}

pub(crate) fn review_open() -> bool {
    selected().with(|s| s.0.is_some())
}

fn today_visible() -> bool {
    nav::tab() == Tab::Today && nav::open().is_empty()
}

fn close() {
    selected().set(Selection(None));
}

fn open_review(ticket: u64) {
    if !today_visible() || crate::shell::record_actions::overlay_open() {
        return;
    }
    if foreground::card(ticket).is_some_and(|card| !card.changes.is_empty()) {
        selected().set(Selection(Some(ticket)));
    }
}

pub(super) fn host() -> AnyElement {
    let selection = selected();
    effect(move || {
        if let Some(ticket) = selection.get().0
            && (!today_visible() || foreground::card(ticket).is_none())
        {
            close();
        }
    });
    cleanup(move || {
        let _ = selection.try_set(Selection(None));
    });
    retained(move || selection.get().0, review_sheet).into_element()
}

pub(super) fn panel() -> AnyElement {
    view()
        .gap_3()
        .child(dynamic(|| {
            foreground::cards()
                .into_iter()
                .map(suggestion_card)
                .collect::<Vec<_>>()
        }))
        .into_element()
}

fn suggestion_card(proposal: Card) -> AnyElement {
    let ticket = proposal.ticket;
    card()
        .p(px(space::GUTTER))
        .gap_3()
        .test_id(&format!("foreground-card-{ticket}"))
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_3()
                .child(icon(Icon::Bolt, 20.0, color::muted()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(
                            text(proposal.title)
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(proposal.subtitle)
                                .typo(Type::Subhead)
                                .text_color(color::body()),
                        )
                        .child(
                            text(proposal.name)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .flex_wrap()
                .justify_end()
                .child(
                    Btn::ghost()
                        .label(|| copy("Dismiss", "知道了").into())
                        .on_press(move || {
                            if today_visible()
                                && !crate::shell::record_actions::overlay_open()
                                && let Err(error) = foreground::dismiss(ticket)
                            {
                                show_toast(error, None);
                            }
                        })
                        .test_id(&format!("foreground-dismiss-{ticket}")),
                )
                .children((!proposal.changes.is_empty()).then(|| {
                    Btn::tonal()
                        .label(|| copy("Review proposed changes", "查看建议变更").into())
                        .on_press(move || open_review(ticket))
                        .test_id(&format!("foreground-review-{ticket}"))
                }))
                .children(
                    (proposal.changes.is_empty() && proposal.can_open_page).then(|| {
                        Btn::tonal()
                            .label(|| copy("Open extension page", "打开扩展页面").into())
                            .on_press(move || {
                                if today_visible()
                                    && !crate::shell::record_actions::overlay_open()
                                    && let Some(card) = foreground::card(ticket)
                                    && let Err(error) = nav::open_extension_root(&card.extension)
                                {
                                    show_toast(error, None);
                                }
                            })
                    }),
                ),
        )
        .into_element()
}

fn review_sheet(ticket: u64) -> AnyElement {
    let Some(card) = foreground::card(ticket) else {
        close();
        return view().into_element();
    };
    let error = signal(None::<String>);
    let destructive = card.changes.iter().any(|change| change.after.is_none());
    task_sheet(
        move || selected().get().0 == Some(ticket),
        close,
        || SheetMode::Compact,
        sheet_header(
            || copy("Review extension changes","审核扩展变更").into(),
            None,
            || s().close.into(),
            close,
        ),
        view().gap_4()
            .child(text(card.title).typo(Type::Title).text_color(color::ink()))
            .child(text(card.name).typo(Type::Headline).text_color(color::body()))
            .child(text(copy("Only this extension’s private tables will change. Your native records will not be changed.","仅变更此扩展的私有数据表，不修改原生记录。")).typo(Type::Subhead).text_color(color::muted()))
            .children(card.changes.into_iter().enumerate().map(|(index,change)| change_view(index,change))),
        view().gap_2()
            .child(note(move||error.get().map(Into::into),||true))
            .child(Btn::new(if destructive { Variant::Danger } else { Variant::Primary })
                .label(|| copy("Apply changes","应用变更").into())
                .on_press(move || {
                    if selected().get_untracked().0 != Some(ticket) || !today_visible() { return; }
                    match foreground::accept(ticket) {
                        Ok(()) => {
                            close();
                            show_toast(copy("Extension data updated","扩展数据已更新"),None);
                        }
                        Err(problem) => { error.try_set(Some(problem)); }
                    }
                }).test_id("foreground-apply"))
    ).into_element()
}

fn values(title: &'static str, row: PrivateRow) -> AnyElement {
    view()
        .gap_1()
        .child(text(title).typo(Type::Caption).text_color(color::muted()))
        .children(row.values.into_iter().map(|(field, value)| {
            view()
                .gap_1()
                .child(text(field).typo(Type::Caption).text_color(color::muted()))
                .child(
                    text(value.to_string())
                        .typo(Type::Body)
                        .text_color(color::ink()),
                )
        }))
        .into_element()
}

fn change_view(index: usize, change: Change) -> AnyElement {
    let kind = match (&change.before, &change.after) {
        (None, Some(_)) => copy("Insert", "新增"),
        (Some(_), Some(_)) => copy("Update", "修改"),
        (Some(_), None) => copy("Delete", "删除"),
        _ => copy("No changes", "无变更"),
    };
    view()
        .gap_2()
        .child((index > 0).then(|| hairline(0.0)))
        .child(
            text(format!("{kind} · {}", change.table))
                .typo(Type::Headline)
                .text_color(if change.after.is_none() {
                    color::danger()
                } else {
                    color::body()
                }),
        )
        .child(
            text(change.id)
                .typo(Type::Caption)
                .text_color(color::muted()),
        )
        .children(
            change
                .before
                .map(|row| values(copy("Before", "变更前"), row)),
        )
        .children(change.after.map(|row| values(copy("After", "变更后"), row)))
        .into_element()
}
