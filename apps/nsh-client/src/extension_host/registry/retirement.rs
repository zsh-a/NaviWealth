//! Retirement applies to signed history, never to a custom same-ID package.
use navi_extensions::Package;

// The native category command was retired in Review 2.1.21. Only the
// signed roots from prior shipped Review bundles identify those revisions;
// a custom same-id package need not use the retired command at all.
pub(super) const REVIEW_ROOTS: &[&str] = &[
    "0u1TUaMaA2Nll6R23YmIPRvf6V9FqSp43gmgwYV33O0=",
    "cMwafpG4AV00B99qqY99oGHqbjmkTmfI4MBNd8CMXvc=",
    "TT8Tlw9Rztu7r4VK0ioNr45U6HKQ3mtiH8smUUSA9NU=",
    "wMU+5zgLUb2/ML5kKfO2mc1Aykiy6Tp3+L1L/0xeQro=",
    "opMDNNL8/R6q9RgsU9WUGMNpXrNRkrunvVZzl7dx3qw=",
    "6iSRQB4NIZe8bQspLytPzHycbr95fvj/bDwLmgjsCfc=",
    "fK1HAzqxt6zWMpgaUis5sX2BuCIW9N1zaQG9+QuuYqU=",
    "laDvm3pMYqPrWzvmH9QjF9zl32c+0HT9M7R4dYljVAc=",
    "OvFyKOpG8wpSPHW11jUREZyexzbgMiLhgUjE8DN0Mdk=",
    "zrP3ZwOYaihYNnitKT1usWUJaiBY8zpseQ9UoKVP8/Y=",
];

struct Policy {
    id: &'static str,
    minimum: (u64, u64, u64),
    roots: &'static [&'static str],
}
const RETIRED: &[Policy] = &[Policy {
    id: "review-overview",
    minimum: (2, 1, 21),
    roots: REVIEW_ROOTS,
}];

pub(crate) fn retired(package: &Package, bundled_root: Option<&str>) -> bool {
    RETIRED.iter().any(|policy| {
        package.manifest.id == policy.id
            && (policy.roots.contains(&package.root())
                || (bundled_root == Some(package.root())
                    && semver::Version::parse(&package.manifest.version).is_ok_and(|v| {
                        let (major, minor, patch) = policy.minimum;
                        v < semver::Version::new(major, minor, patch)
                    })))
    })
}

pub(super) fn check(package: &Package, bundled_root: Option<&str>) -> Result<(), String> {
    if retired(package, bundled_root) {
        return Err(format!(
            "{} requires a retired renderer; install the current revision",
            package.manifest.id
        ));
    }
    Ok(())
}
