// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

export type Reflection = { title: string; summary: string; "next-action": string };

type ReflectionProps = {
  text: string;
  allowed: boolean;
  canPropose: boolean;
  result: Reflection | null;
};

export function ReflectionPage({
  text,
  allowed,
  canPropose,
  result,
}: ReflectionProps): JSX.Element {
  return (
    <stack>
      <card title="AI 复盘笔记">
        <text text="写下今天的一件事、你的判断或遇到的困难，整理为简短的复盘与下一步。" />
        <control
          control={{
            key: "reflection-text",
            binding: "state",
            label: "复盘原文",
            value: text,
            spec: { type: "text", max_chars: 160, allow_empty: true },
          }}
        />
        {!allowed ? (
          <text text="请在扩展权限中允许模型任务，才能生成 AI 建议。" />
        ) : (
          <text text="保存原文后生成建议；每次发送前均由你审查原文、模型及任务。" />
        )}
        {allowed && text.trim() !== "" && <button label="生成复盘建议" action="generate" />}
      </card>
      {result && (
        <card title="AI 建议 · 待核对">
          <metric value={result.title} />
          <text text={result.summary} />
          <text text={`下一步：${result["next-action"]}`} />
          {canPropose ? (
            <button label="预览复盘笔记草稿" action="propose-note" />
          ) : (
            <text text="如需保存为复盘笔记，请单独授予笔记草稿权限。" />
          )}
        </card>
      )}
    </stack>
  );
}
