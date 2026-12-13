# NaviWealth 文档

> NaviWealth is a local-first, extensible personal assistant for one Android phone. A Rust shell hosts signed TSX extensions, including the built-in finance and health tools. AI requests go to owner-configured models.

## 使用指南

- [第一次使用](guides/getting-started.md)：安装、导入账单、记录第一笔支出。
- [个人助理](guides/personal-agent.md)：核对记录卡、引用记录、补充或排队发送消息、管理记忆、在本机复盘。
- [备份与换机](guides/backup-restore.md)：保存照片、配置 WebDAV、预演恢复。
- [扩展与设备](guides/extensions.md)：安装扩展、连接设备、在对话中使用扩展工具，或用 AI 起草扩展。

## Product and design

- [Product scope](product/scope.md): Supported workflows, deliberately excluded features and record types.
- [Roadmap](product/roadmap.md): Open acceptance gates and conditions for adding capabilities.
- [Design brief](../apps/nsh-client/PRODUCT.md): Audience, priorities and product voice.
- [Design system](../apps/nsh-client/DESIGN.md): Porcelain & Ink, glass surfaces, navigation, motion and accessibility.

## Architecture

- [System overview](architecture/overview.md): Where to put a change and how reads, writes, installations and restores cross layers.
- [Local-first policy](architecture/local-first.md): Private storage, exports, consent and network destinations.
- [Data runtime](architecture/data-runtime.md): SQLite lifecycle, queries, caches, media and diagnostics.
- [Extension platform](architecture/extension-platform.md): Trust, permissions, provider routing and host capabilities.
- [Android hardware](architecture/android/hardware.md): Foreground BLE transport, permission and session lifecycle.
- [Android capture](architecture/android/capture.md): Shares, local receipt OCR, accessibility, notifications and SMS.
- [Android diagnostics](architecture/android/diagnostics.md): Trace history, retention and export.

## Personal Agent

- [Conversation lifecycle](architecture/agent/overview.md): From Send to receipt, persistence and code ownership.
- [Runtime](architecture/agent/runtime.md): Model consent, live corrections, queued messages, retries and Review readings.
- [Context](architecture/agent/context.md): Threads, composer shortcuts, references, compaction and image evidence.
- [Memory](architecture/agent/memory.md): Approval, scope, local retrieval and expiry.
- [Tools](architecture/agent/tools.md): Drafts, skills, reports, review plans, web and extensions.
- [Rust runtime API](../crates/navi-assistant/README.md): Standalone provider and loop contracts.

## Development

- [Local setup](development/setup.md): Rust workspaces, NSH, Android and WSL2.
- [NSH client](../apps/nsh-client/README.md): Feature layout, desktop previews, native adapters and backup format.
- [Android build](../apps/nsh-client/android/README.md): App-owned Kotlin host, Gradle and packaging.
- [Extension quickstart](../extensions/README.md): Build, sign and preview a package; bundled and optional inventory.
- [SDK patterns](development/extension-sdk.md): Queries, lists, contributions, grants and integration examples.
- [Installer artifacts](../crates/navi-extensions/examples/README.md): Regeneration and CCB reference import.
- [Securities catalog](../tool/asset_catalog/README.md): Source data, baking, validation and publication.
- [Third-party sources](../third_party/README.md): Pinned engine, market SDK, OCR and embedding models.

## Verification

- [Test strategy](testing/strategy.md): Pick a local check, register flows and run emulator tests.
- [Agent evaluation](testing/agent-evaluation.md): Local replay, retrieval baseline and opt-in live runs.
- [Device acceptance](testing/device-acceptance.md): Procedures for the signed phone build and real-model quality.
- [Android history](testing/android-evidence.md): Observations by host and transport version.
- [OCR comparison](../crates/navi-ocr/RESULTS.md): Historical prototype measurements and limitations.
- [Extension probes](../apps/nsh-client/tests/fixtures/extensions/README.md): Synthetic contract tests.
- [Statement fixtures](../extensions/statement-importers/tests/fixtures/README.md): Redacted parser examples and review corpus.

## Operations and contributing

- [CI policy](operations/ci.md): Branches, change selection, checks and concurrency.
- [Release operations](operations/release.md): Signing, APK publication, retries and independent Store releases.
- [Maintenance](operations/maintenance.md): Documentation changes, screenshots and retired services.
- [Task map](agent-map.md): Feature-specific code paths and minimum checks.
- [Contributor instructions](../AGENTS.md): Repository conventions, build rules and authorization.
- Project home ([中文](../README.md) · [English](../README.en.md)): Download the APK or report an issue.
