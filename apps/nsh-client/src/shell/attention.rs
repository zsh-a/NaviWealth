//! The Today provider supplies only its own review actions. The shell joins
//! them to private reminders and extension publications without exposing the
//! other owners' titles, identities or callbacks to the provider.
use super::activity::{self, Job};
use crate::{
    extension_host::{self as extensions, HookCard, bridge::native_pages},
    features::{
        assistant::{
            studio::insights::{Finding, Kind, Target},
            ui::studio::insights,
        },
        extensions::ui::extension_surfaces,
        reminders,
    },
    i18n::{
        catalog::{copy, is_zh},
        s,
    },
    ui::{
        Icon, IconBtn, Type, Typo, color, icon,
        sheet::{self, SheetMode},
        surface::{group_face, inset_hairline, row_button},
        toast::show_toast,
    },
};
use navi_extensions::{Command, PageTab, Scope, TodayAction};
use nsh_core::prelude::*;
use std::rc::Rc;

#[derive(Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    target: TodayAction,
    label: String,
    subtitle: Option<String>,
}

#[derive(Clone, PartialEq)]
enum Item {
    Failed(Job, &'static str),
    Due(Rc<reminders::Due>),
    Review {
        task: Pending,
        id: &'static str,
        symbol: Icon,
    },
    Suggestion(Rc<extension_surfaces::Offer>),
    Import(Rc<HookCard>),
    Insight(Rc<Finding>),
}

impl Pending {
    /// The page can contribute review destinations, not arbitrary commands.
    /// The normal command gate still rechecks its scope and grants on tap.
    fn reviews(value: Option<String>) -> Vec<Item> {
        let Some(value) = value else {
            return Vec::new();
        };
        let Ok(tasks) = serde_json::from_str::<Vec<Self>>(&value) else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for task in tasks {
            let (id, symbol) = match task.target {
                TodayAction::StatementFile => ("extension-action-resume-statement", Icon::Receipt),
                TodayAction::StatementImport => ("extension-action-review-receipts", Icon::Receipt),
                TodayAction::ReviewDraft => ("extension-action-review-draft", Icon::Pencil),
                TodayAction::Records => ("extension-action-records", Icon::Pencil),
                TodayAction::Review => ("extension-action-review", Icon::Assistant),
                _ => continue,
            };
            if !task.label.trim().is_empty()
                && !rows
                    .iter()
                    .any(|row| matches!(row, Item::Review { id: previous, .. } if *previous == id))
            {
                rows.push(Item::Review { task, id, symbol });
            }
        }
        rows
    }
}

impl Item {
    fn key(&self) -> String {
        match self {
            Self::Failed(_, label) => (*label).into(),
            Self::Due(d) => format!("due:{}:{}", d.id, d.at),
            Self::Review { id, .. } => (*id).into(),
            Self::Suggestion(offer) => offer.key(),
            Self::Import(card) => format!(
                "import:{}:{}:{}",
                card.owner, card.receipt, card.suggestion.key
            ),
            Self::Insight(f) => format!("insight:{}", f.key()),
        }
    }

    fn caution(&self) -> bool {
        match self {
            Self::Failed(..) => true,
            Self::Suggestion(offer) => offer.caution,
            Self::Insight(f) => matches!(f.kind, Kind::Shortfall | Kind::Valuation),
            _ => false,
        }
    }

    fn priority(&self) -> u8 {
        match self {
            Self::Failed(..) => 0,
            Self::Due(_) => 1,
            Self::Review { task, .. } if task.target == TodayAction::Review => 7,
            Self::Review { .. } => 2,
            _ if self.caution() => 3,
            Self::Import(_) => 4,
            Self::Suggestion(_) => 5,
            Self::Insight(_) => 6,
        }
    }

    fn summary(&self) -> (&'static str, Icon, String, Option<String>) {
        match self {
            Self::Failed(_, label) => ("today-failure", Icon::Alert, (*label).into(), None),
            Self::Due(d) => {
                let meal = d.rule.meal_gap().is_some();
                let title = d.rule.heading();
                let detail =
                    (!meal && !d.text.is_empty() && d.text != title).then(|| d.text.clone());
                (
                    "today-reminder",
                    if meal { Icon::Utensils } else { Icon::Bell },
                    title,
                    detail,
                )
            }
            Self::Review { task, id, symbol } => {
                (id, *symbol, task.label.clone(), task.subtitle.clone())
            }
            Self::Suggestion(offer) => {
                let (symbol, title, detail) = offer.content();
                ("today-suggestion", symbol, title, Some(detail))
            }
            Self::Import(card) => (
                "today-import-check",
                Icon::Refresh,
                card.suggestion.title.clone(),
                None,
            ),
            Self::Insight(f) => (
                "today-insight",
                insights::symbol(f.kind),
                insights::headline(f),
                None,
            ),
        }
    }
}

type Page = Stored<(String, Scope)>;

#[derive(Clone, PartialEq)]
enum Selection {
    All,
    One { key: String, title: String },
}

/// The sheet's transition and modal lease must end before starting another
/// task. The callback belongs to the panel, never to a row being unmounted.
#[derive(Clone, Copy)]
pub(crate) struct Panel {
    selected: Signal<Option<Selection>>,
    next: Stored<Option<Box<dyn FnOnce()>>>,
}

impl Panel {
    pub(crate) fn focused(self) -> bool {
        self.selected
            .with_untracked(|s| matches!(s, Some(Selection::One { .. })))
    }

    pub(crate) fn leave(panel: Option<Self>, action: impl FnOnce() + 'static) {
        if let Some(panel) = panel {
            if panel.selected.with_untracked(Option::is_some) {
                panel.next.replace(Some(Box::new(action)));
                panel.selected.set(None);
            }
        } else {
            action();
        }
    }
}

#[derive(Clone, Copy)]
struct Agenda {
    page: Page,
    interactive: Memo<bool>,
    panel: Panel,
    expanded: Signal<Option<String>>,
    items: Memo<Vec<Item>>,
    others: Memo<usize>,
}

impl Agenda {
    fn show(self, focus: Option<&Item>) {
        if !self.interactive.get_untracked() {
            return;
        }
        let selection = match focus {
            Some(item) => Selection::One {
                key: item.key(),
                title: match item {
                    Item::Insight(f) => insights::headline(f),
                    _ => copy("Review suggestion", "核对建议").into(),
                },
            },
            None => Selection::All,
        };
        self.expanded.set(None);
        self.panel.selected.set(Some(selection));
    }

    fn select(self, item: Item, in_panel: bool) {
        if !in_panel && !self.interactive.get_untracked() {
            return;
        }
        match &item {
            Item::Import(_) => return self.show(Some(&item)),
            Item::Insight(f) if matches!(f.target, Target::Days | Target::Report(_)) => {
                return self.show(Some(&item));
            }
            _ => {}
        }
        Panel::leave(in_panel.then_some(self.panel), move || {
            if !self.items.with_untracked(|items| items.contains(&item)) {
                return;
            }
            let result = match item {
                Item::Failed(job, _) => return job.open(),
                Item::Due(due) => return reminders::ui::follow(&due),
                Item::Review { task, .. } => {
                    let (owner, scope) = self.page.get();
                    native_pages::run_command(
                        owner,
                        scope,
                        Command::TodayAction {
                            target: task.target,
                        },
                    )
                }
                Item::Suggestion(offer) => offer.open(),
                Item::Insight(f) => return insights::open_source(&f.target, true),
                Item::Import(_) => return,
            };
            if let Err(error) = result {
                show_toast(error, None);
            }
        });
    }

    fn more(self) -> AnyElement {
        let label = move || {
            let count = self.others.get();
            if is_zh() {
                format!("还有 {count} 条")
            } else {
                format!("{count} more")
            }
        };
        row_button(move || self.show(None))
            .test_id("today-attention-more")
            .min_h(px(48.))
            .min_w(px(48.))
            .px_1()
            .gap_1()
            .justify_center()
            .child(
                text(label)
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::accent_ink()),
            )
            .child(icon(Icon::ChevronDown, 14., color::accent_ink()))
            .into_element()
    }

    fn row(self, item: Item, in_panel: bool) -> AnyElement {
        if in_panel {
            match &item {
                Item::Insight(f) => {
                    return insights::row(f, Some(self.panel), self.expanded).into_element();
                }
                Item::Import(card) => return extension_surfaces::proposal((**card).clone()),
                _ => {}
            }
        }
        let (id, symbol, title, detail) = item.summary();
        let warning = item.caution();
        let can_open = !matches!(&item, Item::Suggestion(offer) if !offer.actionable);
        let mut accessible = title.clone();
        if let Some(text) = detail.as_ref().filter(|s| !s.is_empty()) {
            accessible.push_str(" · ");
            accessible.push_str(text);
        }
        if let Item::Suggestion(offer) = &item {
            accessible.push_str(" · ");
            accessible.push_str(&offer.name);
        }
        let more = move || !in_panel && self.others.get() > 0;
        let secondary = match &item {
            Item::Due(due) => {
                let due = due.clone();
                Some(
                    IconBtn::new(Icon::Check, || copy("Mark as done", "标为完成").into())
                        .on_press(move || reminders::ui::complete((*due).clone()))
                        .test_id("today-reminder-done")
                        .into_element(),
                )
            }
            Item::Suggestion(offer) => {
                let offer = offer.clone();
                Some(
                    IconBtn::new(Icon::Close, || copy("Dismiss", "知道了").into())
                        .on_press(move || {
                            if let Err(error) = offer.dismiss() {
                                show_toast(error, None);
                            }
                        })
                        .test_id("today-suggestion-dismiss")
                        .into_element(),
                )
            }
            Item::Insight(f) if !matches!(f.target, Target::Days | Target::Report(_)) => {
                let task = item.clone();
                Some(
                    IconBtn::new(Icon::More, || {
                        copy("Details and feedback", "详情与反馈").into()
                    })
                    .on_press(move || self.show(Some(&task)))
                    .test_id("today-insight-options")
                    .into_element(),
                )
            }
            _ => None,
        };
        let chevron = can_open && secondary.is_none();
        let content = view()
            .flex_1()
            .min_w(px(0.))
            .gap(px(2.))
            .child(
                text(title)
                    .typo(Type::Callout)
                    .tabular_nums()
                    .text_color(color::ink()),
            )
            .child(detail.filter(|s| !s.is_empty()).map(|subtitle| {
                text(subtitle)
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::muted())
            }));
        let body = view()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w(px(0.))
            .child(icon(
                symbol,
                18.,
                if warning {
                    color::caution()
                } else {
                    color::accent_ink()
                },
            ))
            .child(content)
            .child(chevron.then(|| {
                when(
                    move || !more(),
                    || icon(Icon::ChevronRight, 15., color::muted()),
                )
            }));
        let due = matches!(item, Item::Due(_));
        let primary = if can_open {
            row_button(move || self.select(item.clone(), in_panel))
                .test_id(if due { "today-reminder-open" } else { id })
                .accessibility_label(move || Some(accessible.clone().into()))
                .flex_1()
                .min_w(px(0.))
                .min_h(px(48.))
                .px_0()
                .child(body)
                .into_element()
        } else {
            body.py_2().into_element()
        };
        let row = if in_panel {
            view()
        } else {
            group_face().style_when(move || warning, |s| s.bg(color::caution_soft()))
        };
        let row = if due { row.test_id(id) } else { row };
        row.flex_row()
            .items_center()
            .gap_1()
            .min_h(px(52.))
            .child(primary)
            .child(secondary.map(|button| view().style_when(more, |s| s.hidden()).child(button)))
            .child(when(more, move || self.more()))
            .into_element()
    }

    fn sheet(self, selection: Selection) -> AnyElement {
        let (title, focus) = match selection {
            Selection::All => (copy("Today's tasks", "今日待办").into(), None),
            Selection::One { key, title } => (title, Some(key)),
        };
        let close = move || self.panel.selected.set(None);
        let visible = computed(move || {
            let mut rows = self.items.get();
            if let Some(key) = &focus {
                rows.retain(|item| item.key() == *key);
            }
            rows
        });
        // Resolving a focused proposal closes its sheet even if a separate
        // task arrived while it was open. The full list stays until empty.
        effect(move || {
            if visible.with(Vec::is_empty) {
                close();
            }
        });
        let list = each(
            move || visible.get(),
            Item::key,
            move |entry, index| {
                view()
                    .child(when(move || index.get() > 0, || inset_hairline(26., 0.)))
                    .child(dynamic(move || self.row(entry.get(), true)))
            },
        );
        sheet::task_sheet(
            move || self.panel.selected.with(Option::is_some),
            close,
            || SheetMode::Detail,
            sheet::sheet_header(
                move || title.clone().into(),
                None,
                || s().close.into(),
                close,
            ),
            view().test_id("today-task-list").child(list),
            view(),
        )
        .into_element()
    }
}

/// Each row represents one destination (e.g. one batch of receipts), not
/// the number of records it contains. Equal priorities keep the source order.
pub(crate) fn today(
    page: Page,
    pending: Prop<Option<String>>,
    active: Memo<bool>,
    interactive: Memo<bool>,
) -> impl IntoElement {
    let home = page.with(|(_, scope)| {
        matches!(
            scope,
            Scope::Tab {
                tab: PageTab::Today
            }
        )
    });
    let insight = home.then(insights::today);
    let alerts = computed(move || extension_surfaces::Offer::current(home));
    let imports = computed(extensions::hook_suggestions);
    let reviews = computed(move || Pending::reviews(pending.get()));
    let due = home.then(|| computed(reminders::outstanding));
    let items = computed(move || {
        let mut items = Vec::new();
        if let Some(due) = due {
            items.extend(
                activity::failures()
                    .into_iter()
                    .map(|(job, label)| Item::Failed(job, label)),
            );
            items.extend(due.get().into_iter().map(|row| Item::Due(Rc::new(row))));
        }
        items.extend(reviews.get());
        items.extend(
            imports
                .get()
                .into_iter()
                .map(|card| Item::Import(Rc::new(card))),
        );
        items.extend(
            alerts
                .get()
                .into_iter()
                .map(|offer| Item::Suggestion(Rc::new(offer))),
        );
        if let Some(finding) = insight.and_then(|value| value.get()) {
            items.push(Item::Insight(Rc::new(finding)));
        }
        items.sort_by_key(Item::priority);
        items
    });
    let panel = Panel {
        selected: signal(None),
        next: stored(None),
    };
    let agenda = Agenda {
        page,
        interactive,
        panel,
        expanded: signal(None),
        items,
        others: computed(move || items.with(|rows| rows.len().saturating_sub(1))),
    };
    effect(move || {
        if !active.get() && panel.selected.with(Option::is_some) {
            panel.selected.set(None);
        }
    });
    // A late insight changes only the trailing count, never the target
    // already under the owner's finger.
    let lead = computed(move || items.with(|rows| rows.first().cloned()));
    view()
        .child(when(
            move || lead.with(Option::is_some),
            move || {
                view()
                    .test_id("today-attention")
                    .pointer_events(move || {
                        if interactive.get() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .accessibility_elements_hidden(move || !interactive.get())
                    .child(dynamic(move || {
                        lead.get().map(|item| agenda.row(item, false))
                    }))
            },
        ))
        .child(sheet::retained_after_close(
            move || panel.selected.get(),
            move |selection| agenda.sheet(selection),
            move || {
                if let Some(next) = panel.next.replace(None)
                    && active.get_untracked()
                {
                    next();
                }
            },
        ))
}
