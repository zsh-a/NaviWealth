// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { Body, Garmin, Glance } from "./measurements";
import { Timeline } from "./timeline";

type Summary = NaviExtension.TodaySummary;
export function Denied(): JSX.Element {
  return (
    <card title="今日总览">
      <text text="请授权读取今日汇总。可在扩展权限中更改授权。" />
    </card>
  );
}
function Pending({ summary }: { summary: Summary }): JSX.Element {
  return (
    <surface>
      <action-row
        label={`${summary.pending_count} 条待确认`}
        subtitle="确认后才写入"
        action="records"
        icon="receipt"
      />
      {summary.pending_names.length > 0 && <text text={summary.pending_names.join("、")} />}
    </surface>
  );
}
function FirstUse(): JSX.Element {
  return (
    <surface>
      <section title="从第一条记录开始">
        <text text="说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。" />
        <action-button label="开始记录" action="new-entry" variant="primary" />
      </section>
    </surface>
  );
}
export function TodayPage({
  summary,
  page,
  readable,
  isTab,
}: {
  summary: Summary;
  page: NaviExtension.Page<NaviExtension.RecordRow> | null;
  readable: boolean;
  isTab: boolean;
}): JSX.Element {
  const hasVitals = summary.body !== null || summary.garmin.summary !== null;
  const content = (
    <stack>
      {summary.pending_count > 0 && <Pending summary={summary} />}
      {summary.first_use && <FirstUse />}
      {summary.review_ready && !summary.first_use && (
        <surface>
          <action-row
            label="上周回顾已就绪"
            subtitle="查看上周记录的变化与解读。"
            action="review"
            icon="sparkle"
          />
        </surface>
      )}
      {summary.first_use && <today-contributions />}
      <Glance summary={summary} />
      {!summary.first_use && !hasVitals && <today-contributions />}
      <Body summary={summary} />
      <Garmin summary={summary} />
      {!summary.first_use && hasVitals && <today-contributions />}
      {!summary.first_use && (
        <action-button label="新增记录" action="new-entry" variant="ghost" icon="add" />
      )}
      {!summary.first_use && <Timeline page={page} readable={readable} />}
      {!summary.account_ready && (
        <action-row
          label="配置模型账户"
          subtitle="配置后可使用 AI 识别与解读。"
          action="setup-model"
          icon="settings"
        />
      )}
    </stack>
  );
  return isTab ? (
    <page
      title="今日"
      subtitle={summary.day}
      toolbar={[{ label: "Settings", action: "settings", icon: "settings" }]}
    >
      {content.type === "stack" ? content.children : content}
    </page>
  ) : (
    <stack>
      <text text={summary.day} />
      {content.type === "stack" ? content.children : content}
      <action-button label="设置" action="settings" variant="ghost" icon="settings" />
    </stack>
  );
}
