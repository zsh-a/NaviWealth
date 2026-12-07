//! Built-in extensions consume the same generated installers as file import.

/// 订阅追踪: recurring charges, Today suggestions and the import hook.
pub const SUBSCRIPTIONS: &[u8] = include_bytes!("../examples/subs.nwx");

/// General events: manifest-only record kinds, quick logging and review.
pub const GENERAL_EVENTS: &[u8] = include_bytes!("../examples/events.nwx");

/// 消费与预算: interactive ledger query and confirmed budget draft, with an optional Review page.
pub const BUDGET_SPENDING: &[u8] = include_bytes!("../examples/budget-spending.nwx");

/// 资产概览: bundled Assets provider and exact account/holding details.
pub const ASSET_OVERVIEW: &[u8] = include_bytes!("../examples/asset-overview.nwx");

/// 记录总览: bundled timeline provider and native record actions.
pub const RECORDS_OVERVIEW: &[u8] = include_bytes!("../examples/records-overview.nwx");

/// 回顾总览: bundled Review tab provider with native summaries and drill-down routes.
pub const REVIEW_OVERVIEW: &[u8] = include_bytes!("../examples/review-overview.nwx");

/// 今日总览: bundled Today summary and independently granted records provider.
pub const TODAY_OVERVIEW: &[u8] = include_bytes!("../examples/today-overview.nwx");

/// 价格与汇率: bundled valuation maintenance provider and immutable archive inspector.
pub const VALUATION_MAINTENANCE: &[u8] = include_bytes!("../examples/valuation-maintenance.nwx");

/// 净值快照: bundled immutable net-worth history and captured-input details.
pub const RECORDED_NET_WORTH: &[u8] = include_bytes!("../examples/recorded-net-worth.nwx");

/// 资产估算历史: bundled complete period estimates and exact change details.
pub const ASSET_HISTORY: &[u8] = include_bytes!("../examples/asset-history.nwx");

pub const BUILT_INS: [&[u8]; 10] = [
    SUBSCRIPTIONS,
    GENERAL_EVENTS,
    BUDGET_SPENDING,
    ASSET_OVERVIEW,
    TODAY_OVERVIEW,
    RECORDS_OVERVIEW,
    REVIEW_OVERVIEW,
    VALUATION_MAINTENANCE,
    RECORDED_NET_WORTH,
    ASSET_HISTORY,
];

#[cfg(test)]
mod tests {
    const GENERATED: [&[u8]; 13] = [
        super::SUBSCRIPTIONS,
        super::GENERAL_EVENTS,
        super::BUDGET_SPENDING,
        super::ASSET_OVERVIEW,
        super::RECORDS_OVERVIEW,
        super::REVIEW_OVERVIEW,
        super::TODAY_OVERVIEW,
        super::VALUATION_MAINTENANCE,
        super::RECORDED_NET_WORTH,
        super::ASSET_HISTORY,
        include_bytes!("../examples/caffeine.nwx"),
        include_bytes!("../examples/ccb-import.nwx"),
        include_bytes!("../examples/supplement-tracker.nwx"),
    ];

    #[test]
    fn generated_installers_match_the_package_contract() {
        #[cfg(feature = "runtime")]
        let host = crate::Host::start(crate::Limits::default());
        for bytes in GENERATED {
            let package = crate::Package::parse(bytes).unwrap();
            #[cfg(feature = "runtime")]
            {
                let id = package.manifest.id.clone();
                host.check(package)
                    .wait()
                    .unwrap()
                    .unwrap_or_else(|error| panic!("{id}: {error}"));
            }
            #[cfg(not(feature = "runtime"))]
            assert!(matches!(
                package.format,
                crate::PACKAGE_FORMAT | crate::NATIVE_PACKAGE_FORMAT
            ));
        }
    }

    #[test]
    fn native_builtin_pages_keep_independent_domain_grants() {
        use crate::{
            Inputs, Package, PageRequest, PageTab, Permission, Query, RecordType, ReviewCurrency,
            ReviewPeriod, ReviewSelection, Scope,
        };
        let page = PageRequest {
            offset: 0,
            limit: 8,
        };
        let records = Query::Records {
            from: "2026-12-06".into(),
            to: "2026-12-06".into(),
            kinds: vec![RecordType::Meal],
            search: None,
            weights_only: false,
            page,
        };
        for (bytes, tab, cases) in [
            (
                super::TODAY_OVERVIEW,
                PageTab::Today,
                vec![
                    (Query::TodaySummary {}, Permission::ReadToday),
                    (records.clone(), Permission::ReadRecords),
                ],
            ),
            (
                super::RECORDS_OVERVIEW,
                PageTab::Records,
                vec![(records, Permission::ReadRecords)],
            ),
            (
                super::REVIEW_OVERVIEW,
                PageTab::Review,
                vec![(
                    Query::ReviewSummary {
                        selection: ReviewSelection {
                            period: ReviewPeriod::Month,
                            back: 0,
                            currency: ReviewCurrency::Cny,
                        },
                    },
                    Permission::ReadReview,
                )],
            ),
            (
                super::ASSET_OVERVIEW,
                PageTab::Assets,
                vec![(
                    Query::Portfolio {
                        accounts: page,
                        holdings: page,
                        debts: page,
                    },
                    Permission::ReadPortfolio,
                )],
            ),
        ] {
            let package = Package::parse(bytes).unwrap();
            assert!(package.is_native_module());
            assert!(package.contracts.is_empty());
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope: Scope::Tab { tab },
                ..Default::default()
            };
            for (query, grant) in cases {
                assert!(
                    query
                        .check_context(&package.manifest, &[], &inputs)
                        .is_err()
                );
                let other = package
                    .manifest
                    .permissions
                    .iter()
                    .copied()
                    .filter(|p| *p != grant)
                    .collect::<Vec<_>>();
                assert!(
                    query
                        .check_context(&package.manifest, &other, &inputs)
                        .is_err()
                );
                query
                    .check_context(&package.manifest, &[grant], &inputs)
                    .unwrap();
            }
        }
    }

    #[test]
    fn every_bundled_page_provider_is_a_native_module() {
        for bytes in [
            super::TODAY_OVERVIEW,
            super::RECORDS_OVERVIEW,
            super::ASSET_OVERVIEW,
            super::REVIEW_OVERVIEW,
            super::ASSET_HISTORY,
            super::RECORDED_NET_WORTH,
            super::VALUATION_MAINTENANCE,
            super::BUDGET_SPENDING,
        ] {
            let package = crate::Package::parse(bytes).unwrap();
            assert!(package.is_native_module(), "{}", package.manifest.id);
            assert!(package.contracts.is_empty());
        }
    }
}
