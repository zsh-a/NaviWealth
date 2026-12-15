# Develop NaviWealth

For a new feature, [build a small extension](../../extensions/README.md) first. For a host change, [set up the client](setup.md) and find the owning code in the [task map](../agent-map.md).

## Build and design

- [SDK recipes](extensions.md) — query, render, page through records and request actions.
- [NSH client](../../apps/nsh-client/README.md) — shell layout, shared controls and desktop preview.
- [Android host](../../apps/nsh-client/android/README.md) — system adapters, Gradle and packaging.
- [Product voice](../../apps/nsh-client/PRODUCT.md) and [design system](../../apps/nsh-client/DESIGN.md) — copy, layout, motion and accessibility.

## Verify and ship

- [Testing and CI](testing.md) — select a check and run an Android interaction.
- [Agent evaluation](evaluation.md) — local replay, retrieval checks and opt-in live evaluation.
- [Release](release.md) — APK signing, retries and independent Store publication.
- [Documentation](documentation.md) — update navigation, screenshots and generated links.

## Project references

- [Package artifacts](../../crates/navi-extensions/examples/README.md) · [Extension probes](../../apps/nsh-client/tests/fixtures/extensions/README.md) · [Statement fixtures](../../extensions/statement-importers/tests/fixtures/README.md)
- [Securities catalog](../../tool/asset_catalog/README.md) · [Third-party sources](../../third_party/README.md)
- [Contributor instructions](../../AGENTS.md) · [Owner archive checklist](../operations/owner-handoff.md)
