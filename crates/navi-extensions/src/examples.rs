//! Built-in extensions consume the same generated installers as file import.

/// 订阅追踪: recurring charges, Today suggestions and the import hook.
pub const SUBSCRIPTIONS: &[u8] = include_bytes!("../examples/subs.nwx");

/// General events: manifest-only record kinds, quick logging and review.
pub const GENERAL_EVENTS: &[u8] = include_bytes!("../examples/events.nwx");

/// 消费与预算: interactive ledger query and confirmed budget draft, with an optional Review page.
pub const BUDGET_SPENDING: &[u8] = include_bytes!("../examples/budget-spending.nwx");

/// 资产概览: exact portfolio query, native account/holding details, optional Assets page.
pub const ASSET_OVERVIEW: &[u8] = include_bytes!("../examples/asset-overview.nwx");

pub const BUILT_INS: [&[u8]; 4] = [
    SUBSCRIPTIONS,
    GENERAL_EVENTS,
    BUDGET_SPENDING,
    ASSET_OVERVIEW,
];

#[cfg(test)]
mod tests {
    #[test]
    fn generated_installers_match_the_package_contract() {
        for bytes in [
            super::SUBSCRIPTIONS,
            super::GENERAL_EVENTS,
            super::BUDGET_SPENDING,
            super::ASSET_OVERVIEW,
            include_bytes!("../examples/caffeine.nwx"),
            include_bytes!("../examples/ccb-import.nwx"),
            include_bytes!("../examples/typed-charts.nwx"),
            include_bytes!("../examples/merchant-rules.nwx"),
            include_bytes!("../examples/scoped-analysis.nwx"),
            include_bytes!("../examples/supplement-tracker.nwx"),
        ] {
            crate::Package::parse(bytes).unwrap();
        }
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
                "page",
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
        assert!(
            matches!(&out.views[0].view, crate::View::Text { text } if text.contains("允许读取资产概览"))
        );
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_ui_and_enricher_examples_run_in_the_real_sandbox() {
        let host = crate::Host::start(crate::Limits::default());
        for bytes in [
            super::BUDGET_SPENDING,
            super::ASSET_OVERVIEW,
            include_bytes!("../examples/typed-charts.nwx").as_slice(),
            include_bytes!("../examples/merchant-rules.nwx").as_slice(),
            include_bytes!("../examples/scoped-analysis.nwx").as_slice(),
            include_bytes!("../examples/supplement-tracker.nwx").as_slice(),
        ] {
            let package = crate::Package::parse(bytes).unwrap();
            host.check(package).wait().unwrap().unwrap();
        }
    }
}
