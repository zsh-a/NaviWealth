//! Host-owned extension surfaces. Extension content always mounts as native TSX.

use std::sync::atomic::{AtomicU64, Ordering};

use navi_extensions::{ReviewSelection, Scope, Slot};
use nsh_core::prelude::*;

use crate::extension_host as extensions;

mod events;
mod foreground;
mod hooks;
mod offers;
pub use events::{
    EventAction, event_detail, event_host, event_row, event_sheet_open, manage_event_kinds,
};
pub(crate) use events::{
    TrackingRequest, open_library, request_event_delete, tracking_available, tracking_sheet,
};
pub(crate) use foreground::review_open as foreground_review_open;
pub(crate) use hooks::proposal;
pub(crate) use offers::Offer;

/// A scoped native thumbnail: extension code receives neither a file path nor image bytes.
#[derive(Clone, PartialEq, Props)]
pub struct RecordPhotoProps {
    pub extension: Prop<String>,
    pub scope: Prop<String>,
    pub record: Prop<String>,
    pub height: Prop<f32>,
}

#[component]
pub fn RecordPhoto(props: RecordPhotoProps) -> impl IntoElement {
    // Keep the lease across unrelated record changes. A hidden tab or a
    // revoked grant releases both the viewer and its image resources.
    let files = computed(move || {
        let id = props.extension.get();
        let scope = serde_json::from_str::<Scope>(&props.scope.get()).ok()?;
        if !extensions::bridge::native_pages::active(&id, &scope) {
            return None;
        }
        let owner = extensions::get(&id)?;
        if !owner.enabled
            || !owner
                .granted
                .contains(&navi_extensions::Permission::ReadRecords)
        {
            return None;
        }
        let record = serde_json::from_str(&props.record.get()).ok()?;
        extensions::record_photos(owner.manifest(), &scope, &record)
    });
    dynamic(move || {
        let Some(files) = files.get().filter(|files| !files.is_empty()) else {
            return view().h(px(0.)).into_element();
        };
        crate::features::records::ui::gallery::preview(files, props.height.get().clamp(48., 160.))
            .into_element()
    })
}

#[derive(Clone, PartialEq)]
struct ContextualMount {
    id: u64,
    slot: Slot,
    scope: Scope,
}

#[derive(Clone, Default, PartialEq)]
struct ContextualMounts(Vec<ContextualMount>);

fn contextual_mounts() -> Signal<ContextualMounts> {
    global::<ContextualMounts>()
}

/// The active native detail determines scope, not an extension-supplied claim.
pub(crate) fn contextual_scope() -> Option<(Slot, Scope)> {
    contextual_mounts().with(|mounts| {
        mounts
            .0
            .last()
            .map(|mount| (mount.slot, mount.scope.clone()))
    })
}

fn contextual_slot(
    slot: Slot,
    scope: impl Fn() -> Scope + 'static,
    active: impl Fn() -> bool + 'static,
) -> AnyElement {
    let Some(content) =
        use_context::<crate::shell::native_slots::NativeSlots>().and_then(|slots| slots.contextual)
    else {
        return view().into_element();
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let visible = computed(move || extensions::has_enabled_slot(slot) && active());
    // Cleanup can run after the detail's signals have been disposed. Consult
    // only the live registry; a detail without a contribution never mutates it.
    let remove = move || {
        let mounts = contextual_mounts();
        if mounts.with_untracked(|list| list.0.iter().any(|mount| mount.id == id)) {
            mounts.update(|list| list.0.retain(|mount| mount.id != id));
        }
    };
    effect(move || {
        if !visible.get() {
            remove();
            return;
        }
        let mount = ContextualMount {
            id,
            slot,
            scope: scope(),
        };
        contextual_mounts().update(|mounts| {
            mounts.0.retain(|current| current.id != id);
            mounts.0.push(mount);
            mounts.0.sort_by_key(|mount| mount.id);
        });
    });
    cleanup(remove);
    when(
        move || {
            visible.get()
                && contextual_mounts()
                    .with(|mounts| mounts.0.last().is_some_and(|mount| mount.id == id))
        },
        move || content.element(),
    )
    .into_element()
}

/// A saved record's native owner supplies its exact selected scope.
pub fn record_slot(scope: Scope, selected: impl Fn() -> bool + 'static) -> AnyElement {
    record_slot_for(move || scope.clone(), selected)
}

pub fn record_slot_for(
    scope: impl Fn() -> Scope + 'static,
    selected: impl Fn() -> bool + 'static,
) -> AnyElement {
    let origin = untracked(crate::shell::nav::open);
    contextual_slot(Slot::RecordDetails, scope, move || {
        selected() && crate::shell::nav::open() == origin
    })
}

pub(crate) fn foreground_host() -> AnyElement {
    foreground::host()
}

/// Native system UI within a provider's contribution surface.
#[derive(Clone, PartialEq, Props)]
pub struct NativeContributionProps {
    pub extension: Prop<String>,
    pub scope: Prop<String>,
    pub kind: Prop<String>,
    #[prop(default)]
    pub selection: Prop<Option<String>>,
    /// Placement of native Today suggestions and quick log controls.
    #[prop(default)]
    pub placement: Prop<Option<String>>,
    /// The provider's pending Today actions. Private reminders never cross into TSX.
    #[prop(default)]
    pub pending: Prop<Option<String>>,
}

#[component]
pub fn NativeContribution(props: NativeContributionProps) -> impl IntoElement {
    dynamic(move || {
        let id = props.extension.get();
        let Ok(scope) = serde_json::from_str::<Scope>(&props.scope.get()) else {
            return view().into_element();
        };
        let kind = props.kind.get();
        let placement = props.placement.get().unwrap_or_else(|| "all".into());
        let selection = props
            .selection
            .get()
            .and_then(|value| serde_json::from_str::<ReviewSelection>(&value).ok());
        let Some((Slot::TodayCards, expected)) = extensions::get(&id).and_then(|owner| {
            extensions::bridge::native_pages::contribution_scope(&owner, &scope, &kind, selection)
        }) else {
            return view().into_element();
        };
        let current_scope = scope.clone();
        let page = stored((id.clone(), scope.clone()));
        let active = computed(move || {
            extensions::bridge::native_pages::active(&props.extension.get(), &current_scope)
        });
        let interactive =
            computed(move || active.get() && !crate::shell::record_actions::overlay_open());
        when(
            move || {
                extensions::get(&id).is_some_and(|owner| {
                    owner.enabled
                        && extensions::bridge::native_pages::contribution_scope(
                            &owner, &scope, &kind, selection,
                        )
                        .is_some_and(|(slot, child_scope)| {
                            slot == Slot::TodayCards && child_scope == expected
                        })
                })
            },
            move || {
                let suggestions = placement == "all" || placement == "suggestions";
                view()
                    .gap_3()
                    .child(suggestions.then(move || {
                        crate::shell::attention::today(page, props.pending, active, interactive)
                    }))
                    .child(
                        (placement == "all" || placement == "quick-log").then(move || {
                            view()
                                .pointer_events(move || {
                                    if interactive.get() {
                                        PointerEvents::Auto
                                    } else {
                                        PointerEvents::None
                                    }
                                })
                                .accessibility_elements_hidden(move || !interactive.get())
                                .child(events::quick_log(interactive))
                        }),
                    )
            },
        )
        .into_element()
    })
}
