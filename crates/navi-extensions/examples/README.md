# Generated Extension Installers

These `.nshpkg` artifacts and `roots.json` are generated from the TypeScript packages in [`extensions/`](../../../extensions/README.md) using `npm --prefix extensions run build`. **Do not edit generated installers by hand.**

- Each `.nshpkg` signs the compiled named ES module (or empty source for metadata-only packages) and its business manifest asset (`extension.json`); private signing keys are ephemeral and never committed.
- Package contracts are verified by [`examples.rs`](../src/examples.rs) (`cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked`).
- Capability test fixtures live separately under `apps/nsh-client/tests/fixtures/extensions/`.

See the [package inventory](../../../extensions/README.md#package-inventory) for distribution and roles. `BUILT_INS` in [examples.rs](../src/examples.rs) determines which packages ship in the APK. The [offline catalog](../../../extensions/store-offline.json) describes optional installers.

## CCB Sample Fixture (`ccb-statement.csv`)

`ccb-statement.csv` is a synthetic 6-row representative CSV matching the bundled [CCB reader](../../../extensions/statement-importers/src/ccb.ts) (separate from the package's unit-test sample). A canceled reversal row is skipped; the 5 valid rows total **CNY 806.40** spending and **CNY 12,003.12** income (net **+CNY 11,196.72** to the mapped checking account). Importing still goes through the ordinary owner-confirmed statement review with atomic batch Undo.
