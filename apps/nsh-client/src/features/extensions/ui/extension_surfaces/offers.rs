//! Only display data and stable occurrence keys enter Today's list. Opening,
//! dismissing and accepting revalidate the current owner and grant.
use crate::{
    extension_host::{self as extensions, runtime::foreground},
    i18n::catalog::copy,
    shell::nav,
};
use navi_extensions::{Slot, Suggestion};

#[derive(Clone, PartialEq)]
pub(crate) struct Offer {
    pub name: String,
    pub caution: bool,
    pub actionable: bool,
    source: Source,
}

#[derive(Clone, PartialEq)]
enum Source {
    Published {
        owner: String,
        item: Suggestion,
    },
    Foreground {
        ticket: u64,
        title: String,
        subtitle: String,
    },
}

impl Offer {
    pub fn current(home: bool) -> Vec<Self> {
        let mut rows = Vec::new();
        if home {
            rows.extend(foreground::cards().into_iter().map(|card| Self {
                name: card.name,
                source: Source::Foreground {
                    ticket: card.ticket,
                    title: card.title,
                    subtitle: card.subtitle,
                },
                actionable: card.can_open_page || !card.changes.is_empty(),
                caution: false,
            }));
        }
        rows.extend(
            extensions::suggestions()
                .into_iter()
                .map(|(owner, name, item)| {
                    let actionable = extensions::get(&owner)
                        .is_some_and(|ext| ext.manifest().slots.contains(&Slot::ExtensionPage))
                        && extensions::dependencies_available(&owner);
                    Self {
                        name,
                        actionable,
                        // A covering notice supersedes lower priority occurrences,
                        // e.g. a shortfall replaces individual renewal reminders.
                        caution: !item.covers.is_empty(),
                        source: Source::Published { owner, item },
                    }
                }),
        );
        rows
    }

    pub fn key(&self) -> String {
        match &self.source {
            Source::Published { owner, item } => format!("suggestion:{owner}:{}", item.key),
            Source::Foreground { ticket, .. } => format!("foreground:{ticket}"),
        }
    }

    pub fn content(&self) -> (crate::ui::Icon, String, String) {
        use crate::ui::Icon;
        match &self.source {
            Source::Published { item, .. } => (
                if self.caution {
                    Icon::Alert
                } else {
                    Icon::Calendar
                },
                item.title.clone(),
                item.subtitle.clone(),
            ),
            Source::Foreground {
                title, subtitle, ..
            } => (Icon::Bolt, title.clone(), subtitle.clone()),
        }
    }

    pub fn open(&self) -> Result<(), String> {
        match &self.source {
            Source::Foreground { ticket, .. } => super::foreground::open(*ticket),
            Source::Published { owner, item } => {
                if !extensions::suggestions()
                    .iter()
                    .any(|(id, _, live)| id == owner && live == item)
                {
                    return Err(copy("This reminder has changed.", "这条提醒已变更。").into());
                }
                match &item.route {
                    Some(route) => nav::open_extension_page(owner, route, &item.route_params()),
                    None => nav::open_extension_root(owner),
                }
            }
        }
    }

    pub fn dismiss(&self) -> Result<(), String> {
        match &self.source {
            Source::Published { owner, item } => extensions::dismiss_suggestion(owner, &item.key),
            Source::Foreground { ticket, .. } => foreground::dismiss(*ticket),
        }
    }
}
