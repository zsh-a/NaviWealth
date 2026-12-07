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
        if !crate::data::extensions::get(provider)?.uses_native_page() {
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

    pub fn for_feature(self, provider: &str, scope: &navi_extensions::Scope) -> Option<Slot> {
        use crate::nav::{self, Route};
        use navi_extensions::Scope;
        if !crate::data::extensions::get(provider)?.uses_native_page() {
            return None;
        }
        // A separate slot per native navigation frame lets NSH retain each
        // page's component, scroll position and local signals while covered.
        let frames = untracked(nav::open);
        let index = frames
            .iter()
            .filter(|route| {
                matches!(
                    route,
                    Route::ExtensionPage(_) | Route::ExtensionFeature { .. }
                )
            })
            .position(|frame| match (frame, scope) {
                (Route::ExtensionPage(id), Scope::Page) => id == provider,
                (
                    Route::ExtensionFeature {
                        extension,
                        route,
                        params,
                    },
                    Scope::Feature {
                        route: current_route,
                        params: current_params,
                    },
                ) => extension == provider && route == current_route && params == current_params,
                _ => false,
            })?;
        self.features.get(index).copied().flatten()
    }
}
