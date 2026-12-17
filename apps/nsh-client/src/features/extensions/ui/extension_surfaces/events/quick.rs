//! Owner-operated actions for tracking contributions and standalone event kinds.
use super::*;
use crate::shell::nav;

fn libraries() -> Vec<extensions::Extension> {
    extensions::installed()
        .into_iter()
        .filter(|ext| {
            ext.enabled
                && ext
                    .granted
                    .contains(&navi_extensions::Permission::WriteEvents)
                && ext.manifest().has_tracker_page()
                && extensions::dependencies_available(&ext.manifest().id)
        })
        .collect()
}

pub(crate) fn tracking_available() -> bool {
    !libraries().is_empty()
}

fn open_page(id: &str) {
    close();
    if let Err(e) = nav::open_extension_root(id) {
        show_toast(e, None);
    }
}

pub(crate) fn open_library() {
    match libraries().as_slice() {
        [ext] => open_page(&ext.manifest().id),
        [] => {}
        _ => active().set(Active(Some(Panel::Libraries))),
    }
}

pub(super) fn picker() -> AnyElement {
    sheet(
        SheetMode::Compact,
        copy("All trackers", "全部追踪").into(),
        view().children(libraries().into_iter().map(|ext| {
            let manifest = ext.manifest();
            let id = manifest.id.clone();
            row_button(move || open_page(&id))
                .min_h(px(48.0))
                .child(
                    text(manifest.name.clone())
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::muted()))
        })),
        view(),
    )
}

/// A package chooses the placement and order. Only a native press can log
/// the displayed step or change a pin, never a module invocation.
#[derive(Clone, PartialEq, Props)]
pub struct EventActionProps {
    /// Declared owner of the tracker.
    pub extension: Prop<String>,
    /// ID within this owner's active kinds.
    pub kind: Prop<String>,
    /// Show the pin control instead of the quick-log button.
    pub pin: Prop<bool>,
}

fn available(id: &str) -> bool {
    extensions::bridge::native_pages::active(id, &navi_extensions::Scope::Today)
        && !crate::shell::record_actions::overlay_open()
        && extensions::dependencies_available(id)
}

#[component]
pub fn EventAction(props: EventActionProps) -> impl IntoElement {
    let selected = computed(move || {
        let id = props.extension.get();
        let kind = extensions::writable_kind(&id, &props.kind.get())?;
        (extensions::dependencies_available(&id) && is_tracker(&kind)).then_some(kind)
    });
    let visible = computed(move || selected.with(Option::is_some));
    let interactive = computed(move || available(&props.extension.get()));
    view()
        .pointer_events(move || {
            if interactive.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessibility_elements_hidden(move || !interactive.get())
        .child(dynamic(move || {
            if !visible.get() {
                return None;
            }
            if props.pin.get() {
                Some(pin_button(selected))
            } else {
                selected.get().map(log_button)
            }
        }))
}

fn pin_button(selected: Memo<Option<MountedKind>>) -> AnyElement {
    use crate::ui::{button::press_motion, motion::PRESS_SCALE_ICON};
    let scale = animated_value(1.0);
    nsh_base::button()
        .on_press_down(move || press_motion(scale, true, PRESS_SCALE_ICON))
        .on_press_up(move || press_motion(scale, false, PRESS_SCALE_ICON))
        .bind_scale(&scale)
        .accessibility_label(move || {
            let kind = selected.get()?.kind;
            let label = if kind.pinned {
                copy("Unpin", "取消固定")
            } else {
                copy("Pin", "固定")
            };
            Some(format!("{label} · {}", kind.name).into())
        })
        .on_press(move || {
            let Some(kind) = selected.get_untracked() else {
                return;
            };
            if !available(&kind.extension_id) {
                return;
            }
            match extensions::update_owner_kind(
                &kind,
                kind.kind.name.clone(),
                !kind.kind.pinned,
                false,
            ) {
                Ok(()) => haptic(nsh_core::Haptic::Selection),
                Err(e) => crate::ui::feedback::storage_error(e),
            }
        })
        .size(px(48.0))
        .items_center()
        .justify_center()
        .child(dynamic(move || {
            if selected.with(|kind| kind.as_ref().is_some_and(|k| k.kind.pinned)) {
                icon(Icon::BookmarkFilled, 19.0, color::accent_ink())
            } else {
                icon(Icon::Bookmark, 19.0, color::muted())
            }
        }))
        .into_element()
}

fn log_button(kind: MountedKind) -> AnyElement {
    let edit = kind.clone();
    let label = quick_label(&kind);
    let action = match &kind.kind.value {
        ValueSpec::Quantity { unit, step } => format!("+{step} {unit}"),
        ValueSpec::Duration { step_minutes } => format!("+{step_minutes} {}", copy("min", "分")),
        ValueSpec::Scale => copy("Level", "选程度").into(),
        ValueSpec::Occurrence => copy("Log", "记一次").into(),
    };
    view()
        .role(AccessibilityRole::Button)
        .label(label)
        .on_long_press(move || {
            if available(&edit.extension_id) && extensions::writable_kinds().contains(&edit) {
                haptic(nsh_core::Haptic::Selection);
                active().set(Active(Some(Panel::Entry(edit.clone(), None))));
            }
        })
        .on_press(move || {
            if available(&kind.extension_id)
                && !event_sheet_open()
                && extensions::writable_kinds().contains(&kind)
            {
                haptic(nsh_core::Haptic::Selection);
                choose(kind.clone());
            }
        })
        .min_h(px(48.0))
        .min_w(px(72.0))
        .justify_center()
        .items_center()
        .active(|s| s.opacity(0.65))
        .child(
            view()
                .bg(color::accent_soft())
                .rounded_full()
                .px_3()
                .py_1()
                .child(
                    text(action)
                        .typo(Type::Label)
                        .text_color(color::accent_ink()),
                ),
        )
        .into_element()
}

pub(super) fn is_tracker(kind: &MountedKind) -> bool {
    extensions::get(&kind.extension_id).is_some_and(|ext| {
        ext.manifest().has_tracker_page()
            && ext
                .manifest()
                .slots
                .contains(&navi_extensions::Slot::TodayCards)
    })
}

pub fn quick_log(interactive: Memo<bool>) -> AnyElement {
    let kinds = computed(|| {
        extensions::writable_kinds()
            .into_iter()
            .filter(|k| !is_tracker(k))
            .collect::<Vec<_>>()
    });
    dynamic(move || {
        let other = kinds.get();
        let more = other.iter().any(|k| !k.kind.pinned);
        let mut content = view().test_id("today-quick-log");
        if !other.is_empty() {
            content = content.child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .children(other.into_iter().filter(|k| k.kind.pinned).map(|kind| {
                        let label = quick_label(&kind);
                        Btn::tonal()
                            .size(crate::ui::Size::Small)
                            .icon(kind_icon(&kind.kind.value))
                            .label(move || label.clone().into())
                            .on_press(move || {
                                if interactive.get_untracked()
                                    && extensions::writable_kinds().contains(&kind)
                                {
                                    choose(kind.clone())
                                }
                            })
                    }))
                    .child(more.then(|| {
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .label(|| copy("All events", "全部事件").into())
                            .on_press(move || {
                                if interactive.get_untracked() {
                                    active().set(Active(Some(Panel::Kinds)))
                                }
                            })
                    })),
            );
        }
        content.into_element()
    })
}
