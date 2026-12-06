// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { Body, Garmin, Intake, Spending } from "./measurements";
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
    <card title="待确认记录">
      <text text={`共 ${summary.pending_count} 条草稿尚未保存。`} />
      {summary.pending_names.length > 0 && <text text={summary.pending_names.join("、")} />}
      <button label={`${summary.pending_count} 条待确认`} action="records" />
    </card>
  );
}
function FirstUse(): JSX.Element {
  return (
    <card title="从第一条记录开始">
      <text text="说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。" />
      <button label="开始记录" action="new-entry" />
    </card>
  );
}
export function TodayPage({
  summary,
  page,
  readable,
}: {
  summary: Summary;
  page: NaviExtension.Page<NaviExtension.RecordRow> | null;
  readable: boolean;
}): JSX.Element {
  return (
    <stack>
      <text text={summary.day} />
      {summary.pending_count > 0 && <Pending summary={summary} />}
      {summary.first_use ? <FirstUse /> : <button label="新增记录" action="new-entry" />}
      {summary.review_ready && !summary.first_use && (
        <card title="上周回顾">
          <button label="上周回顾已就绪" action="review" />
          <text text="查看上周记录的变化与解读。" />
        </card>
      )}
      <Intake summary={summary} />
      {(summary.ledger_present || summary.spending.length > 0) && <Spending summary={summary} />}
      <Body summary={summary} />
      <Garmin summary={summary} />
      <today-contributions />
      {!summary.first_use && <Timeline page={page} readable={readable} />}
      {!summary.account_ready && <text text="配置模型账户后，可使用 AI 识别与解读。" />}
      <button label={summary.account_ready ? "设置" : "配置模型账户"} action="settings" />
    </stack>
  );
}
