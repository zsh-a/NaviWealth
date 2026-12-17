const errors = {
  version: [
    "请选择 0.31.72 导出的 NWBK 2 备份。",
    "Choose an NWBK 2 backup exported from 0.31.72.",
  ],
  current: [
    "这是新版备份，请直接在新版应用中恢复。",
    "This is already a new backup. Restore it in the new app.",
  ],
  auth: [
    "口令不正确或文件已损坏。请核对原口令和备份文件。",
    "Wrong passphrase or damaged backup. Check the original passphrase and file.",
  ],
  corrupt: [
    "备份不完整或数据校验失败。请用 0.31.72 重新导出。",
    "The backup is incomplete or failed validation. Export again from 0.31.72.",
  ],
  scale: [
    "体脂秤原始读数与电阻不匹配，请在旧版核对测量记录。",
    "Scale readings do not match the saved resistance. Check the original measurements.",
  ],
  draft: [
    "请先在旧版处理早期饮食或问答草稿，再重新导出。",
    "Resolve older meal or question drafts in the old app, then export again.",
  ],
  plan: [
    "复盘计划的字段冲突或依据不完整，请在旧版核对。",
    "A review plan is conflicting or incomplete. Check it in the old app.",
  ],
  proposal: [
    "请先在旧版处理待确认的旧式记录或扩展安装提案，再重新导出。",
    "Resolve pending legacy record or extension proposals, then export again.",
  ],
  statement: [
    "请先在旧版处理未解析的账单，再重新导出。",
    "Resolve unparsed statements in the old app, then export again.",
  ],
  memory: [
    "内存不足。请在内存更充足的电脑上使用离线工具。",
    "Not enough memory. Try the offline tool on a computer with more memory.",
  ],
  runtime: [
    "转换器无法运行。请用新版 Chrome 或 Edge 重新打开。",
    "Could not start the converter. Reopen in a recent Chrome or Edge.",
  ],
  read: [
    "无法读取文件，请选择本机保存的备份。",
    "Cannot read this file. Choose a backup saved on this device.",
  ],
  write: [
    "无法写入，请确认目标文件不存在且目录可写。",
    "Cannot save. Use a new filename in a writable directory.",
  ],
} as const;

export type Issue = keyof typeof errors;
export class ConversionError extends Error {
  readonly issue: Issue;
  constructor(issue: Issue) {
    super(issue);
    this.issue = issue;
  }
}
export function check(condition: unknown, issue: Issue = "corrupt"): asserts condition {
  if (!condition) throw new ConversionError(issue);
}
export function issueOf(error: unknown): Issue {
  if (error instanceof ConversionError) return error.issue;
  if (
    error instanceof Error &&
    /out of memory|allocation failed|cannot enlarge|invalid typed array length/i.test(error.message)
  )
    return "memory";
  return "corrupt";
}
export function explain(issue: Issue, english: boolean) {
  return errors[issue][english ? 1 : 0];
}
