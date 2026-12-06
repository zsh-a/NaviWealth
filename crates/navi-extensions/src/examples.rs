//! Built-in extensions consume the same generated installers as file import.

/// 订阅追踪: recurring charges, Today suggestions and the import hook.
pub const SUBSCRIPTIONS: &[u8] = include_bytes!("../examples/subs.nwx");

/// General events: manifest-only record kinds, quick logging and review.
pub const GENERAL_EVENTS: &[u8] = include_bytes!("../examples/events.nwx");

/// 消费与预算: interactive ledger query and confirmed budget draft, with an optional Review page.
pub const BUDGET_SPENDING: &[u8] = include_bytes!("../examples/budget-spending.nwx");

/// 资产概览: exact portfolio query, native account/holding details, optional Assets page.
pub const ASSET_OVERVIEW: &[u8] = include_bytes!("../examples/asset-overview.nwx");

/// 健康记录: installable health query and weight draft example, not bundled.
pub const HEALTH_OVERVIEW: &[u8] = include_bytes!("../examples/health-overview.nwx");

/// 记录总览: installable timeline query and native record actions, not bundled.
pub const RECORDS_OVERVIEW: &[u8] = include_bytes!("../examples/records-overview.nwx");

/// 每日清单: installable typed private tables, indexed queries and owner CRUD.
pub const DAILY_CHECKLIST: &[u8] = include_bytes!("../examples/daily-checklist.nwx");

/// 记录活动: installable foreground metadata proposals and local activity journal.
pub const ACTIVITY_JOURNAL: &[u8] = include_bytes!("../examples/activity-journal.nwx");

/// 清单进度: installable reader of the daily-checklist exact count service.
pub const CHECKLIST_REVIEW: &[u8] = include_bytes!("../examples/checklist-review.nwx");

/// AI 复盘笔记: installable owner-consented typed model task and note proposal.
pub const REVIEW_NOTE_AI: &[u8] = include_bytes!("../examples/review-note-ai.nwx");

/// 文件笔记导入: installable owner-picked text file and exact note proposal.
pub const FILE_NOTE_IMPORT: &[u8] = include_bytes!("../examples/file-note-import.nwx");

/// 公开资料查阅: owner-consented public-source search with inert reference leads.
pub const PUBLIC_REFERENCE_SEARCH: &[u8] =
    include_bytes!("../examples/public-reference-search.nwx");

/// 回顾总览: installable Review tab provider with native summaries and drill-down routes.
pub const REVIEW_OVERVIEW: &[u8] = include_bytes!("../examples/review-overview.nwx");

pub const BUILT_INS: [&[u8]; 4] = [
    SUBSCRIPTIONS,
    GENERAL_EVENTS,
    BUDGET_SPENDING,
    ASSET_OVERVIEW,
];

#[cfg(test)]
mod tests {
    const GENERATED: [&[u8]; 19] = [
        super::SUBSCRIPTIONS,
        super::GENERAL_EVENTS,
        super::BUDGET_SPENDING,
        super::ASSET_OVERVIEW,
        super::HEALTH_OVERVIEW,
        super::RECORDS_OVERVIEW,
        super::DAILY_CHECKLIST,
        super::ACTIVITY_JOURNAL,
        super::CHECKLIST_REVIEW,
        super::REVIEW_NOTE_AI,
        super::FILE_NOTE_IMPORT,
        super::PUBLIC_REFERENCE_SEARCH,
        super::REVIEW_OVERVIEW,
        include_bytes!("../examples/caffeine.nwx"),
        include_bytes!("../examples/ccb-import.nwx"),
        include_bytes!("../examples/typed-charts.nwx"),
        include_bytes!("../examples/merchant-rules.nwx"),
        include_bytes!("../examples/scoped-analysis.nwx"),
        include_bytes!("../examples/supplement-tracker.nwx"),
    ];

    #[test]
    fn generated_installers_match_the_package_contract() {
        for bytes in GENERATED {
            crate::Package::parse(bytes).unwrap();
        }
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_review_page_requires_read_grant() {
        let host = crate::Host::start(crate::Limits::default());
        let package = crate::Package::parse(super::REVIEW_OVERVIEW).unwrap();
        host.activate(package).wait().unwrap().unwrap();
        let result = host
            .run(
                "review-overview",
                crate::Slot::ExtensionPage,
                crate::Inputs {
                    today: "2026-12-05".into(),
                    scope: crate::Scope::Tab {
                        tab: crate::PageTab::Review,
                    },
                    ..Default::default()
                },
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(result.effect.is_none());
        assert_eq!(result.views.len(), 1);
        assert!(
            matches!(&result.views[0].view, crate::View::Text { text } if text.contains("允许读取回顾汇总"))
        );
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_portfolio_page_has_no_query_without_grant() {
        let host = crate::Host::start(crate::Limits::default());
        let package = crate::Package::parse(super::ASSET_OVERVIEW).unwrap();
        host.activate(package).wait().unwrap().unwrap();
        let out = host
            .run(
                "asset-overview",
                crate::Slot::ExtensionPage,
                crate::Inputs {
                    today: "2026-12-05".into(),
                    scope: crate::Scope::Page,
                    ..Default::default()
                },
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(out.effect.is_none());
        assert!(out.storage.is_none());
        assert_eq!(out.views.len(), 1);
        let crate::View::Stack { children } = &out.views[0].view else {
            panic!("Portfolio denial preserves only access to the independently granted history");
        };
        assert!(
            matches!(&children[0], crate::View::Text { text } if text.contains("允许读取资产概览"))
        );
        assert_eq!(out.views[0].view.button_actions(), vec!["open-history"]);
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_health_page_separates_read_and_draft_grants() {
        use crate::{Inputs, Interaction, Permission, Scope, Slot};
        let host = crate::Host::start(crate::Limits::default());
        let package = crate::Package::parse(super::HEALTH_OVERVIEW).unwrap();
        host.activate(package.clone()).wait().unwrap().unwrap();
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            state: serde_json::from_value(serde_json::json!({"weight-entry":"71.2"})).unwrap(),
            ..Default::default()
        };
        let ungranted = host
            .run("health-overview", Slot::ExtensionPage, inputs, &[])
            .wait()
            .unwrap()
            .unwrap();
        assert!(ungranted.effect.is_none());
        assert!(ungranted.storage.is_none());
        assert!(
            ungranted
                .views
                .iter()
                .all(|v| v.view.button_actions().is_empty())
        );
        let reply = package
            .samples
            .into_iter()
            .find(|sample| {
                matches!(
                    &sample.event,
                    Some(Interaction::QueryResult {
                        query: crate::QueryKind::Health,
                        ..
                    })
                ) && sample.inputs.state.contains_key("weight-entry")
            })
            .unwrap();
        let observed = host
            .run_interaction(
                "health-overview",
                Slot::ExtensionPage,
                reply.inputs,
                &[Permission::ReadHealthSeries],
                &[],
                reply.event.unwrap(),
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(observed.effect.is_none());
        assert!(
            observed
                .views
                .iter()
                .all(|v| !v.view.button_actions().contains(&"propose-weight"))
        );
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_records_page_requires_the_independent_read_grant() {
        let host = crate::Host::start(crate::Limits::default());
        let package = crate::Package::parse(super::RECORDS_OVERVIEW).unwrap();
        host.activate(package).wait().unwrap().unwrap();
        let out = host
            .run(
                "records-overview",
                crate::Slot::ExtensionPage,
                crate::Inputs {
                    today: "2026-12-05".into(),
                    scope: crate::Scope::Page,
                    ..Default::default()
                },
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(out.effect.is_none());
        assert!(out.state.is_none());
        assert!(out.storage.is_none());
        assert_eq!(out.views.len(), 1);
        assert!(matches!(&out.views[0].view,crate::View::Card{title,..} if title == "记录总览"));
        assert!(out.views[0].view.button_actions().is_empty());
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_ui_and_enricher_examples_run_in_the_real_sandbox() {
        let host = crate::Host::start(crate::Limits::default());
        for bytes in GENERATED {
            let package = crate::Package::parse(bytes).unwrap();
            host.check(package).wait().unwrap().unwrap();
        }
    }
}
