use nsh_core::prelude::*;
/// Host notices are placed by the extension's Screen, below its header.
#[derive(Clone, PartialEq, Props)]
pub struct DesignNoticesProps {
    pub today: Prop<bool>,
}

#[component]
pub fn DesignNotices(props: DesignNoticesProps) -> impl IntoElement {
    view()
        .gap_2()
        .child(crate::ui::feedback::offline_notice())
        .child(when(
            move || props.today.get(),
            || {
                view()
                    .gap_2()
                    .child(crate::features::extensions::ui::extension_surfaces::foreground_cards())
                    .child(crate::features::assistant::ui::studio::today_notice())
            },
        ))
}
