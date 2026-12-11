import { tr } from "./i18n";
import type { Phase } from "./protocol";

const PHASE_LABEL: Record<Phase, string> = {
  token: tr("访问令牌"),
  daily: tr("每日活动"),
  sleep: tr("睡眠"),
  hrv: "HRV",
};

/** Only locally generated phase/status codes are rendered, never response text. */
export function failureLabel(code: string): string {
  switch (code) {
    case "key-rejected":
      return tr("Garmin 密钥被拒绝，请检查连接设置。");
    case "rate-limited":
      return tr("Garmin 请求受限，请稍后重试。");
    case "network":
      return tr("无法连接 Garmin，请检查网络后重试。");
    case "invalid-range":
      return tr("Garmin 同步日期范围无效，请重新选择。");
  }
  for (const phase of ["token", "daily", "sleep", "hrv"] as const) {
    if (code === `${phase}-format`) {
      return tr("Garmin %{v}响应格式异常，请重试。", { v: PHASE_LABEL[phase] });
    }
    const prefix = `http-${phase}-`;
    if (code.startsWith(prefix)) {
      const status = code.slice(prefix.length);
      if (/^[1-5]\d{2}$/.test(status)) {
        return tr("Garmin %{v}请求失败（HTTP %{status}），请重试。", {
          v: PHASE_LABEL[phase],
          status,
        });
      }
    }
  }
  return tr("Garmin 同步失败，请重试。");
}
