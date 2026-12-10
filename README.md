<h1 align="center">NaviWealth</h1>

<p align="center">
  <strong>本地优先的个人财富与健康记录</strong><br>
  一部 Android 手机：记账、持仓、饮食与身体数据，全部留在设备上。
</p>

<p align="center">
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest"><img src="https://img.shields.io/github/v/release/zsh-a/NaviWealth?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://github.com/zsh-a/NaviWealth/actions/workflows/crates.yml"><img src="https://img.shields.io/github/actions/workflow/status/zsh-a/NaviWealth/crates.yml?style=flat-square&label=crates%20CI" alt="Rust domain crates CI"></a>
  <a href="https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/zsh-a/NaviWealth/nsh-checks.yml?style=flat-square&label=nsh%20checks" alt="NSH client CI"></a>
</p>

---

NaviWealth 是一个本地优先的个人应用：复式记账、证券持仓、拍照记餐与身体数据。客户端基于 [NSH](https://github.com/longbridge/nsh) 0.9.0，采用 [Extension-first 架构](docs/architecture/extension-platform.md)：用户界面、账单解析、外部健康集成与蓝牙体脂秤协议统一为签名 TypeScript/TSX 原生模块；Rust 宿主负责领域真相（`navi-finance`、`navi-health`）、能力边界、统一确认与原生恢复。应用内置 **6 个核心扩展**（四个主页面及净资产估算/快照历史、估值维护、基础账单导入），其余 **5 个可选扩展**（Garmin Health、AFU-WL 蓝牙秤、自定义事件、订阅追踪、建行账单导入）通过签名扩展商店按需安装。没有账号、没有后端、没有同步——只有设备上的 SQLite 和口令加密的本地备份。

<p align="center">
  <img src="docs/assets/readme/today.png" width="24%" alt="Today 今天">
  <img src="docs/assets/readme/records.png" width="24%" alt="Records 记录">
  <img src="docs/assets/readme/assets.png" width="24%" alt="Assets 资产">
  <img src="docs/assets/readme/review.png" width="24%" alt="Review 回顾">
</p>

<p align="center">
  <sub>今天 · 记录 · 资产 · 回顾 —— Android 模拟器真实运行效果（演示数据）</sub>
</p>

| 本地优先 | 设备端 AI | 为确认而设计 |
|---|---|---|
| 业务数据、助理线程、记忆与扩展数据保存在应用私有目录的 SQLite 中；仅导出的备份文件以口令加密。 | 用自己的密钥直连 Anthropic 或 OpenAI（Chat / Responses）接口；识别、摘要与多步工具编排全部在设备端运行。 | AI 提议、账单导入、蓝牙测量、长期记忆保存与扩展授权均须显式确认，写入原子提交并支持受保护撤销。 |

## 核心功能

- **复式记账与预算**：五类会计账户与个人用途分类，多币种（CNY / HKD / USD）分录与余额核对；内置支付宝 / 微信 / 招行账单离线解析，支持商店安装更多解析器（如建行）；支持可选月度 CNY 总支出预算。
- **个人助理（Personal Agent）**：底部单一入口通往永久主线程，并可在主题目录中创建专题、检索本地历史、查看持久任务、待确认事项与已批准记忆。文字和图片可在会话内生成可编辑记录卡，追问、修改、确认保存与回执都在同一时间线完成；支持本地记录查询、完整周期汇总、可选 Brave Search 网页检索、扩展能力调用以及自动分段上下文摘要。
- **持仓与估值**：支持 A 股 / 港股 / 美股 / ETF 买卖与分红、移动平均成本与已实现/未实现损益、离线证券目录搜索、腾讯行情、ECB 参考汇率、正面资产分布桑基图、估值维护，以及按需安装的估算历史与不可变净值快照。
- **健康与可选硬件/集成**：拍照估算记餐与收藏复记、体重记录；可通过扩展商店按需安装 **AFU-WL 蓝牙体脂秤**（通用 BLE 宿主 + 体成分估算）与 **Garmin Health**（Garmin 官方 Personal API 睡眠 / HRV / 静息心率 / 步数 / 消耗等）。
- **AI 原生回顾**：周 / 月视图、分类支出对比、月度现金流桑基图、精确净资产归因、摄入与体重/体脂趋势、自定义事件共现观测、每日笔记，以及仅引用宿主计算事实的 AI 周期解读。

## 架构与仓库结构

```text
apps/nsh-client/            NSH 原生宿主：四主 Tab 框架、Personal Agent、扩展管理与恢复、SQLite/查询队列、加密备份、Android 通用 BLE/分享宿主
crates/navi-finance/        复式账本、持仓、估值归因与证券目录业务真相
crates/navi-health/         餐食/收藏、营养、体重与回顾计算、体成分估算与按来源保存的穿戴观测模型
crates/navi-storage/        中性 SQLite 连接、版本迁移、快照与原子表替换
crates/navi-assistant/      固定版本 pi-rust 模型解析、原生 Agent 循环、统一模型请求与上下文摘要
crates/navi-extensions/     扩展清单、签名 .nshpkg 校验与类型化业务能力契约
crates/navi-ocr/            RustO! 本地收据识别与候选文本校验
extensions/                 11 个第一方 TypeScript/TSX 扩展源码（6 核心 + 5 商店）与共享 naviwealth-sdk
third_party/nsh-engine/     固定版本 NSH 0.9.0 引擎（含原生模块源码解析补丁）
third_party/market-data-rs/ 行情 SDK（腾讯源）
tool/asset_catalog/         证券目录源 CSV 与构建、校验、发布管线
```

## 快速开始

每个 Rust crate 都是独立的 Cargo 工作区（无根目录 `Cargo.toml`），测试使用锁定依赖 `--locked`：

```bash
git clone https://github.com/zsh-a/NaviWealth.git
cd NaviWealth
rustup toolchain install

cargo test --manifest-path crates/navi-storage/Cargo.toml --locked
cargo test --manifest-path crates/navi-finance/Cargo.toml --locked
cargo test --manifest-path crates/navi-health/Cargo.toml --locked
cargo test --manifest-path crates/navi-assistant/Cargo.toml --locked
cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked
cargo test --manifest-path crates/navi-ocr/Cargo.toml --locked
cargo test --manifest-path apps/nsh-client/Cargo.toml --locked
```

扩展工具链（需要安装固定版本的 NSH 0.9.0 CLI）：

```bash
npm ci --prefix extensions --ignore-scripts --no-audit
npm --prefix extensions run build   # 编译并签名生成安装包
npm --prefix extensions run check   # Biome 规范、类型、工具测试与安装包一致性检查
```

- 扩展开发与本地桌面热预览：见 [Extension Development](extensions/README.md)
- 本地环境与 WSL2 + Windows Android 模拟器调试：见 [Local Development](docs/development/local-development.md)
- 发布 APK 与扩展商店分发：由手动工作流（`nsh-vX.Y.Z` 标签 / `extension-store`）构建签名，见 [Branch Protection & Releases](docs/operations/branch-protection.md)

## 文档导航

| 主题 | 文档 |
|---|---|
| 文档总览 | [Documentation Index](docs/index.md) |
| AI Agent 任务路由 | [Agent Task Map](docs/agent-map.md) / [Agent Guide](AGENTS.md) |
| 产品范围 | [Product Scope](docs/product/product-scope.md) |
| 路线图与验收门禁 | [NSH Roadmap](docs/roadmap/roadmap-nsh.md) |
| 本地优先范围决策 | [Personal Local Scope](docs/architecture/personal-local-scope.md) |
| 扩展平台架构 | [Extension Platform Architecture](docs/architecture/extension-platform.md) |
| 个人助理架构 | [Personal Agent Architecture](docs/architecture/personal-agent.md) |
| 本地数据与资源运行时 | [Local Data & Resource Runtime](docs/architecture/data-runtime.md) |
| 客户端工程手册 & 设计规范 | [NSH Client](apps/nsh-client/README.md) · [Design System](apps/nsh-client/DESIGN.md) · [Android Host](apps/nsh-client/android/README.md) |
| 扩展开发指南 | [Extension Development](extensions/README.md) |
| 证券目录管线 | [Catalog Pipeline](tool/asset_catalog/README.md) |

> 历史上的 Flutter 客户端与 Sync v3 后端已于 2026-11-15 退役，源码归档于 `flutter-final` 标签。

## 参与项目

欢迎通过 Issue 提交问题与建议。代码贡献请从 `main` 创建短分支，完成对应工作区测试与文档校验后提交 Pull Request；CI 检查与发布策略见 [Branch Protection & Releases](docs/operations/branch-protection.md)。

<p align="center">
  <sub>Build a calmer, more private operating system for personal life.</sub>
</p>
