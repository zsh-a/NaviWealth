# ![NaviWealth · An Extensible Personal Assistant](docs/assets/readme/banner-en.png)

<p align="center">
  <strong><a href="https://github.com/zsh-a/NaviWealth/releases/latest/download/NaviWealth.apk">Download for Android</a></strong> ·
  <a href="docs/guides/getting-started.md">Get started (中文)</a> ·
  <a href="docs/index.md">Guides (中文)</a> ·
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest">Release notes</a> ·
  <a href="README.md">简体中文</a>
</p>

NaviWealth puts spending, meals and weight on one timeline. Record familiar payments automatically, then look back at where your money went and how your eating habits and weight changed over the week.

For ARM64 phones running Android 8.0 or later. No signup. Import statements, recognize receipts and explore trends without a model.

<p align="center">
  <a href="docs/assets/readme/today.png"><img src="docs/assets/readme/today.png" width="31%" alt="Today: two purchases totaling ¥60 and a 644 kcal meal"></a>
  <a href="docs/assets/readme/records.png"><img src="docs/assets/readme/records.png" width="31%" alt="Purchases, weight and meals grouped by day"></a>
  <a href="docs/assets/readme/review.png"><img src="docs/assets/readme/review.png" width="31%" alt="Week to date: ¥334 spent, 732 kcal per logged day and 68.6 kg"></a>
</p>

## Start with lunch

- **[Capture a payment](docs/guides/recording.md).** With capture and automatic posting enabled, new payments can post when both the account and merchant category match confirmed rules. Review possible duplicates and conflicting evidence.
- **[Tell the assistant](docs/guides/personal-agent.md).** “Lunch, ¥36, paid from my everyday wallet.” Check the editable card before saving it. With an image-capable model, you can also log a meal from a photo.
- **[Check your assets](docs/guides/assets.md).** Compare balances, debts and holdings. See how cash flow and market prices contributed to the change in net worth.
- **[Review the week](docs/guides/review.md).** Drag between spending, intake and weight. Open a day or reference the report in a question: “Did I eat out more often or spend more per meal?”

<details>
<summary>See the assistant, assets and installed extensions</summary>

<p align="center">
  <a href="docs/assets/readme/assistant.png"><img src="docs/assets/readme/assistant.png" width="31%" alt="A ¥36 lunch draft waiting for account confirmation"></a>
  <a href="docs/assets/readme/assets.png"><img src="docs/assets/readme/assets.png" width="31%" alt="Net worth history and wallet balance"></a>
  <a href="docs/assets/readme/extensions.png"><img src="docs/assets/readme/extensions.png" width="31%" alt="Six bundled features and the option to create an extension with AI"></a>
</p>

</details>

*Screenshots use a Chinese Android emulator, sample records and scripted local replies.*

## Add what you need

Use the [Extension Store](docs/guides/extensions.md) for fixed expense planning, daily tracking, Garmin Health or the AFU-WL scale. You can also describe a feature and ask the assistant to draft an extension. You decide what to install and which permissions to grant.

## Data and privacy

Records and conversations stay on the phone without cross-device sync. With your consent, the assistant can send text, photos, relevant memories and tool results to the model you choose. [What can leave the phone?](docs/architecture/privacy.md#what-can-leave-the-phone)

Before upgrading from 0.31.72 to 1.0, [export your data and convert the backup](tool/backup-converter/README.md).

Export an encrypted backup or use your own WebDAV folder. WebDAV can back up photos incrementally. Before changing phones, [make a manual backup with photos](docs/guides/backup-restore.md).

## Contribute

[Development](docs/development/index.md) · [Build an extension](extensions/README.md) · [Architecture](docs/architecture/index.md) · [Report an issue](https://github.com/zsh-a/NaviWealth/issues)

Use synthetic examples in reports. Keep real statements, photos and credentials private.
