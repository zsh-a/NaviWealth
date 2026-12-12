# Branch policy and continuous integration

`main` is the only long-lived branch. Direct pushes are currently permitted without a GitHub branch-protection Ruleset, so CI acts as post-push validation on `main` and pre-merge validation on pull requests.

## One CI and Release Pipeline

`.github/workflows/nsh-client.yml` (**nsh client**) is the single entry for
pushes to `main`, pull requests and explicit APK release commits. The
[shared planner](../../tool/ci/plan.py) compares the event base to the candidate,
including both paths of a rename. Missing bases, manual dispatches, release
commits and changes to the pipeline itself select every relevant job.
A later push cancels only the same phase or crate on the same ref. Explicit
release, manual and Store runs have separate concurrency groups per run.

| Changes | Checks |
|---|---|
| Every push or PR, including Markdown within workspaces | Documentation links, anchors, images, paths and index consistency, architecture rules, release and CI tooling tests |
| Client or domain implementation, extensions or shared Rust inputs | Full client matrix in `nsh-checks.yml` |
| Individual Rust integration tests | Formatting, all-target Clippy and the owning flow group; shared helpers select all groups |
| Agent evaluation driver only | Local replay of 450 synthetic cases, never a live model |
| TSX tests or extension tooling tests | Client formatting, extension tooling and installer freshness, NSH types and mixed flows |
| Domain workspace | Format, strict Clippy and locked tests for the affected crate. Storage changes also test finance and health; shared Rust settings select all six |
| Android host, app metadata or icon | JVM tests and release lint; APK packaging includes both and replaces the separate host job |

The full client matrix runs six jobs in parallel: core (including signed Store
installation), Assistant and shell flows, remaining business flows, extension
flows, Agent replay, and mixed TSX with package validation. Rust jobs restore
one shared dependency cache; only core saves it. Mixed TSX and Android use
separate caches. Only jobs using the NSH CLI install it.

An explicit release or manual Android build on `main` builds ARM64 alongside
the full client, domain and documentation checks. Signing waits for all four.
Pushing the release tag does not trigger a second validation. The independent
Extension Store uses the same complete client matrix. The rolling securities
catalog workflow remains independent.

Local verification: `./tool/check.sh --plan` lists the affected checks;
`./tool/check.sh` runs the quick local checks, `./tool/check.sh --full` runs
the complete non-release gates, and `./tool/check.sh --ci PHASE` reproduces a
named CI phase. See [Local Development](../development/setup.md).

For signing, publishing and failed run recovery, see [release operations](release.md).
