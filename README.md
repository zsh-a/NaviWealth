<h1 align="center">NaviWealth</h1>

<p align="center">
  <strong>本地优先的个人财富与健康记录</strong><br>
  一部 Android 手机：记账、持仓、饮食与身体数据，全部留在设备上。
</p>

<p align="center">
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest"><img src="https://img.shields.io/github/v/release/zsh-a/NaviWealth?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://github.com/zsh-a/NaviWealth/actions/workflows/crates.yml"><img src="https://github.com/zsh-a/NaviWealth/actions/workflows/crates.yml/badge.svg" alt="Rust domain crates CI"></a>
</p>

---

NaviWealth 是一个本地优先的个人应用：复式记账、证券持仓、拍照记餐和 Garmin 身体数据。客户端使用 [NSH](https://github.com/longbridge/nsh)，采用 [Extension-first 架构](docs/architecture/extension-first.md)：四个主页面、独立资产功能、扩展贡献和非视觉处理函数统一采用原生 TypeScript/TSX 模块，支持独立安装。应用只预装四个主页面和估值维护，其余八个产品扩展通过扩展商店按需安装。Rust 宿主负责领域能力、统一确认与原生恢复，业务真相在 `navi-finance` 与 `navi-health` 两个 Rust crate 里。没有账号、没有后端、没有同步——只有设备上的 SQLite 和口令加密的本地备份。

<p align="center">
  <img src="docs/assets/readme/records.png" width="30%" alt="Records 流水">
  <img src="docs/assets/readme/assets.png" width="30%" alt="Assets 资产">
  <img src="docs/assets/readme/review.png" width="30%" alt="Review 回顾">
</p>

<p align="center">
  <sub>流水 · 资产 · 周回顾 —— 模拟器上的真实应用（演示数据）</sub>
</p>

| 本地优先 | 设备端 AI | 为确认而设计 |
|---|---|---|
| 业务数据、助手会话与记忆保存在应用私有目录的 SQLite 中；备份是本地口令加密文件。 | 用自己的模型密钥直连 Anthropic 或 OpenAI 接口；识别与助手编排在设备端运行。 | AI 与导入的业务变更都需确认；助手保存长期记忆也先征得确认。 |

## 功能

- **记账**：复式分录（五类账户），支付宝 / 微信 / 招行账单导入，跨币种（CNY / HKD / USD）与余额核对；月度预算。
- **个人助理**：底部一个入口通往永久主线程；可主动创建专题，在主题目录搜索历史、查看任务、待确认事项和记忆。文字和图片可生成会话内的记录卡片，补充问答、修改和确认保存都在同一处；保存后保留回执，继续聊天。未发送内容、图片和待确认草稿随会话保留。
- **通用助手**：查询本地记录、保存经确认的跨任务记忆、执行可停止的多步任务。网页搜索可配置自己的 Brave Search 密钥。财务与健康汇总复用领域计算；长对话、模型切换和独立任务使用分段上下文，保留原文并在同一线程中续聊。
- **持仓**：支持买卖 / 分红，移动平均成本与损益，证券目录搜索（A股 / 港股 / 美股 / ETF），腾讯行情，历史价格与净资产趋势。
- **健康**：拍照识别记餐、体重记录、Garmin 官方 Personal API（睡眠 / HRV / 静息心率 / 步数等）。
- **回顾**：周 / 月视图、分类支出对比、净资产变化、摄入与体重趋势。

## 仓库结构

```text
apps/nsh-client/            NSH 原生宿主：页面框架、能力适配与恢复、存储、TSX 体脂秤交互、Kotlin BLE
crates/navi-finance/        复式账本、持仓与证券目录的业务真相
crates/navi-health/         餐食与收藏模型、持久化、营养、健康汇总与按来源保存的穿戴设备观测
crates/navi-storage/        中性的 SQLite 迁移、快照与原子表替换
crates/navi-assistant/      pi-rust 模型适配、识别与通用助手运行时
crates/navi-extensions/     应用扩展：清单、类型化业务契约和权限验证
extensions/                 独立扩展 manifest、TypeScript/TSX 模块和共享 SDK
third_party/market-data-rs/ 行情 SDK（腾讯源）
tool/asset_catalog/         证券目录源数据与构建、校验、发布工具链
```

## 快速开始

```bash
git clone --recursive https://github.com/zsh-a/NaviWealth.git
cd NaviWealth
rustup toolchain install

rtk cargo test --manifest-path apps/nsh-client/Cargo.toml --locked
rtk cargo test --manifest-path crates/navi-finance/Cargo.toml --locked
rtk cargo test --manifest-path crates/navi-health/Cargo.toml --locked
rtk cargo test --manifest-path crates/navi-assistant/Cargo.toml --locked
rtk cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked
```

PR 和相关 push 自动运行领域、客户端、混合 TSX 与 Android 宿主检查，无需发布密钥。
开发扩展见 [TypeScript 扩展开发指南](extensions/README.md)。先运行 `npm ci --prefix extensions --ignore-scripts --no-audit`，再用 `npm --prefix extensions run build` 构建安装包，`npm --prefix extensions run check` 检查代码规范、类型与生成物。
Android 调试（含 WSL2 + Windows 模拟器拓扑）见 [Local Development](docs/development/local-development.md)；发布 APK 由 `nsh client` 手动工作流构建签名，使用 `nsh-vX.Y.Z` 标签。

## 文档导航

| 主题 | 文档 |
|---|---|
| 项目总览 | [Documentation Index](docs/index.md) |
| Agent 任务路由 | [Agent Task Map](docs/agent-map.md) |
| 产品范围 | [Product Scope](docs/product/product-scope.md) |
| 路线图 | [NSH Roadmap](docs/roadmap/roadmap-nsh.md) |
| 范围决策 | [Personal Local Scope](docs/architecture/personal-local-scope.md) |
| Extension-first 目标架构 | [Extension-first Architecture](docs/architecture/extension-first.md) |
| 本地数据与资源运行时 | [Data Runtime](docs/architecture/data-runtime.md) |
| Agent Runtime | [Current Architecture](docs/architecture/agent-runtime-current.md) |
| 证券目录 | [Catalog Pipeline](tool/asset_catalog/README.md) |
| 本地开发 | [Local Development](docs/development/local-development.md) |

> 历史上的 Flutter 客户端与 Sync v3 后端已于 2026-11-15 退役，源码保留在 `flutter-final` 标签。

## 参与项目

欢迎通过 Issue 提交问题与建议。代码贡献请从 `main` 创建短分支，完成相关测试后提交 Pull Request；分支保护与必需检查见 [Branch Protection](docs/operations/branch-protection.md)。

<p align="center">
  <sub>Build a calmer, more private operating system for personal life.</sub>
</p>
