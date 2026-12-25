# ![NaviWealth · 可扩展的个人智能助手](docs/assets/readme/banner.png)

<p align="center">
  <strong><a href="https://github.com/zsh-a/NaviWealth/releases/latest/download/NaviWealth.apk">下载 Android 版</a></strong> ·
  <a href="docs/guides/getting-started.md">第一次使用</a> ·
  <a href="docs/index.md">使用指南</a> ·
  <a href="https://github.com/zsh-a/NaviWealth/releases/latest">版本说明</a> ·
  <a href="README.en.md">English</a>
</p>

NaviWealth 把收支、餐食和体重放在同一条时间线上。付款后可以自动记账，周末再看看钱花在了哪里、饮食和体重有哪些变化。

适用于 Android 8.0 及以上的 ARM64 手机。无需注册，导入账单、识别凭证和查看趋势都不需要 AI 模型。

**从 0.31.72 升级？** 安装前请先[导出并转换旧备份](docs/guides/backup-restore.md#从-03172-升级到-10)。

<p align="center">
  <a href="docs/assets/readme/today.png"><img src="docs/assets/readme/today.png" width="31%" alt="今天：两笔支出共 60 元，一餐 644 千卡"></a>
  <a href="docs/assets/readme/records.png"><img src="docs/assets/readme/records.png" width="31%" alt="记录：按日期查看支出、体重和餐食"></a>
  <a href="docs/assets/readme/review.png"><img src="docs/assets/readme/review.png" width="31%" alt="本周支出 334 元，6 餐关联付款，个人餐费 134 元"></a>
</p>

[1.0.6](https://github.com/zsh-a/NaviWealth/releases/tag/nsh-v1.0.6) 起，可以在「设置 → 外观」切换[视觉效果](docs/guides/getting-started.md#选择视觉效果)：选「简洁」用实色背景，选「磨砂」保留毛玻璃，默认的「通透」还会增加高光和折射。

## 从一笔午餐开始

- **[快捷支出](docs/guides/getting-started.md)**　在「今天」输入 36 元，核对账户和分类后保存。不需要模型，也能从「记录」补记昨天的午餐。
- **[自动记账](docs/guides/recording.md)**　开启凭证采集和自动入账后，只要付款账户和商户分类都匹配已确认的规则，常用付款就能自动记账。微信付款已入账，银行短信才到？核对后可以把短信关联到原交易。
- **[用一句话记录](docs/guides/personal-agent.md)**　「午餐 36 元，用日常钱包。」个人助理会准备一张可编辑的卡片，确认后才保存。长按右下角的双星按钮可直接选图，用支持图片的模型记餐。
- **[修改记录](docs/guides/recording.md#修改一条记录)**　在「今天」或「记录」左滑或长按一条记录，直接展开可用操作。
- **[核对资产](docs/guides/assets.md)**　查看余额、负债和持仓，分清净资产变化来自收支还是行情。给别人看概览时，点眼睛图标就能隐藏金额。
- **[回顾这一周](docs/guides/review.md)**　点日期跳到想看的周或月，从图表打开某天的明细。还可以引用周报追问：「餐饮多花了钱，是次数多了，还是每次更贵了？」
- **[跟踪目标](docs/guides/review.md#设定和调整目标)**　在「回顾 → ··· → 我的目标」设置餐费上限或蛋白质目标。也可以让助理生成视图，确认后固定到「今天」，以后离线查看。

<details>
<summary>查看个人助理、资产和扩展管理</summary>

<p align="center">
  <a href="docs/assets/readme/assistant.png"><img src="docs/assets/readme/assistant.png" width="31%" alt="待确认的 36 元午餐和番茄牛肉面，预览保存后蛋白质 32 克，日常钱包为推断账户"></a>
  <a href="docs/assets/readme/assets.png"><img src="docs/assets/readme/assets.png" width="31%" alt="净资产走势与日常钱包余额"></a>
  <a href="docs/assets/readme/extensions.png"><img src="docs/assets/readme/extensions.png" width="31%" alt="已安装页面直接列出六项内置功能"></a>
</p>

</details>

*截图来自 Android 模拟器，使用演示数据和本地脚本回复。*

## 按需扩展

在「设置 → 扩展」打开[扩展商店](docs/guides/extensions.md)，安装或更新日常追踪、固定支出管理、Garmin 健康和 AFU-WL 体脂秤。新版扩展跟随应用的视觉效果。

安装前可以查看扩展的来源和权限，按需授权。

## 数据与隐私

记录和对话保存在手机上，不跨设备同步。经你授权，个人助理可以把文字、照片、相关记忆和工具查到的记录发送给你选择的模型。[查看数据去向](docs/architecture/privacy.md)

可以导出加密文件或备份到自己的 WebDAV 目录。WebDAV 支持增量备份照片。换机前请[手动备份照片和记录](docs/guides/backup-restore.md)。

## 开发与贡献

[开发指南](docs/development/index.md) · [编写扩展](extensions/README.md) · [系统架构](docs/architecture/index.md) · [提交问题](https://github.com/zsh-a/NaviWealth/issues)

反馈问题时请使用模拟数据，避免上传真实账单、照片或密钥。
