// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import type { SearchDisplay } from "./results";

type SearchProps = {
  text: string;
  allowed: boolean;
  query: string | null;
  result: SearchDisplay | null;
};

export function SearchPage({ text, allowed, query, result }: SearchProps): JSX.Element {
  return (
    <stack>
      <card title="公开资料查阅">
        <text text="输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。" />
        <control
          control={{
            key: "search-query",
            binding: "state",
            label: "搜索关键词",
            value: text,
            spec: { type: "text", max_chars: 160, allow_empty: true },
          }}
        />
        {!allowed ? (
          <text text="请在扩展权限中允许搜索公开资料，才能发起查阅。" />
        ) : (
          <text text="保存关键词后发起查阅；每次搜索前均由你审核发送内容。" />
        )}
        {allowed && query !== null && <button label="查阅公开资料" action="search" />}
      </card>
      {result && (
        <card title="公开资料线索 · 未核验">
          <text text={result.query} />
          <text
            text={`${result.results.length} 条结果${result.truncated ? " · 部分线索或文本已限量" : ""}`}
          />
          <text text="摘要来自搜索服务，不代表已核验的事实；未打开这些网页。" />
          {result.results.length === 0 && <text text="没有返回公开资料线索。" />}
        </card>
      )}
      {result?.results.map((lead) => (
        <card title={lead.title.trim() === "" ? "无标题" : lead.title}>
          <text text={lead.snippet.trim() === "" ? "无摘要" : lead.snippet} />
          <text text={lead.addressTruncated ? "来源地址（前 140 字符）" : "来源地址"} />
          <text text={lead.address} />
        </card>
      ))}
    </stack>
  );
}
