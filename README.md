# ![NaviWealth · 可扩展的个人智能助手](docs/assets/readme/banner.png)

<p align="center">
  <strong><a href="https://github.com/zsh-a/NaviWealth/releases/latest/download/NaviWealth.apk">下载 APK</a></strong> ·
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest">版本说明</a> ·
  <a href="docs/guides/getting-started.md">入门指南</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest"><img src="https://img.shields.io/github/v/release/zsh-a/NaviWealth" alt="GitHub Release"></a>
  <a href="https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-client.yml"><img src="https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-client.yml/badge.svg?branch=main" alt="CI · main"></a>
</p>

**NaviWealth** 是一款本地优先、可自由扩展的个人助手，适用于 Android 8.0 及以上的 ARM64 手机。内置财务与健康管理功能，支持接入自选 AI 模型、安装扩展，或通过自然语言创建自己的扩展。

数据由你掌握，能力按需扩展。

## AI 个人助理

「午餐 36 元，用微信零钱。」[个人助理](docs/guides/personal-agent.md)会生成可编辑的支出卡片，确认后才保存。选用支持图片的模型还能拍照记餐。

- **结合记录追问**　用 `@` 引用交易、账户或周报，问「上周餐饮支出增加，是次数多了，还是每次花得更多？」
- **专题与记忆**　旅行计划、阅读笔记可以分开聊。你决定助理记住哪些偏好、在哪些对话中使用、保留多久。
- **调用扩展工具**　授权「订阅追踪」后，助理可以根据近 90 天的人民币扣款记录，估算续费日期和金额。

## 扩展生态

从[扩展商店](docs/guides/extensions.md)按需安装扩展，分别管理权限。比如，用「通用事件」记录每次阅读的时长，就能在周报里看到这周读了多久。

- **接入服务与设备**　导入建行账单、查看 Garmin 步数和睡眠数据，或连接 AFU-WL 蓝牙体脂秤。
- **用 AI 制作扩展**　描述你想要的功能，助理会[起草扩展](docs/guides/extensions.md#用-ai-制作扩展)。你可以先审查草稿，再决定是否安装和授权。

## 内置功能

四个主页面、估值维护和基础账单导入由内置扩展提供，随应用更新。

- **自动记账**　导入微信、支付宝账单，或在本机识别付款凭证。疑似重复的交易会单独标出，确认后才入账。
- **预算与收支**　根据月度预算和剩余天数估算今天还能花多少，按类别查看支出变化。
- **资产与投资**　跟踪净资产和[持仓盈亏](docs/assets/readme/holding.png)，用折线图或日、周、月 K 线查看股票和 ETF 走势。
- **饮食与健康**　餐食、体重和收支共用一条时间线，按周或按月回顾支出、热量摄入和体重变化。

<p align="center">
  <a href="docs/assets/readme/records.png"><img src="docs/assets/readme/records.png" width="30%" alt="同一天的支出、餐食、体重和步数"></a>&ensp;
  <a href="docs/assets/readme/candles.png"><img src="docs/assets/readme/candles.png" width="30%" alt="沪深 300 ETF 的日 K 图，选中交易日可查开盘、最高、最低、收盘价和成交量"></a>&ensp;
  <a href="docs/assets/readme/review.png"><img src="docs/assets/readme/review.png" width="30%" alt="上周支出 1,510 元，日均摄入 1,494 千卡，体重 68.6 千克"></a>
</p>

<details>
<summary>更多截图：AI 助理、扩展管理、交易查重</summary>

<p align="center">
  <a href="docs/assets/readme/assistant.png"><img src="docs/assets/readme/assistant.png" width="30%" alt="个人助理拟好 36 元午餐支出，等待确认推断的微信零钱账户"></a>&ensp;
  <a href="docs/assets/readme/extensions.png"><img src="docs/assets/readme/extensions.png" width="30%" alt="扩展管理：六项内置功能、扩展商店和「用 AI 制作」入口"></a>&ensp;
  <a href="docs/assets/readme/duplicate.png"><img src="docs/assets/readme/duplicate.png" width="30%" alt="对照 38.50 元的银行扣款短信和微信支付记录，可移出凭证或选为另一笔"></a>
</p>

</details>

*截图来自 Android 开发版，使用演示数据。*

## 本地优先

记录和对话保存在手机上，不做跨设备同步。无需注册，不配置模型也能导入账单、识别凭证和查看趋势。经你授权后，助理可向所选模型发送文字、照片、相关记录和扩展查询结果。[了解数据去向](docs/architecture/local-first.md)

支持导出加密备份，也可以自动备份到自己的 WebDAV 目录。每日自动备份不含照片，换机前请[手动备份照片和记录](docs/guides/backup-restore.md)。

## 开发与贡献

用 `naviwealth-sdk` 编写签名的 TypeScript 扩展，为应用添加页面、账单解析器或助理可调用的只读工具。Rust 宿主统一管理权限、确认和恢复。

[开发环境](docs/development/setup.md) · [架构概览](docs/architecture/overview.md) · [扩展开发](extensions/README.md) · [文档索引](docs/index.md)

欢迎在 [Issues](https://github.com/zsh-a/NaviWealth/issues) 提交建议或报告问题。复现问题时请使用模拟数据，避免上传真实账单、照片或密钥。
