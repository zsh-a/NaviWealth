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

**Still on 0.31.72?** [Export your data and convert the backup](tool/backup-converter/README.md) before installing the new version.

<p align="center">
  <a href="docs/assets/readme/today.png"><img src="docs/assets/readme/today.png" width="31%" alt="Today: two purchases totaling ¥60 and a 644 kcal meal"></a>
  <a href="docs/assets/readme/records.png"><img src="docs/assets/readme/records.png" width="31%" alt="Purchases, weight and meals grouped by day"></a>
  <a href="docs/assets/readme/review.png"><img src="docs/assets/readme/review.png" width="31%" alt="Week to date: ¥334 spent, including ¥134 across six linked meals"></a>
</p>

Since [1.0.6](https://github.com/zsh-a/NaviWealth/releases/tag/nsh-v1.0.6), you can change [visual effects](docs/guides/getting-started.md#选择视觉效果) under **Settings → Appearance**. Choose **Simple** for solid backgrounds, **Frosted** for blur, or **Liquid** (the default) for highlights and refraction.

## Start with lunch

- **[Capture a payment](docs/guides/recording.md).** With capture and automatic posting enabled, new payments can post when both the account and merchant category match confirmed rules. If a bank text arrives after you’ve logged a WeChat payment, review it and link it to the original transaction.
- **[Tell the assistant](docs/guides/personal-agent.md).** “Lunch, ¥36, paid from my everyday wallet.” Check the editable card before saving it. Hold the two-star assistant button beside the dock to choose photos and log a meal with an image-capable model.
- **[Correct a record](docs/guides/recording.md#修改一条记录).** Swipe left or long-press an entry in Today or Records to see the available actions.
- **[Check your assets](docs/guides/assets.md).** Compare balances, debts and holdings. See how cash flow and market prices contributed to the change in net worth. Tap the eye icon to hide amounts on the overview.
- **[Review the week](docs/guides/review.md).** Tap the date to jump to a week or month, then open a day from the chart. Ask about a report: “Did I eat out more often or spend more per meal?”
- **[Track a goal](docs/guides/review.md#设定和调整目标).** Open Review → More → My goals to set a meal budget or protein target. Ask the assistant for a view, then pin it to Today for offline use.

<details>
<summary>See the assistant, assets and installed extensions</summary>

<p align="center">
  <a href="docs/assets/readme/assistant.png"><img src="docs/assets/readme/assistant.png" width="31%" alt="A ¥36 lunch and noodle bowl awaiting account confirmation, with a preview of 32 g of protein"></a>
  <a href="docs/assets/readme/assets.png"><img src="docs/assets/readme/assets.png" width="31%" alt="Net worth history and wallet balance"></a>
  <a href="docs/assets/readme/extensions.png"><img src="docs/assets/readme/extensions.png" width="31%" alt="The Installed tab lists all six built-in features"></a>
</p>

</details>

*Screenshots use a Chinese Android emulator, sample records and scripted local replies.*

## Add what you need

Open the [Extension Store](docs/guides/extensions.md) under **Settings → Extensions** to install or update daily tracking, fixed expense planning, Garmin Health or the AFU-WL scale. The updated extensions follow the app’s visual effects setting.

Review the publisher and requested permissions before installing an extension.

## Data and privacy

Records and conversations stay on the phone without cross-device sync. With your consent, the assistant can send text, photos, relevant memories and tool results to the model you choose. [What can leave the phone?](docs/architecture/privacy.md#what-can-leave-the-phone)

Export an encrypted backup or use your own WebDAV folder. WebDAV can back up photos incrementally. Before changing phones, [make a manual backup with photos](docs/guides/backup-restore.md).

## Contribute

[Development](docs/development/index.md) · [Build an extension](extensions/README.md) · [Architecture](docs/architecture/index.md) · [Report an issue](https://github.com/zsh-a/NaviWealth/issues)

Use synthetic examples in reports. Keep real statements, photos and credentials private.
