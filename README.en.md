# ![NaviWealth · An Extensible Personal Assistant](docs/assets/readme/banner-en.png)

<p align="center">
  <strong><a href="https://github.com/zsh-a/NaviWealth/releases/latest/download/NaviWealth.apk">Download APK</a></strong> ·
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest">Releases</a> ·
  <a href="docs/guides/getting-started.md">Guide</a> ·
  <a href="README.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest"><img src="https://img.shields.io/github/v/release/zsh-a/NaviWealth" alt="GitHub Release"></a>
  <a href="https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-client.yml"><img src="https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-client.yml/badge.svg?branch=main" alt="CI · main"></a>
</p>

**NaviWealth** is a local-first, extensible personal assistant for ARM64 phones running Android 8.0 or later. Finance and health tools come built in. Connect an AI model of your choice, install extensions or describe a new extension in your own words.

Keep control of your data. Add the tools you need.

## AI assistant

“Lunch, ¥36, paid from my WeChat balance.” The [Personal Agent](docs/guides/personal-agent.md) turns that sentence into an editable expense card. With an image-capable model, you can also log a meal from a photo. You review each draft before saving.

- **Ask about your records** — Use `@` to reference a transaction, account or weekly report. Ask “Did I spend more on dining last week because I ate out more often or spent more per meal?”
- **Topics and memory** — Keep travel plans and reading notes in separate conversations. Choose which preferences to save, where they apply and when they expire.
- **Use extension tools** — Grant access to Subscription Tracking and ask “Which subscriptions are coming up for renewal?” The extension estimates renewal dates and amounts from the last 90 days of CNY payments.

## Extensions

Choose what to install from the [Extension Store](docs/guides/extensions.md) and manage permissions for each extension. For example, log reading sessions in General Events to see your weekly reading time.

- **Services and devices** — Import China Construction Bank statements, add steps and sleep data from Garmin or connect an AFU-WL Bluetooth scale.
- **Create with AI** — Describe what you need and the assistant can [draft an extension](docs/guides/extensions.md#用-ai-制作扩展). Review the proposal before deciding whether to install it and grant permissions.

## Built-in features

Bundled extensions power Today, Records, Assets, Review, valuation tools and basic statement imports. They update with the app.

- **Payment capture** — Import WeChat and Alipay statements or scan receipts on your phone. NaviWealth flags possible duplicates for your review before saving.
- **Budgeting** — See how much you can spend today based on your monthly budget and the days left. Compare spending by category.
- **Investments** — Track net worth and [portfolio performance](docs/assets/readme/holding.png). Explore stock and ETF prices with line charts or daily, weekly and monthly candlesticks.
- **Health** — See meals, weight and spending on one timeline. Compare spending, calorie intake and weight trends by week or month.

<p align="center">
  <a href="docs/assets/readme/records.png"><img src="docs/assets/readme/records.png" width="30%" alt="Spending, meals, weight and steps on one daily timeline"></a>&ensp;
  <a href="docs/assets/readme/candles.png"><img src="docs/assets/readme/candles.png" width="30%" alt="Daily candlesticks for the CSI 300 ETF with prices and volume for the selected trading day"></a>&ensp;
  <a href="docs/assets/readme/review.png"><img src="docs/assets/readme/review.png" width="30%" alt="Weekly spending of ¥1,510, average daily intake of 1,494 kcal and weight of 68.6 kg"></a>
</p>

<details>
<summary>More screenshots: AI assistant, extensions and duplicate review</summary>

<p align="center">
  <a href="docs/assets/readme/assistant.png"><img src="docs/assets/readme/assistant.png" width="30%" alt="A proposed ¥36 lunch expense awaiting confirmation of the suggested WeChat account"></a>&ensp;
  <a href="docs/assets/readme/extensions.png"><img src="docs/assets/readme/extensions.png" width="30%" alt="Extensions: six built-in packages, the Store tab and Create with AI"></a>&ensp;
  <a href="docs/assets/readme/duplicate.png"><img src="docs/assets/readme/duplicate.png" width="30%" alt="A ¥38.50 bank text matched to an existing WeChat payment, with options to dismiss or record separately"></a>
</p>

</details>

*Development build with sample data. The screenshots and user guides are in Simplified Chinese.*

## Local first

Records and conversations stay on your phone without cross-device sync. No account is required. Statement imports, receipt recognition and trend analysis work without a model. With your consent, the assistant can send text, photos, relevant records and extension results to the model you choose. [What leaves the phone?](docs/architecture/local-first.md#what-can-leave-the-phone)

Export an encrypted backup or enable daily backups to your own WebDAV folder. Daily backups omit photos, so [make a manual backup with photos](docs/guides/backup-restore.md) before switching phones.

## Development

Use `naviwealth-sdk` to build signed TypeScript extensions that add pages, statement parsers or read-only tools for the assistant. The Rust host manages permissions, confirmation and recovery.

[Setup](docs/development/setup.md) · [Architecture](docs/architecture/overview.md) · [Extensions](extensions/README.md) · [Docs](docs/index.md)

Share ideas or report bugs in [Issues](https://github.com/zsh-a/NaviWealth/issues). Use sample data and leave out real statements, personal photos and API keys.
