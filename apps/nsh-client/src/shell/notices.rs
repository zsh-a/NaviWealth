use nsh_core::prelude::*;

#[derive(Clone, PartialEq, Props)]
pub struct DesignNoticesProps {}

/// Offline status for the page that mounts the shared header.
#[component]
pub fn DesignNotices(_props: DesignNoticesProps) -> impl IntoElement {
    crate::ui::feedback::offline_notice()
}

#[derive(Clone, PartialEq, Props)]
pub struct DesignTodayViewProps {}

/// The pinned personal view on Today.
#[component]
pub fn DesignTodayView(_props: DesignTodayViewProps) -> impl IntoElement {
    crate::features::assistant::ui::studio::today_view()
}

/// A native menu: Review places the control, but receives neither the owner's
/// data nor the owner's choice.
#[derive(Clone, PartialEq, Props)]
pub struct DesignReviewToolsProps {}

/// Review menu for goals, insights and saved views.
#[component]
pub fn DesignReviewTools(_props: DesignReviewToolsProps) -> impl IntoElement {
    use crate::{
        i18n::catalog::copy,
        shell::nav::{self, Route},
        ui::{Icon, toolbar::more_menu},
    };
    use std::rc::Rc;
    dynamic(|| {
        let mut rows: Vec<crate::ui::toolbar::MenuRow> = vec![(
            Icon::Target,
            copy("My goals", "我的目标"),
            "review-goals",
            Rc::new(|| nav::push(Route::Goals(None))),
        )];
        rows.push((
            Icon::Chart,
            copy("Insights", "洞察"),
            "review-insights",
            Rc::new(|| nav::push(Route::Insights)),
        ));
        rows.push((
            Icon::List,
            copy("Local analysis", "本地分析"),
            "review-analysis",
            Rc::new(|| nav::push(Route::LocalAnalysis)),
        ));
        let workspace = crate::features::assistant::studio::workspace();
        if !workspace.saved_views.is_empty() || workspace.today_view.is_some() {
            rows.push((
                Icon::Bookmark,
                copy("Saved views", "已存视图"),
                "review-views",
                Rc::new(|| nav::push(Route::SavedViews(None))),
            ));
        }
        more_menu("review-tools", rows)
    })
}
