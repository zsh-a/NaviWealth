/** English copy, keyed by `messageId(中文源文)` (naviwealth-sdk/i18n); the source is the comment above each entry. */
export const en: Readonly<Record<string, string>> = {
  // 较差
  "11lk310": "Poor",
  // 偏低
  "1wwic0g": "Low",
  // 不平衡
  "1ii8nao": "Unbalanced",
  // 平衡
  "15zk95l": "Balanced",
  // 睡眠时长
  "1s8f6a3": "Sleep",
  // 睡眠评分
  "1mufb82": "Sleep score",
  // 分
  xiozd: "pts",
  // 静息心率
  "1p5kgur": "Resting HR",
  // 身体电量峰值
  kd7emr: "Body Battery high",
  // 步数
  "8twdrk": "Steps",
  // 步
  "1qbew9s": "steps",
  // 平均压力
  "15fkj6t": "Avg stress",
  // 总消耗
  j803v7: "Total burned",
  // 活动消耗
  x7oiif: "Active burned",
  // 静息消耗
  "1ld2fbo": "Resting burned",
  // %{v} 时 %{v1} 分
  "13wykg0": "%{v}h %{v1}m",
  // 访问令牌
  "14ku9c0": "access token",
  // 每日活动
  "1g7ybf6": "daily activity",
  // 睡眠
  "1jwusis": "sleep",
  // Garmin 密钥被拒绝，请检查连接设置。
  zshgbn: "Garmin rejected the key; check the connection settings.",
  // Garmin 请求受限，请稍后重试。
  i0aof3: "Garmin is rate-limiting requests; try again later.",
  // 无法连接 Garmin，请检查网络后重试。
  "98a82a": "Can't reach Garmin; check the network and try again.",
  // Garmin 同步日期范围无效，请重新选择。
  "1uqr533": "The Garmin sync date range is invalid; choose again.",
  // Garmin %{v}响应格式异常，请重试。
  "3exvop": "Garmin's %{v} response was malformed; try again.",
  // Garmin %{v}请求失败（HTTP %{status}），请重试。
  "1fkgpmy": "Garmin's %{v} request failed (HTTP %{status}); try again.",
  // Garmin 同步失败，请重试。
  "1ebib1b": "Garmin sync failed; try again.",
  // 正在同步 · %{completed} / %{total}
  "1x3njrm": "Syncing · %{completed} / %{total}",
  // 正在同步…
  "1ay4z2l": "Syncing…",
  // Garmin 未连接
  "1jv0nys": "Garmin not connected",
  // 连接后可同步睡眠、心率和活动数据。已有记录会保留。
  "1rm5zbj":
    "Connect to sync sleep, heart rate and activity. Existing records stay on this device.",
  // 未连接 · 保留已有历史
  "10qrvzc": "Not connected · history kept",
  // 最近同步 · %{day}
  "17m4361": "Last synced · %{day}",
  // 已连接 · 等待首次同步
  "6wnlyf": "Connected · waiting for the first sync",
  // 已保存连接 · 未授权同步
  jpfq0: "Connection saved · sync not allowed",
  // 所选日期已覆盖
  "14wv5hc": "Selected dates are covered",
  // 所选日期尚未完整同步
  ie69s5: "Selected dates aren't fully synced",
  // 重试同步
  "1svg72k": "Retry sync",
  // 同步所选日期
  gmkm8t: "Sync selected dates",
  // 停止同步
  "48wgy8": "Stop sync",
  // 连接设置
  isr8dk: "Connection settings",
  // 连接 Garmin
  "1rko01m": "Connect Garmin",
  // 同步
  "1fjkikq": "Sync",
  // 收起历史补全
  bnw9fr: "Hide history backfill",
  // 补全历史数据
  "437nz6": "Backfill history",
  // 分批同步更早日期，已保存的观测不会被清除。
  "14eualf": "Earlier dates sync in batches; saved observations are never cleared.",
  // 近 90 天
  "180r88y": "Last 90 days",
  // 近一年
  "1u7n40": "Last year",
  // 如需同步，请授权扩展连接服务并写入健康观测。
  "1vztz9a": "To sync, allow the extension to connect and write health observations.",
  // 请在扩展权限中允许读取 Garmin 健康记录。
  sgjsqz: "Allow reading Garmin health records in extension permissions.",
  // Garmin 健康
  tflc9h: "Garmin Health",
  // 查看日记录与趋势
  nraxip: "Daily records and trends",
  // 今日尚无测量。
  "3ii40a": "No measurements today.",
  // Garmin 恢复与活动
  "11j7art": "Garmin recovery and activity",
  // 本期日均 · 查看健康趋势
  "1dcs569": "Daily average · health trends",
  // 所选期间超出扩展授权的历史范围。
  "1oa4v8u": "The selected period is beyond the extension's allowed history.",
  // %{from} — %{to} · %{length} 天有观测
  "1awq20n": "%{from} — %{to} · days observed: %{length}",
  // 本期没有 Garmin 观测。
  "1g3zhfr": "No Garmin observations this period.",
  // %{count} 天有测量
  "15meuix": "Days measured: %{count}",
  // 健康趋势
  "17p5jzz": "Health trends",
  // 前一天
  cfc7qr: "Previous day",
  // 今天
  "1aoxkkc": "Today",
  // 后一天
  "97qwgu": "Next day",
  // 此日期超出扩展授权范围。
  "1kax2g2": "This date is beyond the extension's allowed range.",
  // 恢复
  "13bnw3c": "Recovery",
  // 活动与消耗
  goyf11: "Activity and burn",
  // 摄入与消耗净差 · %{v}
  ar3dz7: "Intake minus burn · %{v}",
  // 该日没有保存的 Garmin 测量。
  uhmbyy: "No saved Garmin measurements that day.",
  // 7 天
  zydcpd: "7 days",
  // 14 天
  lvquib: "14 days",
  // 30 天
  "16arzm9": "30 days",
  // 身体电量
  "6w1h3z": "Body Battery",
  // 消耗
  "1wqyp28": "Burned",
  // 日期范围
  in3gfu: "Date range",
  // 前段
  "5jw85z": "Earlier half",
  // 后段
  "1w680q4": "Later half",
  // 健康指标
  "7e0zmr": "Health metric",
  // 平均%{label}
  "17ay0n2": "Average %{label}",
  // %{count} / %{days} 天有测量%{v}
  "16aclj1": "Measured on %{count} of %{days} days%{v}",
  //  · 上次结果
  "1js6wsa": " · Last result",
  // %{label} · 每日观测
  "109mo6o": "%{label} · daily",
  // 正在读取…
  "19m6zxj": "Reading…",
  // 查看选中日期
  "30vqyr": "Selected date",
  // 每日记录
  "1gvhnnm": "Daily records",
  // %{length} 天有 Garmin 观测
  "1xmxblb": "Days with Garmin data: %{length}",
  // 这段时间没有本地 Garmin 记录。
  "1v45h5o": "No local Garmin records in this period.",
  // 收起记录
  "1fdb7bl": "Hide records",
  // 查看全部 %{length} 天
  kko27x: "All days (%{length})",
  // 数据同步
  "77msmw": "Data sync",
  // 日记录
  "1ilfs5b": "Daily record",
  // 视图
  z4lltx: "View",
  // 日视图
  dqpbyc: "Day view",
};
