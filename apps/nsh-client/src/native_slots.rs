//! NSH owns the native component instances. The Rust shell supplies the
//! navigation and scroll planes; the application TSX supplies their content.
use nsh_core::prelude::*;

use crate::nav::Tab;

#[derive(Clone, Copy)]
pub(crate) struct NativeSlots {
    pub today: Option<Slot>,
    pub records: Option<Slot>,
    pub assets: Option<Slot>,
    pub review: Option<Slot>,
    pub features: [Option<Slot>; 8],
}

impl NativeSlots {
    pub fn for_tab(tab: Tab, provider: &str) -> Option<Slot> {
        if !crate::data::extensions::get(provider)?.is_native_module() {
            return None;
        }
        let slots = use_context::<Self>()?;
        match tab {
            Tab::Today => slots.today,
            Tab::Records => slots.records,
            Tab::Assets => slots.assets,
            Tab::Review => slots.review,
        }
    }

    pub fn for_feature(self, provider: &str, index: usize) -> Option<Slot> {
        use crate::nav::{self, Route};
        if !crate::data::extensions::get(provider)?.is_native_module() {
            return None;
        }
        // Count preceding extension frames rather than looking up an equal
        // scope: the same feature can appear twice in a navigation stack.
        let frames = untracked(nav::open);
        let depth = frames
            .get(..index)?
            .iter()
            .filter(|route| {
                matches!(
                    route,
                    Route::ExtensionPage(_) | Route::ExtensionFeature { .. }
                )
            })
            .count();
        self.features.get(depth).copied().flatten()
    }
}
