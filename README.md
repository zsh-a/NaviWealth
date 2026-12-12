# NaviWealth

在 Android 手机上记录花销与饮食，跟踪持仓和净资产，按周或按月回顾。

[下载最新 APK](https://github.com/zsh-a/NaviWealth/releases/latest/download/NaviWealth.apk) · [版本说明](https://github.com/zsh-a/NaviWealth/releases/latest) · [第一次使用](docs/guides/getting-started.md) · [备份与换机](docs/guides/backup-restore.md) · [项目文档](docs/index.md) · [CI](https://github.com/zsh-a/NaviWealth/actions/workflows/nsh-client.yml)

<p align="center">
  <img src="docs/assets/readme/today.png" width="24%" alt="今天：当天支出、摄入与最近记录">
  <img src="docs/assets/readme/records.png" width="24%" alt="记录：按日期排列的收支与餐食">
  <img src="docs/assets/readme/assets.png" width="24%" alt="资产：净资产趋势与账户余额">
  <img src="docs/assets/readme/review.png" width="24%" alt="回顾：一周摄入变化和记录覆盖情况">
</p>

在**今天**看支出与摄入，到**记录**按日历查漏补缺。**资产**汇总多币种账户、股票和 ETF 持仓，既能重算历史净值，也能保留当时的快照。**回顾**区分缺失记录和实际为零，方便比较开销、现金流与身体指标。

## 从一句话到一笔账

<img align="right" src="docs/assets/readme/assistant.png" width="24%" alt="个人助理：28 元面包支出的待确认卡片">

> 面包 28 元，用日常钱包。

在[个人助理](docs/guides/personal-agent.md)里说出金额和付款账户，核对日期、分类，再点**确认保存**。也可以拍照记餐，或追问「这周餐饮多花的钱，是因为次数多了，还是每次更贵了？」

**不配置模型也能使用。** 直接导入支付宝、微信或招行账单，离线解析、检查重复项后再入账。通过[扩展商店](docs/guides/extensions.md)按需添加建行账单、Garmin、AFU-WL 体脂秤、事件或订阅。

### 数据放在哪里？

没有 NaviWealth 账号、后端或跨设备同步。账本和对话保存在应用私有目录，SQLite 数据库本身未加密。换机前请导出带照片的[口令加密备份](docs/guides/backup-restore.md)。

收据 OCR 和记忆检索在本机运行。使用 AI 时，经你授权，应用会把本次输入、相关对话、记录和记忆等发送到你配置的模型服务。行情、联网搜索、设备集成和 WebDAV 各有自己的网络边界。[了解数据流向](docs/architecture/local-first.md)

<br clear="right">

以上截图来自 Android 模拟器，使用演示数据和本地脚本回放。

## 参与开发

[搭建环境](docs/development/setup.md)后，从 `main` 创建短分支，在仓库根目录运行：

```bash
./tool/check.sh --plan  # 查看改动涉及的检查
./tool/check.sh         # 运行本地检查
```

新增界面优先用[签名 TSX 扩展](extensions/README.md)。Rust 负责领域计算、授权、确认与恢复。提交 Pull Request 前请按[测试策略](docs/testing/strategy.md)验证改动并更新对应文档。

[架构总览](docs/architecture/overview.md) · [设计规范](apps/nsh-client/DESIGN.md) · [路线图](docs/product/roadmap.md) · [发布流程](docs/operations/release.md) · [反馈问题](https://github.com/zsh-a/NaviWealth/issues)

Flutter 客户端与 Sync v3 后端已退役，历史源码见 [flutter-final](https://github.com/zsh-a/NaviWealth/tree/flutter-final)。
