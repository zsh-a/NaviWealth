// Keep exact text only if the native note editor can preserve it unchanged.
const NOTE_LIMIT = 280;
const PREVIEW_LIMIT = 140;
export type Selection = {
  name: string;
  characters: number;
  preview: string;
  issue: string | null;
  note: string | null;
};

export function select(file: NaviExtension.PickedTextFile): Selection {
  const { name, text } = file;
  const characters = [...text];
  let issue: string | null = null;
  if (text.trim() === "") {
    issue = "文件为空或仅含空白，不能导入为复盘笔记。";
  } else if (characters.length > NOTE_LIMIT) {
    issue = "原文超过 280 字符，不能原样导入为复盘笔记。";
  } else if (/[\r\n\u2028\u2029]/.test(text)) {
    issue = "复盘笔记只能是单行；文件含换行，不能原样导入。";
  } else if (text !== text.trim()) {
    issue = "原文首尾含空白，不能原样导入；请先在文件中清理。";
  }
  return {
    name,
    characters: characters.length,
    preview: characters.slice(0, PREVIEW_LIMIT).join(""),
    issue,
    note: issue === null ? text : null,
  };
}

export function readSelection(value: NaviExtension.Json | undefined): Selection | null {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return null;
  }
  const { name, characters, preview, issue, note } = value;
  if (
    typeof name !== "string" ||
    typeof characters !== "number" ||
    typeof preview !== "string" ||
    (issue !== null && typeof issue !== "string") ||
    (note !== null && typeof note !== "string")
  ) {
    return null;
  }
  return { name, characters, preview, issue, note };
}
