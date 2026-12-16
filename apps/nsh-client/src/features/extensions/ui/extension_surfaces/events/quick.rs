//! A single Today surface across all installed record-kind providers.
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

fn status(kind: &MountedKind, today: &[EventRecord]) -> String {
    let mut rows = today
        .iter()
        .filter(|row| row.extension_id == kind.extension_id && row.kind_id == kind.kind.id);
    let Some(first) = rows.next() else {
        return copy("Not logged", "未记录").into();
    };
    let spec = &kind.kind.value;
    let total = std::iter::once(first)
        .chain(rows)
        .map(|r| spec.count(r.value))
        .sum::<i64>();
    match spec {
        ValueSpec::Scale => first.value_label(),
        ValueSpec::Quantity { unit, .. } => format!("{total} {unit}"),
        ValueSpec::Duration { .. } => format!("{total} {}", copy("min", "分钟")),
        ValueSpec::Occurrence => format!(
            "{total} {}",
            copy(if total == 1 { "time" } else { "times" }, "次")
        ),
    }
}

fn row(kind: MountedKind, today: &[EventRecord]) -> AnyElement {
    let label = quick_label(&kind);
    let action = match &kind.kind.value {
        ValueSpec::Quantity { unit, step } => format!("+{step} {unit}"),
        ValueSpec::Duration { step_minutes } => format!("+{step_minutes} {}", copy("min", "分")),
        ValueSpec::Scale => copy("Level", "选程度").into(),
        ValueSpec::Occurrence => copy("Log", "记一次").into(),
    };
    let current = status(&kind, today);
    let selected = kind.clone();
    let name = kind.kind.name.clone();
    let open = format!("{} · {name}", copy("Tracker", "追踪"));
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            row_button(move || {
                let params = std::collections::BTreeMap::from([(
                    "kind".into(),
                    navi_extensions::RouteParam::Text(selected.kind.id.clone()),
                )]);
                if nav::extension_feature_available(&selected.extension_id, "tracker", &params) {
                    if let Err(e) =
                        nav::open_extension_page(&selected.extension_id, "tracker", &params)
                    {
                        show_toast(e, None);
                    }
                } else {
                    active().set(Active(Some(Panel::Entry(selected.clone(), None))));
                }
            })
            .accessibility_label(Some(format!("{open} · {current}").into()))
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(48.0))
            .gap_2()
            .child(icon(kind_icon(&kind.kind.value), 17.0, color::muted()))
            .child(
                text(name)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(
                text(current)
                    .typo(Type::Callout)
                    .tabular_nums()
                    .text_color(color::muted())
                    .flex_shrink(1.0),
            ),
        )
        .child(
            nsh_base::button()
                .accessibility_label(Some(label.into()))
                .on_press(move || choose(kind.clone()))
                .min_h(px(48.0))
                .min_w(px(72.0))
                .max_w(relative(0.42))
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
                ),
        )
        .into_element()
}

pub(super) fn is_tracker(kind: &MountedKind) -> bool {
    extensions::get(&kind.extension_id).is_some_and(|ext| ext.manifest().has_tracker_page())
}

pub fn quick_log() -> AnyElement {
    let kinds = computed(extensions::writable_kinds);
    dynamic(move || {
        let providers = libraries();
        let (tracked, other): (Vec<_>, Vec<_>) = kinds.get().into_iter().partition(is_tracker);
        let more = other.iter().any(|k| !k.kind.pinned);
        let mut content = view().test_id("today-quick-log");
        // Packages contributing individual actions do not consume a library's pin slots.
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
                            .on_press(move || choose(kind.clone()))
                    }))
                    .child(more.then(|| {
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .label(|| copy("All events", "全部事件").into())
                            .on_press(|| active().set(Active(Some(Panel::Kinds))))
                    })),
            );
        }
        if providers.is_empty() {
            return content.into_element();
        }
        let today = extensions::events_on(clock::today());
        let mut content = content.child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(copy("Daily tracking", "日常追踪"))
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                )
                .child(
                    Btn::ghost()
                        .size(crate::ui::Size::Small)
                        .label(|| copy("All trackers", "全部追踪").into())
                        .on_press(open_library)
                        .min_h(px(48.0)),
                ),
        );
        for provider in &providers {
            let pins = tracked
                .iter()
                .filter(|k| k.extension_id == provider.manifest().id && k.kind.pinned)
                .take(3);
            if providers.len() > 1 && pins.clone().next().is_some() {
                content = content.child(
                    text(provider.manifest().name.clone())
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                );
            }
            content = content.children(pins.cloned().map(|k| row(k, &today)));
        }
        content.into_element()
    })
}
