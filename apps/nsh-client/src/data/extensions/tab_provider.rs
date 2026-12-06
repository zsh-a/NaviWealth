//! The owner chooses whether an extension provides a whole semantic tab.
//! Selection is a device presentation preference, independent of business data.
use navi_extensions::PageTab;
use nsh_core::{prelude::*, storage::Storage};

use crate::nav::{self, Tab};

const KEY: &str = "extension.tab-providers.v2";

#[derive(Clone, PartialEq)]
struct Selection([Option<String>; 4]);

impl Default for Selection {
    fn default() -> Self {
        Self(
            Storage::get_item(KEY)
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default(),
        )
    }
}

fn index(tab: PageTab) -> usize {
    match tab {
        PageTab::Today => 0,
        PageTab::Records => 1,
        PageTab::Assets => 2,
        PageTab::Review => 3,
    }
}

pub fn from_tab(tab: Tab) -> PageTab {
    match tab {
        Tab::Today => PageTab::Today,
        Tab::Records => PageTab::Records,
        Tab::Assets => PageTab::Assets,
        Tab::Review => PageTab::Review,
    }
}

pub fn selected(tab: PageTab) -> Option<String> {
    global::<Selection>().with(|choices| choices.0[index(tab)].clone())
}

/// A disabled, removed, unready or unavailable provider never prevents
/// the owner from using the native tab and managing extensions.
pub fn available(tab: PageTab) -> Option<String> {
    selected(tab).filter(|id| {
        super::get(id).is_some_and(|extension| {
            extension.enabled
                && extension.ready
                && extension.manifest().page_tab == Some(tab)
                && super::dependencies_available(id)
        })
    })
}

pub fn choose(tab: PageTab, id: Option<&str>) -> Result<(), String> {
    if let Some(id) = id
        && !super::get(id).is_some_and(|extension| {
            extension.enabled
                && extension.ready
                && extension.manifest().page_tab == Some(tab)
                && super::dependencies_available(id)
        })
    {
        return Err("extension page is not available for this tab".into());
    }
    let mut choices = global::<Selection>().get_untracked();
    choices.0[index(tab)] = id.map(str::to_owned);
    let body = serde_json::to_string(&choices.0).map_err(|error| error.to_string())?;
    Storage::set_item(KEY, body).map_err(|_| "could not save tab provider")?;
    global::<Selection>().set(choices);
    Ok(())
}

/// Called by the page lease and every current-action check, before any
/// extension output can become visible or trigger an effect.
pub fn active(tab: PageTab, id: &str) -> bool {
    from_tab(nav::tab()) == tab && nav::open().is_empty() && available(tab).as_deref() == Some(id)
}
