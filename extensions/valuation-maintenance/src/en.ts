/** English copy, keyed by `messageId(中文源文)` (naviwealth-sdk/i18n); the source is the comment above each entry. */
export const en: Readonly<Record<string, string>> = {
  // %{v} · %{version_count} 个版本 · %{v1}
  lryx2r: "%{v} · versions: %{version_count} · %{v1}",
  // 收盘价分组
  "1d47p26": "Close price groups",
  // 按市场、标的和日期保存原始收盘价，点开可查看历史版本。
  "8u54w6": "Original closes are saved by market, security and date; open one to see its versions.",
  // 共 %{v} 个分组
  vkd4jh: "Groups: %{v}",
  // 尚无收盘价记录。
  "1skp70x": "No close prices yet.",
  // 加载更多分组
  "1899iqu": "Load more groups",
  // 开盘
  "6059hh": "Open",
  // 最高
  "187aoud": "High",
  // 最低
  bjd37n: "Low",
  // 收盘
  "13nav7n": "Close",
  // 成交量
  "11fztlm": "Volume",
  // 返回收盘价分组
  "100707s": "Back to close price groups",
  // 收盘价历史版本
  "5p70bs": "Close price versions",
  // 共 %{total} 个版本
  "1rybmcz": "Versions: %{total}",
  // 此分组没有可显示的版本。
  xc2q2: "No versions to show in this group.",
  // 加载更多版本
  ek7wvs: "Load more versions",
  // 已撤回
  "1ndey4n": "Withdrawn",
  // 原绑定
  jc0yfp: "Original link",
  // 基线留存
  ix6wm7: "Baseline kept",
  // 估值变动记录
  st9ci: "Valuation changes",
  // 记录实际收到的汇率与标的价格观察及来源。
  zi3tbp: "Records the rates and security prices actually received, with their sources.",
  // 共 %{v} 条变动
  t5yycq: "Changes: %{v}",
  // 尚无估值变动记录。
  "1i92zs2": "No valuation changes yet.",
  // 加载更多变动
  b8di6s: "Load more changes",
  // A 股
  "1dkc7jz": "China A",
  // 港股
  "1fjmnh": "Hong Kong",
  // 美股
  hhyck0: "US",
  // %{value}（币种未记录）
  "1nyk69t": "%{value} (currency not recorded)",
  // 正在刷新…
  "18eneqd": "Refreshing…",
  // 暂未获取到新记录
  abyqgn: "No new records yet",
  // 刷新失败
  d64bkk: "Refresh failed",
  // 刷新失败 · %{v}
  "1yapmtq": "Refresh failed · %{v}",
  // 估值维护
  md3wah: "Valuation maintenance",
  // 请在扩展权限中允许读取估值记录，才能查看汇率、收盘价版本和变动记录。
  "1ulfilq":
    "Allow reading valuation records in extension permissions to see rates, close versions and changes.",
  // 查看实际保存的汇率、收盘价版本与估值来源；修改和刷新由原生流程处理。
  "119qgce":
    "See the saved rates, close versions and valuation sources; edits and refreshes go through the native flows.",
  // 打开价格与汇率
  "1nb5krr": "Open prices & rates",
  // 汇率
  thcb1v: "Rates",
  // 收盘价版本
  "15p5j8w": "Close versions",
  // 估值变动
  "1ifmjpt": "Valuation changes",
  // 维护内容
  c8y62j: "Maintenance",
  // 缺少汇率 · %{v}
  rmhwgs: "Missing rate · %{v}",
  // 补录后将重新计入该区间净资产估值。
  jtrxqk: "Once added, the range counts toward net worth again.",
  // 手动补录汇率
  "1hc5dm": "Add rate manually",
  // 重试获取
  "5zv3vm": "Retry fetch",
  // 期初汇率
  "159ymlz": "Opening rate",
  // 区间开始前最近一次留存，作为期初折算基准。
  rkubvb: "The last saved rate before the range, used as the opening basis.",
  // 区间内实际汇率记录
  "1s5h5yy": "Rates recorded in the range",
  // 共 %{total} 个汇率
  id64t1: "Rates: %{total}",
  // 区间内暂无可用汇率。
  "13y4d8l": "No usable rates in the range.",
  // 区间内没有新汇率记录，沿用期初汇率。
  "17llqmw": "No new rates in the range; the opening rate applies.",
  // 加载更多汇率
  "2lrk8q": "Load more rates",
  // 编辑 %{day} 汇率 %{v}
  "1b0czs6": "Edit rate for %{day} %{v}",
  // 下一条汇率记录
  pai0uk: "Next rate record",
  // 区间结束后的第一条留存，仅作参考，不用于区间估值。
  ynch36: "The first saved rate after the range, for reference only; not used for the valuation.",
  // 此估值维护页面不可用。
  "18jaqy": "This valuation page is unavailable.",
  // 暂无汇率
  "1lmuz0d": "No rate yet",
  // 汇率超出图形精确范围，完整原始数值见下方。
  k97jqo: "Rates exceed the chart's exact range; full values are below.",
  // 本期间暂无已保存的汇率。
  cndell: "No saved rates in this period.",
  // 刷新本期汇率
  "15ztinx": "Refresh rates for this period",
  // 1 %{currency} 兑人民币
  "1feoknb": "1 %{currency} in CNY",
  //  · 上次结果
  "1js6wsa": " · Last result",
  // 期间
  "1ho0uni": "Period",
  // 本期共 %{total} 个汇率，图中抽样 %{length} 点（含首末）。
  "1qzht34":
    "Rates in this period: %{total}; the chart samples %{length} points (first and last included).",
  // 手动录入今日汇率
  "19ukz4b": "Enter today's rate manually",
  // 本期汇率记录
  uh9end: "Rates this period",
  // 正在切换汇率记录…
  x537xw: "Switching rate records…",
  // 共 %{v} 个汇率
  been7x: "Rates: %{v}",
  // 本期尚无汇率记录。
  "1w3c5kz": "No rates this period yet.",
  // 编辑 %{day} %{currency} 汇率 %{v}
  "10697k4": "Edit %{currency} rate for %{day} %{v}",
  // 资金账户
  "19wmvh1": "Cash accounts",
  // 负债
  "1f9a6ik": "Liabilities",
  // 持仓
  "1clfzbh": "Holdings",
  // 未计入净资产
  vc42ww: "Not in net worth",
  // 缺少汇率，以下资产或负债尚未折算。
  "178rkjb": "Missing rates; the assets or liabilities below aren't converted yet.",
  // 共 %{total} 个项目
  u4ny8c: "Items: %{total}",
  // 加载更多项目
  lmcep7: "Load more items",
  // 无受影响项目。
  "1u9d1ul": "No affected items.",
  // 返回价格走势
  "1m880ft": "Back to price history",
  // 证券价格
  is7jnb: "Securities",
  // 价格走势
  nl7dwv: "Price history",
  // 数据管理
  "1l7wck0": "Data management",
  // 查看
  "10fbkvl": "View",
  // 区间最高
  pidfmj: "Period high",
  // 区间最低
  "1m5tcf1": "Period low",
  // 原始日行情
  "1immtx5": "Unadjusted daily bar",
  // 查看 %{n} 个版本
  "1mqymf8": "View all %{n} versions",
  // 图表类型
  wbws2p: "Chart",
  // 折线
  zelfs: "Line",
  // 本期没有报价，请选择更长的时间范围。
  "10hhuid": "No quotes this period. Try a longer range.",
  // 较 %{date}
  "1miucb1": "vs %{date}",
  // 仅一次报价
  "1g9oej3": "One quote",
  // 区间起点
  ardeiv: "Period start",
  // 更早区间
  "666jmw": "Earlier range",
  // 缩小
  "13fg24x": "Zoom out",
  // 放大
  "1p20g36": "Zoom in",
  // 更晚区间
  o2xh45: "Later range",
  // 价格期间
  "10jeo05": "Price period",
  // 上一个报价日
  "7aqtcy": "Previous quote",
  // 报价日期
  ruu35p: "Quote date",
  // 下一个报价日
  qcs29f: "Next quote",
  // 未复权收盘价
  zyqsmg: "Unadjusted close",
  // %{n} 个报价
  "1pz0hdu": "%{n} quotes",
  // 图表已抽样
  "1b51gxr": "Sampled chart",
  // 回到最新
  "1uan0qz": "Latest",
  // 所选日期没有报价，已定位到最近的报价日。
  "17qp47p": "No quote on that date. Showing the nearest quote.",
  // 价格超出绘图精度，请按日期查看原值。
  "1hznezw": "These prices exceed chart precision. Pick a date for the exact value.",
  // 收起汇率记录
  "15rmr3z": "Hide rates",
  // 尚无报价
  "1aalgpf": "No quote yet",
  // 近 30 天走势 · 较上次报价
  d6bxzw: "30-day trend · change since prior quote",
  // 尚无证券，记录交易后可查看价格。
  adoltm: "Record a trade to see security prices.",
  // 重置范围
  "1danq3p": "Reset range",
  // 手动修正当天价格
  bqb9jq: "Edit this day’s price",
  // 1周
  ruqt24: "1W",
  // 1月
  "14o6m4": "1M",
  // 3月
  qog1ha: "3M",
  // 6月
  "1pmd15f": "6M",
  // 1年
  oj8ud4: "1Y",
  // 全部
  q6w6ul: "All",
  // 日 K
  "1kpw34h": "Daily",
  // 周 K
  "15e6xx6": "Weekly",
  // 月 K
  "16nj3dm": "Monthly",
  // K 线
  "2oq22b": "Candles",
  // K 线周期
  "1l014ca": "Interval",
  // 上一根
  "187xmd6": "Previous candle",
  // 下一根
  gv32kl: "Next candle",
  // 根据 %{n} 个交易日汇总
  "1j0c9k5": "Based on %{n} sessions",
  // 本期数据可能不完整
  l0dvtp: "Coverage may be incomplete",
  // 多个行情源
  "1b9jd0u": "Multiple sources",
  // 显示 %{n} / %{total} 根
  pxfeov: "%{n} of %{total} bars",
  // 共 %{n} 根
  "1j4qiqi": "%{n} bars",
  // 收起缩放
  w35b11: "Hide zoom",
  // 缩放
  "1ggdham": "Zoom",
  // 补全历史行情
  "1y0fxa3": "Fetch price history",
  // 已保存行情始于
  "1vygx3m": "History starts",
  // 行情始于 %{day}
  "1ltd0h8": "History from %{day}",
};
