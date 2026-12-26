//! Owners choose capabilities. Signed manifests still bound each individual
//! query and command; an update never expands a previously granted scope.
use navi_extensions::{Package, Permission, examples};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    Assets,
    Health,
    Assistant,
    Sync,
    Measure,
    Single(Permission),
}

impl Access {
    pub fn of(p: Permission) -> Self {
        use Permission::*;
        match p {
            ReadPortfolio
            | ReadCashFlow
            | ReadAccountDetails
            | ReadHoldingDetails
            | ReadHoldings
            | ReadValuationRecords
            | ReadValuationSnapshots
            | ReadAssetHistory
            | ReadPortfolioHistory => Self::Assets,
            ReadHealthSeries | ReadHealth | ReadHealthRecords => Self::Health,
            AssistantTools | ModelTasks | ModelCalls => Self::Assistant,
            RunIntegration | WriteHealthObservations => Self::Sync,
            UseBle | WriteMeasurementDrafts => Self::Measure,
            other => Self::Single(other),
        }
    }

    pub fn scopes(self, permissions: &[Permission]) -> Vec<Permission> {
        permissions
            .iter()
            .copied()
            .filter(|p| Self::of(*p) == self)
            .collect()
    }
}

/// A matching ID (or a package supplied by the Store) is not bundled code.
pub(crate) fn bundled(package: &Package) -> bool {
    examples::BUILT_INS
        .iter()
        .any(|&(id, bytes)| id == package.manifest.id && bytes == package.bytes())
}

pub(crate) fn inherent(package: &Package, p: Permission) -> bool {
    p == Permission::WriteEvents
        || (super::registry::providers::core_default_grants(&package.manifest.id)
            .is_some_and(|required| required.contains(&p))
            && bundled(package))
}

/// Never promote access from a built-in to a replacement module merely
/// because their manifests describe the same inputs.
pub(crate) fn retained(old: &Package, new: &Package, p: Permission) -> bool {
    !inherent(old, p) && super::registry::versions::retains_grant(&old.manifest, &new.manifest, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resigned_core_page_neither_inherits_nor_retains_builtin_access() {
        let original = Package::parse(examples::TODAY_OVERVIEW).unwrap();
        let replacement =
            Package::from_source(original.manifest.clone(), original.script.clone()).unwrap();
        for p in [Permission::ReadToday, Permission::ReadRecords] {
            assert!(inherent(&original, p));
            assert!(!inherent(&replacement, p));
            assert!(!retained(&original, &replacement, p));
        }
        assert!(!inherent(&original, Permission::AssistantTools));
    }
}
