//! Replace exact shipped default-provider revisions with the current bundled
//! implementation. User-authored revisions, explicit grant decisions and
//! business data are not changed. The V5 Assets hero adds an approved local
//! portfolio-history read scope to the canonical first-party package.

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
    add_history: bool,
}

// Digests of exact shipped JSON bodies from the previous default-provider
// revisions (including 0.31.3), after Package::encode serialization. The canonical JSON sorts
// object keys but preserves every stored field, array order and script.
// Verified against the actual schema-55 Android test installation.
const RETIRED: &[Retired<'_>] = &[
    Retired {
        id: "asset-overview",
        previous: "4.1.7",
        digest: "2f8f5d55d46f4770d260dccf84fb15662d4e49918a5d2d0134d6f539b953de5c",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.7",
        digest: "b392119d5bb31cc6371e02f17a3594476e6d48e366a6aeb10969390706315d5d",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.7",
        digest: "6008a638b9cace5029dded4ce6d7192fa650a84e5ede2d9a1dab7a46302345d4",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.9",
        digest: "6c50ea24b78cb4ec47d4c90d3f451f897bca2f8dc84bb056621e8e100a674b52",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.6",
        digest: "8493113ef8bf4a134c2ac187b062b2913478e3bbb80e8ea085ce27ab2dd1c5ba",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.8",
        digest: "b9aa2780a9af3eeac02033fa6b8607a365f4d372bbe21fe3ae3444f5bf878df0",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.6",
        digest: "084f7bd1263a3d0770355253d1114944fe94d8575806029da3c61bd371940b40",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.6",
        digest: "13d25a6cd9f875f34d760e20d59e638c3026b1e7f38378dbdb05c54c20708eb1",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.7",
        digest: "129a7a7eefdc93a9085b53f0d0ac66c4723e6a0a7c054c1a13944f44a91ae9e6",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.5",
        digest: "c329b0cca8876f71ddb082b31ee313efa1ea965704b9f698c3ede31f69aea831",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.6",
        digest: "1bb90d37d86e4fdd1beab983adb2ac75c65191571aef40be4342f82c3e7c977b",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.5",
        digest: "0869136b0e07060a386b0ec691035503cc7e6ff6a7397095d51cd4bacc987bc2",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.4",
        digest: "9a45ca53edf6b7d1a22d333ef33e87733cf901b9d80e5041c12c2e6d4755df0c",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.5",
        digest: "9659a6172002b77ea2b66c685e7201480c381631b1cd9c52898d849f550f4c2a",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.6",
        digest: "94e4e355f31c86657c79968279c198d6ac8b7af8fde10d625f694a66d534d095",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.4",
        digest: "38f9dccc3bb5f33add9fd447aecccd20a49e975cabea2e3bcb9bc7dc1301f0da",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.5",
        digest: "bf28aebc5762fc8899e1b33b293a0cec24c5651c550e62666ed06290ebfe158f",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.4",
        digest: "40db4b8929fd011b213891462c4a7146a58a8c5aa019f1247206343a107bb048",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.5",
        digest: "427953fe5d53351cf41bfde272f25810099700e75652ab4b54b964e1d305e7ab",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.3",
        digest: "eeb33e5bee858a1a54b0dbde08e20f585b2e44d155075ccecc644a6527bfdd93",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.4",
        digest: "9a92d9b8a7d52d4d4acc812858ad0f1e0a1551a12c5b82e3bc2fe0109a1161e5",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.3",
        digest: "86d8d1e4ae1f5bccb2f5f990f84c94ebb74441e6634fe78212364eb7acc2c3b3",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.3",
        digest: "64eb1568a928b58f0107da17d3ee03317a42770639117a80e8552972d9f054b2",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.4",
        digest: "f17798fbbaf2e9d5a9f06b9129cfcacc636a27e10f7ac25d510943408b52be8b",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.2",
        digest: "d667c9ff8981ed84594697bfae4eba47ba3a0875a8c5dd42938f407ddc79e462",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.3",
        digest: "2f7ff1abc6876fa1461e5f0aecba6013ac1f3173c54f79c1a8ca169eef74bb1d",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.2",
        digest: "a19da4e96734e64184723cf1f87f0171ed2e95c047cb9a5b502311b80a9c7c70",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.2",
        digest: "4ee0993b54e930c99915e6ddae55e142432529c06c2246afbfadd9bd7ea971fc",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.3",
        digest: "668c34d570c21ae1de495b5026592d94b068e99890ac20b196b5ce97aa1df190",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.1",
        digest: "92d5cf8db8da6c9b5e3ce0c9bb83e09db5c28395d017be01c57aa8c4867f4d4d",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.2",
        digest: "cab5011723ce1367947f024771240d6bf4fc55975268deaae664ffdf4003cb09",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.1",
        digest: "2d3f1e48180b7a3db9877ae2e7b7e176435aa403a2d480a06c8fc6e65ed8ae44",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.1",
        digest: "182d85a5fc4aeaee96dd59398b691b3dd8d2998c40e11e4f0d488ae415d7cdc5",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.2",
        digest: "9ba2c37c405f6d45a90631812807fdfc3628aa5e4400c7d8297f0412d3ffdc82",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.1",
        digest: "6a0990069ec227520d7886f292389e09c81226d4dd93611410d8f2d93ae28932",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "2.0.0",
        digest: "ead09954531d705b48821f016d7ddbe475906b079019d2991e4a8cfa293edc86",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.1",
        digest: "cc2f01a97645cec995f235724fdab7b4bfdefe2a829ded464fbc054ee6d46dcd",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "2.0.0",
        digest: "e468c976cf8a731ebfb302d1cb32ce654558e515b31709a0b760d6e5cdc8f0ce",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.1.0",
        digest: "71eb4989540789cb17b42e2cd64420cf92dff439f9b4ce44572e0c04c511e991",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.1.0",
        digest: "3976dd7baee02cbc069b02e4fc997c62be953f087b0fd71fe429190408deb8b7",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.1.0",
        digest: "d53d661347e70b159c7b6774ccfdca0bb284f53b7f8b562e27552a50341782c0",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "2.0.0",
        digest: "b71b688e8cead301f15ad0941de49d35b0d21198a05853da6bb27f4c1453fa37",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "4.0.0",
        digest: "2fd75c704089adb7cb432542fa2ef8d1a1114713d134b0d482ccfb81a52b8ac1",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "2.0.0",
        digest: "da34e4f2695bf3e17775f627618c828d8dbcaacb4841a701e994e7eacc9e15d9",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "1.0.1",
        digest: "94fbf42b50fabc79ebfc2a29b1130c12cfd4e7bf92075bc304a51d0a23c203f2",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "1.2.1",
        digest: "fe9d6678b1a0818eb000c71d9fdbb9d1a7841171503acb59f13c5f8cdb8bd0eb",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "3.0.1",
        digest: "0f3c0df5162be05cdbf6d3289e8a86fef8565eae7951d08af15e2246b99824df",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "1.5.2",
        digest: "148941537f1cf695957f799b3b4e6cb97046b91e05556102445bef289ab3af36",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "1.1.2",
        digest: "978cf7c41e5e4c4f8a675d73ca8efa351ec4c3deb517662af391d86b3246b3ed",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "1.2.0",
        digest: "789898cf0038acf927bdd6f8a3561718d60f96217dd86174ad83aab59c5f61f9",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "3.0.0",
        digest: "607896463934cdb0b0eb6f91f5a0107d9214e37862f54122321b0e274eedeac1",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "1.5.1",
        digest: "73a2eb05d7b357d63925129ed193008753bb07cf2d71c11466cf0ba8f16803bf",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "1.1.1",
        digest: "2aa4375a5775b0bcd06d53559c7e1f2f8e89cd5e645c68e445ff507793063414",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
    },
    Retired {
        id: "today-overview",
        previous: "1.0.0",
        digest: "631820e1b2659daf92e6766d644bbac863468ab7db367f89de855784ff0fe3ac",
        replacement: "2.1.10",
        package: examples::TODAY_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "records-overview",
        previous: "1.1.0",
        digest: "af542bd34ee4fe804d625c8d3c85949826d4c415da0b40d1a54ae0759bb1f546",
        replacement: "2.0.8",
        package: examples::RECORDS_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "review-overview",
        previous: "1.5.0",
        digest: "55c65d33580336d20d4a52f96da6e21d2d0ea4d59c4b488bd4559fdf6320f597",
        replacement: "2.1.8",
        package: examples::REVIEW_OVERVIEW,
        add_history: false,
    },
    Retired {
        id: "asset-overview",
        previous: "2.3.2",
        digest: "2d17f9d4dad456bb606bf88f05f71b3aebb24c9f87e3385cf2b5b3ce29f70959",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: true,
    },
    Retired {
        id: "asset-overview",
        previous: "2.3.0",
        digest: "44694f56122e7b616f117428895edc750a765e618608461c77b24792a5160629",
        replacement: "4.1.8",
        package: examples::ASSET_OVERVIEW,
        add_history: true,
    },
    Retired {
        id: "valuation-maintenance",
        previous: "1.1.0",
        digest: "e601a6188ba21c037d96ed00427563b46b8bc485e7a633c60d5c649399e48712",
        replacement: "2.0.7",
        package: examples::VALUATION_MAINTENANCE,
        add_history: false,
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
    // Host API 3 is a visual runtime cutover; exact trusted revisions may move
    // across the API only when their capability declarations are unchanged.
    manifest.as_object_mut()?.remove("api")?;
    manifest.sort_all_objects();
    Some(manifest)
}

fn replacement_manifest_matches(old: &str, new: &str, add_history: bool) -> bool {
    let Some(mut old) = manifest_without_version(old) else {
        return false;
    };
    let Some(mut new) = manifest_without_version(new) else {
        return false;
    };
    if add_history {
        let Some(permissions) = new["permissions"].as_array_mut() else {
            return false;
        };
        if !permissions
            .iter()
            .any(|permission| permission == "read-portfolio-history")
        {
            return false;
        }
        permissions.retain(|permission| permission != "read-portfolio-history");
        if new["inputs"]["portfolio_history_days"].as_u64() != Some(366) {
            return false;
        }
        new["inputs"]
            .as_object_mut()
            .expect("checked input object")
            .remove("portfolio_history_days");
    }
    // The exact reviewed Today revision adds opt-in agent capabilities. No
    // grant is created: existing owners must explicitly enable both switches.
    if old["id"] == "today-overview"
        && new["id"] == "today-overview"
        && old.get("agent_contexts").is_none()
        && old.get("model_tasks").is_none()
        && new.get("agent_contexts").is_some()
        && new.get("model_tasks").is_some()
    {
        let Some(manifest) = new.as_object_mut() else {
            return false;
        };
        if manifest.remove("agent_contexts").is_none() || manifest.remove("model_tasks").is_none() {
            return false;
        }
        let Some(permissions) = manifest
            .get_mut("permissions")
            .and_then(Value::as_array_mut)
        else {
            return false;
        };
        permissions
            .retain(|permission| permission != "assistant-tools" && permission != "model-tasks");
    }
    if old["id"].as_str() == Some("records-overview")
        && new["id"].as_str() == Some("records-overview")
        && let Some(routes) = old["routes"].as_array_mut()
    {
        routes.retain(|route| {
            !matches!(
                route["id"].as_str(),
                Some("record-detail" | "record-calendar")
            )
        });
    }
    old == new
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
            && replacement_manifest_matches(&body, &encoded, retired.add_history)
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
                if retired.add_history {
                    // Only the exact first-party revision can gain this new local
                    // read scope. Existing explicit denials remain authoritative.
                    connection.execute(
                        "INSERT OR IGNORE INTO ext_grants VALUES(?1,'read-portfolio-history',1)",
                        [retired.id],
                    )?;
                }
                if retired.id == "today-overview"
                    && manifest_without_version(&body).is_some_and(|manifest| {
                        manifest.get("agent_contexts").is_none()
                            && manifest.get("model_tasks").is_none()
                    })
                {
                    // The previous manifest never declared either permission.
                    // No historic row can authorize this new exposure.
                    for permission in ["assistant-tools", "model-tasks"] {
                        connection.execute(
                            "INSERT INTO ext_grants VALUES(?1,?2,0) ON CONFLICT(ext,permission) DO UPDATE SET granted=0",
                            params![retired.id, permission],
                        )?;
                    }
                }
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
    fn records_upgrade_retires_only_the_old_detail_and_calendar_routes() {
        let current = Package::parse(examples::RECORDS_OVERVIEW).unwrap();
        let new = current.encode().unwrap();
        let mut old: Value = serde_json::from_str(&new).unwrap();
        old["manifest"]["routes"].as_array_mut().unwrap().insert(0, serde_json::json!({
            "id": "record-detail", "title": "记录详情", "params": { "kind": "text", "id": "text", "day": "day" }
        }));
        old["manifest"]["routes"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id": "record-calendar", "title": "记录日历", "params": { "day": "day" }
            }));
        let encoded = old.to_string();
        assert!(replacement_manifest_matches(&encoded, &new, false));
        old["manifest"]["permissions"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("read-today"));
        assert!(!replacement_manifest_matches(&old.to_string(), &new, false));
    }

    #[test]
    fn canonical_today_upgrade_keeps_agent_grants_off() {
        let replacement = Package::parse(examples::TODAY_OVERVIEW).unwrap();
        let id = replacement.manifest.id.as_str();
        let encoded = replacement.encode().unwrap();
        let mut old: Value = serde_json::from_str(&encoded).unwrap();
        let manifest = old["manifest"].as_object_mut().unwrap();
        manifest.remove("agent_contexts");
        manifest.remove("model_tasks");
        manifest.insert("version".into(), Value::String("old-fixture".into()));
        manifest["permissions"]
            .as_array_mut()
            .unwrap()
            .retain(|p| p != "assistant-tools" && p != "model-tasks");
        let digest = canonical_digest(old.clone()).unwrap();
        let connection = navi_storage::memory(super::super::MIGRATIONS).unwrap();
        connection
            .execute(
                "INSERT INTO ext_packages VALUES(?1,?2)",
                params![id, old.to_string()],
            )
            .unwrap();
        connection
            .execute("INSERT INTO ext_grants VALUES(?1,'read-today',1)", [id])
            .unwrap();
        let retired = Retired {
            id,
            previous: "old-fixture",
            digest: &digest,
            replacement: replacement.manifest.version.as_str(),
            package: examples::TODAY_OVERVIEW,
            add_history: false,
        };
        upgrade_one(&connection, &retired).unwrap();
        let active: String = connection
            .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(active, encoded);
        assert!(
            connection
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext=?1 AND permission='read-today'",
                    [id],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap()
        );
        for permission in ["assistant-tools", "model-tasks"] {
            assert!(
                !connection
                    .query_row(
                        "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
                        params![id, permission],
                        |row| row.get::<_, bool>(0)
                    )
                    .unwrap()
            );
        }
    }

    #[test]
    fn visual_provider_upgrade_preserves_existing_agent_grants() {
        for retired in RETIRED {
            let current = Package::parse(retired.package).unwrap();
            assert_eq!(current.manifest.version, retired.replacement);
        }
        let current = Package::parse(examples::TODAY_OVERVIEW).unwrap();
        let id = current.manifest.id.as_str();
        let mut previous: Value = serde_json::from_str(&current.encode().unwrap()).unwrap();
        previous["manifest"]["version"] = Value::String("previous-visual".into());
        let digest = canonical_digest(previous.clone()).unwrap();
        let connection = navi_storage::memory(super::super::MIGRATIONS).unwrap();
        connection
            .execute(
                "INSERT INTO ext_packages VALUES(?1,?2)",
                params![id, previous.to_string()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO ext_grants VALUES(?1,'assistant-tools',1),(?1,'model-tasks',0)",
                [id],
            )
            .unwrap();
        upgrade_one(
            &connection,
            &Retired {
                id,
                previous: "previous-visual",
                digest: &digest,
                replacement: current.manifest.version.as_str(),
                package: examples::TODAY_OVERVIEW,
                add_history: false,
            },
        )
        .unwrap();
        let active: String = connection
            .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(active, current.encode().unwrap());
        for (permission, expected) in [("assistant-tools", true), ("model-tasks", false)] {
            let actual: bool = connection
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
                    params![id, permission],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn canonical_asset_upgrade_adds_history_without_overriding_a_denial() {
        let replacement = Package::parse(examples::ASSET_OVERVIEW).unwrap();
        let id = replacement.manifest.id.as_str();
        let mut previous: Value = serde_json::from_str(&replacement.encode().unwrap()).unwrap();
        previous["manifest"]["version"] = Value::String("old-fixture".into());
        previous["manifest"]["permissions"]
            .as_array_mut()
            .unwrap()
            .retain(|permission| permission != "read-portfolio-history");
        previous["manifest"]["inputs"]
            .as_object_mut()
            .unwrap()
            .remove("portfolio_history_days");
        let digest = canonical_digest(previous.clone()).unwrap();
        let retired = Retired {
            id,
            previous: "old-fixture",
            digest: &digest,
            replacement: replacement.manifest.version.as_str(),
            package: examples::ASSET_OVERVIEW,
            add_history: true,
        };
        let body = serde_json::to_string(&previous).unwrap();
        for explicit_denial in [false, true] {
            let connection = navi_storage::memory(super::super::MIGRATIONS).unwrap();
            connection
                .execute("INSERT INTO ext_packages VALUES(?1,?2)", params![id, body])
                .unwrap();
            if explicit_denial {
                connection
                    .execute(
                        "INSERT INTO ext_grants VALUES(?1,'read-portfolio-history',0)",
                        [id],
                    )
                    .unwrap();
            }
            upgrade_one(&connection, &retired).unwrap();
            let active: String = connection
                .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(active, replacement.encode().unwrap());
            let history: bool = connection.query_row("SELECT granted FROM ext_grants WHERE ext=?1 AND permission='read-portfolio-history'", [id], |row| row.get(0)).unwrap();
            assert_eq!(history, !explicit_denial);
        }
    }

    #[test]
    fn retirement_changes_only_exact_code_and_preserves_owner_state() {
        let connection = navi_storage::memory(super::super::MIGRATIONS).unwrap();
        let replacement = Package::parse(examples::ASSET_OVERVIEW).unwrap();
        let id = replacement.manifest.id.as_str();
        let next = replacement.manifest.version.as_str();
        let mut retired_body: Value = serde_json::from_str(&replacement.encode().unwrap()).unwrap();
        retired_body["manifest"]["version"] = Value::String("old-fixture".into());
        retired_body["manifest"]["api"] = Value::String("2".into());
        retired_body["script"] = Value::String("retired script fixture".into());
        let body = serde_json::to_string(&retired_body).unwrap();
        let digest = canonical_digest(retired_body.clone()).unwrap();
        let retired = Retired {
            id,
            previous: "old-fixture",
            digest: &digest,
            replacement: next,
            package: examples::ASSET_OVERVIEW,
            add_history: false,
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
