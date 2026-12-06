// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { marketLabel, NativeDetail, Pager, price, Sections, sourceLabel } from "./common";

type Group = NaviExtension.ValuationCloseGroup;
type Key = NaviExtension.ValuationCloseKey;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;
function GroupRow({ row, index }: { row: Group; index: number }): JSX.Element {
  const { key, latest } = row;
  return (
    <stack>
      <button
        label={`${key.symbol} · ${key.day}`}
        action={`close-group-${index}`}
        payload={{ group: key }}
      />
      <text text={`${marketLabel(key.market)} · ${key.currency}`} />
      <list
        items={[
          { title: "最新收盘价", value: price(latest.close_scaled, key.currency) },
          { title: "历史版本", value: `${row.version_count} 个版本` },
          { title: "来源", value: sourceLabel(latest.provider) },
          { title: "获取时间", value: latest.fetched_at },
        ]}
      />
    </stack>
  );
}
export function ClosesPage({ data }: { data: NaviExtension.ValuationClosesResult }): JSX.Element {
  return (
    <stack>
      <Sections security={data.security} section="closes" />
      <card title="收盘价分组">
        <text text="按市场、标的和日期保存原始收盘价，点开分组可查看全部历史版本。" />
        {data.page.total === 0 ? (
          <text text="尚无收盘价记录。" />
        ) : (
          data.page.items.map((row, index) => <GroupRow row={row} index={index} />)
        )}
        <Pager page={data.page} prefix="close-groups" noun="个分组" label="分组" />
      </card>
      <NativeDetail />
    </stack>
  );
}
function VersionRow({ bar, group }: { bar: Bar; group: Key }): JSX.Element {
  const currency = group.currency;
  return (
    <stack>
      <text text={`获取于 ${bar.fetched_at}`} />
      <list
        items={[
          { title: "开盘", value: price(bar.open_scaled, currency) },
          { title: "最高", value: price(bar.high_scaled, currency) },
          { title: "最低", value: price(bar.low_scaled, currency) },
          { title: "收盘", value: price(bar.close_scaled, currency) },
          { title: "成交量（源单位）", value: bar.volume ?? "未记录" },
          { title: "来源", value: sourceLabel(bar.provider) },
        ]}
      />
    </stack>
  );
}
export function VersionsPage({
  data,
}: {
  data: NaviExtension.ValuationCloseVersionsResult;
}): JSX.Element {
  return (
    <stack>
      <Sections security={data.security} section="closes" />
      <card title="收盘价历史版本">
        <text
          text={`${marketLabel(data.group.market)} · ${data.group.symbol} · ${data.group.currency}`}
        />
        <text text={data.group.day} />
        <button label="返回收盘价分组" action="close-back" />
        {data.page.total === 0 ? (
          <text text="此分组没有可显示的版本。" />
        ) : (
          data.page.items.map((bar) => <VersionRow bar={bar} group={data.group} />)
        )}
        <Pager page={data.page} prefix="close-versions" noun="个版本" label="版本" />
      </card>
      <NativeDetail />
    </stack>
  );
}
function ChangeRow({ row }: { row: Change }): JSX.Element {
  const amount =
    row.kind === "rate"
      ? `${price(row.value_scaled, "CNY")}${row.currency === null ? "（原币种未记录）" : ` / ${row.currency}`}`
      : price(row.value_scaled, row.currency);
  return (
    <stack>
      <text text={row.name} />
      <text text={`${row.kind === "rate" ? "汇率变动" : "标的价格变动"} · ${row.day}`} />
      <list
        items={[
          {
            title:
              row.value_scaled === "0" && row.source === "manual_retracted"
                ? "撤回记录值"
                : "记录值",
            value: amount,
          },
          { title: "来源", value: sourceLabel(row.source) },
          { title: row.baseline ? "原有记录留存于" : "记录时间", value: row.received_at },
          ...(row.kind === "security"
            ? [{ title: "标的代码", value: row.symbol ?? "未记录" }]
            : []),
          { title: "原绑定", value: row.previous_binding ? "是" : "否" },
          { title: "基线留存", value: row.baseline ? "是" : "否" },
        ]}
      />
    </stack>
  );
}
export function ChangesPage({ data }: { data: NaviExtension.ValuationChangesResult }): JSX.Element {
  return (
    <stack>
      <Sections security={data.security} section="changes" />
      <card title="估值变动记录">
        <text text="保留实际收到的汇率与价格观察、来源及记录时间；这不是净值变化或收益计算。" />
        {data.page.total === 0 ? (
          <text text="尚无估值变动记录。" />
        ) : (
          data.page.items.map((row) => <ChangeRow row={row} />)
        )}
        <Pager page={data.page} prefix="changes" noun="条变动" label="变动" />
      </card>
      <NativeDetail />
    </stack>
  );
}
