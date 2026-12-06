// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import type { Selection } from "./selection";

type ImportProps = {
  allowed: boolean;
  canPropose: boolean;
  selection: Selection | null;
};

export function ImportPage({ allowed, canPropose, selection }: ImportProps): JSX.Element {
  return (
    <stack>
      <card title="文件笔记导入">
        <text text="选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。" />
        {allowed ? (
          <button label={selection ? "选择另一份文件" : "选择笔记文件"} action="pick-file" />
        ) : (
          <text text="请在扩展权限中允许选择文本文件，才能预览文件。" />
        )}
        <text text="原文不会自动截断、修改或保存。" />
      </card>
      {selection && (
        <card title="文件预览">
          <text text={selection.name} />
          <text
            text={`${selection.characters} 字符${selection.characters > 140 ? " · 显示前 140 字符" : ""}`}
          />
          {selection.preview !== "" && <text text={selection.preview} />}
          {selection.issue ? (
            <text text={selection.issue} />
          ) : canPropose ? (
            <button label="预览原文笔记草稿" action="propose-note" />
          ) : (
            <text text="如需保存为复盘笔记，请单独授予笔记草稿权限。" />
          )}
        </card>
      )}
    </stack>
  );
}
