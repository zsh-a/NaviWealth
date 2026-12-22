use nsh_core::prelude::*;

/// The screen owns connectivity.
#[derive(Clone, PartialEq, Props)]
pub struct DesignNoticesProps {
    /// Today shows its own notices; see [`DesignToday`]. Installed extensions
    /// pass `false`.
    pub today: Prop<bool>,
}

#[component]
pub fn DesignNotices(props: DesignNoticesProps) -> impl IntoElement {
    when(
        move || !props.today.get(),
        crate::ui::feedback::offline_notice,
    )
}

/// A host-owned part of Today, placed by the page around its readings.
#[derive(Clone, PartialEq, Props)]
pub struct DesignTodayProps {
    /// `"live"`, `"attention"`, `"insight"`, `"view"` or `"personalize"`.
    pub part: Prop<String>,
    /// The most rows to show. The count still covers every one.
    pub limit: Prop<Option<f64>>,
}

/// The events of [`DesignToday`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum DesignTodayEvent {
    /// How many rows are waiting, shown or not.
    #[args(value)]
    Count(f64),
}

#[component]
pub fn DesignToday(props: DesignTodayProps, cx: Scope<DesignTodayEvent>) -> impl IntoElement {
    use crate::features::assistant::ui::studio;
    let limit = computed(move || props.limit.get().map_or(usize::MAX, |n| n.max(0.) as usize));
    let count = move |n: usize| cx.emit(DesignTodayEvent::Count(n as f64));
    // Empty parts should occupy no space between the readings.
    dynamic(move || match props.part.get().as_str() {
        "live" => crate::features::extensions::ui::extension_surfaces::foreground_cards(),
        "attention" => super::activity::attention(limit, count).into_element(),
        "insight" => studio::today_insight(limit, count).into_element(),
        "view" => studio::today_view().into_element(),
        "personalize" => studio::personalize_today().into_element(),
        _ => view().into_element(),
    })
}
