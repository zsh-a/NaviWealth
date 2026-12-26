//! Core built-ins consume the same generated installers as file import.
//! Optional samples are available to desktop preview and test code, not Android release builds.

/// 固定支出管理: recurring charges, Today suggestions and the import hook.
#[cfg(any(test, not(target_os = "android")))]
pub const SUBSCRIPTIONS: &[u8] = include_bytes!("../examples/subs.nshpkg");

/// Daily tracking: a native tracker library, quick logging and review.
#[cfg(any(test, not(target_os = "android")))]
pub const GENERAL_EVENTS: &[u8] = include_bytes!("../examples/events.nshpkg");

/// 资产概览: bundled Assets provider and exact account/holding details.
pub const ASSET_OVERVIEW: &[u8] = include_bytes!("../examples/asset-overview.nshpkg");

/// 记录总览: bundled timeline provider and native record actions.
pub const RECORDS_OVERVIEW: &[u8] = include_bytes!("../examples/records-overview.nshpkg");

/// 回顾总览: bundled Review tab provider with native summaries and drill-down routes.
pub const REVIEW_OVERVIEW: &[u8] = include_bytes!("../examples/review-overview.nshpkg");

/// 今日总览: bundled Today summary and independently granted records provider.
pub const TODAY_OVERVIEW: &[u8] = include_bytes!("../examples/today-overview.nshpkg");

/// 价格与汇率: bundled valuation maintenance provider and immutable archive inspector.
pub const VALUATION_MAINTENANCE: &[u8] = include_bytes!("../examples/valuation-maintenance.nshpkg");

/// AFU-WL scale: optional Bluetooth measurement workflow.
#[cfg(any(test, not(target_os = "android")))]
pub const AFU_WL_SCALE: &[u8] = include_bytes!("../examples/afu-wl-scale.nshpkg");

/// Garmin health: optional dashboard, daily observations and explicit sync.
#[cfg(any(test, not(target_os = "android")))]
pub const GARMIN_HEALTH: &[u8] = include_bytes!("../examples/garmin-health.nshpkg");

/// 基础账单导入: bundled Alipay, WeChat, CMB, CCB and generic statement mapping.
pub const STATEMENT_IMPORTERS: &[u8] = include_bytes!("../examples/statement-importers.nshpkg");

/// Only the offline baseline is packaged by the client and installed automatically.
/// The remaining public installer artifacts are distributed through the Store.
pub const BUILT_INS: [(&str, &[u8]); 6] = [
    ("asset-overview", ASSET_OVERVIEW),
    ("today-overview", TODAY_OVERVIEW),
    ("records-overview", RECORDS_OVERVIEW),
    ("review-overview", REVIEW_OVERVIEW),
    ("valuation-maintenance", VALUATION_MAINTENANCE),
    ("statement-importers", STATEMENT_IMPORTERS),
];

/// Resolve the expected signer from the APK inventory, never from module input.
pub fn load_built_ins() -> Result<Vec<crate::Package>, String> {
    let roots = crate::package::bundled_roots();
    BUILT_INS
        .iter()
        .map(|&(id, bytes)| {
            let root = roots
                .get(id)
                .ok_or_else(|| format!("missing bundled root: {id}"))?;
            let package = crate::Package::parse_with_root(bytes, root)?;
            if package.manifest.id != id {
                return Err(format!("unexpected bundled module: {id}"));
            }
            Ok(package)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    const GENERATED: [&[u8]; 10] = [
        super::SUBSCRIPTIONS,
        super::GENERAL_EVENTS,
        super::ASSET_OVERVIEW,
        super::RECORDS_OVERVIEW,
        super::REVIEW_OVERVIEW,
        super::TODAY_OVERVIEW,
        super::VALUATION_MAINTENANCE,
        super::GARMIN_HEALTH,
        super::AFU_WL_SCALE,
        super::STATEMENT_IMPORTERS,
    ];

    #[test]
    fn generated_installers_match_the_package_contract() {
        for (package, (_, bytes)) in super::load_built_ins()
            .unwrap()
            .iter()
            .zip(super::BUILT_INS)
        {
            assert_eq!(package.bytes(), bytes);
        }
        for bytes in GENERATED {
            let package = crate::Package::parse(bytes).unwrap();
            assert_eq!(package.bytes(), bytes);
            assert_eq!(
                crate::Package::decode(&package.encode().unwrap()).unwrap(),
                package
            );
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
            money: None,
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
                        currency: Default::default(),
                        order: None,
                        accounts: page,
                        holdings: page,
                        debts: page,
                    },
                    Permission::ReadPortfolio,
                )],
            ),
        ] {
            let package = Package::parse(bytes).unwrap();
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
    fn every_published_page_provider_is_a_native_module() {
        for bytes in [
            super::GENERAL_EVENTS,
            super::TODAY_OVERVIEW,
            super::RECORDS_OVERVIEW,
            super::ASSET_OVERVIEW,
            super::REVIEW_OVERVIEW,
            super::VALUATION_MAINTENANCE,
        ] {
            let package = crate::Package::parse(bytes).unwrap();
            assert!(!package.script.is_empty(), "{}", package.manifest.id);
        }
    }
}
