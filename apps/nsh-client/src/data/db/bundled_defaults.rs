//! One-time retirement of four exact, previously shipped default-provider
//! revisions. Older native-page commands no longer exist; these known local
//! packages can move to the app's replacement without changing grants or
//! interpreting any obsolete script. Owner-authored bodies still need review.

use navi_extensions::{Package, examples};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

struct Retired<'a> {
    id: &'a str,
    previous: &'a str,
    digest: &'a str,
    replacement: &'a str,
    package: &'a [u8],
}

// Digests of JSON bodies for the four bundled revisions in e877e5d, after
// the original Package::encode serialization. The canonical JSON sorts
// object keys but preserves every stored field, array order and script.
// Verified against the actual schema-55 Android test installation.
const RETIRED: &[Retired<'_>] = &[
    Retired {
        id: "asset-overview",
        previous: "2.3.0",
        digest: "44694f56122e7b616f117428895edc750a765e618608461c77b24792a5160629",
        replacement: "2.3.2",
        package: examples::ASSET_OVERVIEW,
    },
    Retired {
        id: "asset-history",
        previous: "1.0.0",
        digest: "39877eb075f8a6c64bf703e2dd15f2b3879310c49c75529b06c0ed4e2bd7edb9",
        replacement: "1.0.1",
        package: examples::ASSET_HISTORY,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "1.1.0",
        digest: "e601a6188ba21c037d96ed00427563b46b8bc485e7a633c60d5c649399e48712",
        replacement: "1.1.1",
        package: examples::VALUATION_MAINTENANCE,
    },
    Retired {
        id: "recorded-net-worth",
        previous: "1.0.0",
        digest: "8f7c9354b6eafe7387c9c9464fedc40d811e87dfbfa6e05c4a775c6869e2e194",
        replacement: "1.0.1",
        package: examples::RECORDED_NET_WORTH,
    },
];

fn canonical_digest(mut value: Value) -> Option<String> {
    value.sort_all_objects();
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(serde_json::to_vec(&value).ok()?).iter() {
        write!(&mut hex, "{byte:02x}").ok()?;
    }
    Some(hex)
}

fn manifest_without_version(body: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(body).ok()?;
    let mut manifest = value.get("manifest")?.clone();
    manifest.as_object_mut()?.remove("version")?;
    manifest.sort_all_objects();
    Some(manifest)
}

fn exact(body: &str, retired: &Retired<'_>) -> bool {
    if body.len() > navi_extensions::MAX_PACKAGE_BYTES {
        return false;
    }
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    value["manifest"]["id"].as_str() == Some(retired.id)
        && value["manifest"]["version"].as_str() == Some(retired.previous)
        && canonical_digest(value).as_deref() == Some(retired.digest)
}

/// Called on both the opened database and the staged restore source, before
/// any current package validator sees the now-unsupported command contracts.
/// The transaction only replaces or removes explicitly retired code revisions.
pub(super) fn upgrade(connection: &Connection) -> rusqlite::Result<()> {
    let tx = connection.unchecked_transaction()?;
    for retired in RETIRED {
        upgrade_one(&tx, retired)?;
    }
    tx.commit()
}

fn upgrade_one(connection: &Connection, retired: &Retired<'_>) -> rusqlite::Result<()> {
    let active = connection
        .query_row(
            "SELECT body FROM ext_packages WHERE ext=?1",
            [retired.id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten();
    let archived: Option<String> = connection
        .query_row(
            "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
            params![retired.id, retired.previous],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(body) = active.filter(|body| exact(body, retired)) {
        let replacement =
            Package::parse(retired.package).map_err(|_| rusqlite::Error::InvalidQuery)?;
        let encoded = replacement
            .encode()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        // Do not reuse this permission-preserving path for a future package
        // with expanded inputs, capabilities or dependencies.
        if replacement.manifest.id == retired.id
            && replacement.manifest.version == retired.replacement
            && manifest_without_version(&body) == manifest_without_version(&encoded)
        {
            let conflict: Option<String> = connection
                .query_row(
                    "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
                    params![retired.id, retired.replacement],
                    |row| row.get(0),
                )
                .optional()?;
            if conflict.as_ref().is_none_or(|body| {
                Package::parse_revision(body.as_bytes(), retired.id, Some(retired.replacement))
                    .is_ok_and(|package| package == replacement)
            }) {
                connection.execute(
                    "UPDATE ext_packages SET body=?2 WHERE ext=?1",
                    params![retired.id, encoded],
                )?;
                if conflict.is_some() {
                    connection.execute(
                        "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
                        params![retired.id, retired.replacement],
                    )?;
                }
                log::info!(
                    "retired bundled extension {} {} -> {}",
                    retired.id,
                    retired.previous,
                    retired.replacement
                );
            }
        }
    }
    // The retired implementation cannot be rolled back to, and keeping it
    // would invalidate future exports. Custom revisions are not removed.
    if archived.as_ref().is_some_and(|body| exact(body, retired)) {
        connection.execute(
            "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
            params![retired.id, retired.previous],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retirement_changes_only_exact_code_and_preserves_owner_state() {
        let connection = navi_storage::memory(super::super::MIGRATIONS).unwrap();
        let replacement = Package::parse(examples::ASSET_OVERVIEW).unwrap();
        let id = replacement.manifest.id.as_str();
        let next = replacement.manifest.version.as_str();
        let mut retired_body: Value = serde_json::from_str(&replacement.encode().unwrap()).unwrap();
        retired_body["manifest"]["version"] = Value::String("old-fixture".into());
        retired_body["script"] = Value::String("retired script fixture".into());
        let body = serde_json::to_string(&retired_body).unwrap();
        let digest = canonical_digest(retired_body.clone()).unwrap();
        let retired = Retired {
            id,
            previous: "old-fixture",
            digest: &digest,
            replacement: next,
            package: examples::ASSET_OVERVIEW,
        };
        connection
            .execute("INSERT INTO ext_packages VALUES(?1,?2)", params![id, body])
            .unwrap();
        connection
            .execute("INSERT INTO ext_state VALUES(?1,0)", [id])
            .unwrap();
        connection
            .execute(
                "INSERT INTO ext_grants VALUES(?1,'read-portfolio',0), (?1,'read-account-details',1)",
                [id],
            )
            .unwrap();
        connection
            .execute("INSERT INTO ext_storage VALUES(?1,'{\"owner\":42}')", [id])
            .unwrap();
        connection
            .execute(
                "INSERT INTO ext_versions VALUES(?1,?2,?3,0)",
                params![id, retired.previous, body],
            )
            .unwrap();

        // Same ID/version is insufficient: a modified script keeps its body
        // and remains a reviewed recovery case.
        let mut tampered = retired_body.clone();
        tampered["script"] = Value::String("different owner script".into());
        let tampered = serde_json::to_string(&tampered).unwrap();
        connection
            .execute(
                "UPDATE ext_packages SET body=?2 WHERE ext=?1",
                params![id, tampered],
            )
            .unwrap();
        upgrade_one(&connection, &retired).unwrap();
        let active = || {
            connection
                .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap()
        };
        assert_eq!(active(), tampered);
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM ext_versions WHERE ext=?1",
                    [id],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            0,
            "only the exact retired archived code is removed"
        );

        // Key order is immaterial, but every normalized field remains bound.
        retired_body.sort_all_objects();
        let body = serde_json::to_string(&retired_body).unwrap();
        connection
            .execute(
                "UPDATE ext_packages SET body=?2 WHERE ext=?1",
                params![id, body],
            )
            .unwrap();
        upgrade_one(&connection, &retired).unwrap();
        assert_eq!(active(), replacement.encode().unwrap());
        let enabled: bool = connection
            .query_row("SELECT enabled FROM ext_state WHERE ext=?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!enabled);
        let grant = |permission| {
            connection
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
                    params![id, permission],
                    |r| r.get::<_, bool>(0),
                )
                .unwrap()
        };
        assert!(!grant("read-portfolio"));
        assert!(grant("read-account-details"));
        assert_eq!(
            connection
                .query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            "{\"owner\":42}"
        );
        upgrade_one(&connection, &retired).unwrap();
        assert_eq!(active(), replacement.encode().unwrap());
    }
}
