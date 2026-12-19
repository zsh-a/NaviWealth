use nsh_core::prelude::*;
/// The screen owns connectivity. Today places its contextual notices beside its readings.
#[derive(Clone, PartialEq, Props)]
pub struct DesignNoticesProps {
    pub today: Prop<bool>,
}

#[component]
pub fn DesignNotices(props: DesignNoticesProps) -> impl IntoElement {
    // Empty notices should occupy no space between the readings and quick logs.
    dynamic(move || {
        if props.today.get() {
            view()
                .child(super::activity::attention())
                .child(crate::features::extensions::ui::extension_surfaces::foreground_cards())
                .child(crate::features::assistant::ui::studio::today_notice())
                .into_element()
        } else {
            crate::ui::feedback::offline_notice().into_element()
        }
    })
}
