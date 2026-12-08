import { ActionButton, Caption, Card, Facts, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { marketLabel, Pager, price, Sections, sourceLabel } from "./common";

type Group = NaviExtension.ValuationCloseGroup;
type Key = NaviExtension.ValuationCloseKey;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;
function GroupRow(props: { row: Group; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    const { key, latest } = row;
    return (
      <Stack>
        <ActionButton
          label={`${key.symbol} · ${key.day}`}
          action={`close-group-${index}`}
          payload={{ group: key }}
        />
        <Caption text={`${marketLabel(key.market)} · ${key.currency}`} />
        <Facts
          items={[
            { title: "最新收盘价", value: price(latest.close_scaled, key.currency) },
            { title: "历史版本", value: `${row.version_count} 个版本` },
            { title: "来源", value: sourceLabel(latest.provider) },
            { title: "获取时间", value: latest.fetched_at },
          ]}
        />
      </Stack>
    );
  };
}
export function ClosesPage(props: { data: NaviExtension.ValuationClosesResult }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Sections security={data.security} section="closes" />
        <Card title="收盘价分组">
          <Caption text="按市场、标的和日期保存原始收盘价，点开分组可查看全部历史版本。" />
          {data.page.total === 0 ? (
            <Caption text="尚无收盘价记录。" />
          ) : (
            data.page.items.map((row, index) => <GroupRow row={row} index={index} />)
          )}
          <Pager page={data.page} prefix="close-groups" noun="个分组" label="分组" />
        </Card>
      </Stack>
    );
  };
}
function VersionRow(props: { bar: Bar; group: Key }): JSX.Element {
  return () => {
    const { bar, group } = props;
    const currency = group.currency;
    return (
      <Stack>
        <Caption text={`获取于 ${bar.fetched_at}`} />
        <Facts
          items={[
            { title: "开盘", value: price(bar.open_scaled, currency) },
            { title: "最高", value: price(bar.high_scaled, currency) },
            { title: "最低", value: price(bar.low_scaled, currency) },
            { title: "收盘", value: price(bar.close_scaled, currency) },
            { title: "成交量（源单位）", value: bar.volume ?? "未记录" },
            { title: "来源", value: sourceLabel(bar.provider) },
          ]}
        />
      </Stack>
    );
  };
}
export function VersionsPage(props: {
  data: NaviExtension.ValuationCloseVersionsResult;
}): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Sections security={data.security} section="closes" />
        <Card title="收盘价历史版本">
          <Caption
            text={`${marketLabel(data.group.market)} · ${data.group.symbol} · ${data.group.currency}`}
          />
          <Caption text={data.group.day} />
          <ActionButton label="返回收盘价分组" action="close-back" />
          {data.page.total === 0 ? (
            <Caption text="此分组没有可显示的版本。" />
          ) : (
            data.page.items.map((bar) => <VersionRow bar={bar} group={data.group} />)
          )}
          <Pager page={data.page} prefix="close-versions" noun="个版本" label="版本" />
        </Card>
      </Stack>
    );
  };
}
function ChangeRow(props: { row: Change }): JSX.Element {
  return () => {
    const { row } = props;
    const amount =
      row.kind === "rate"
        ? `${price(row.value_scaled, "CNY")}${row.currency === null ? "（原币种未记录）" : ` / ${row.currency}`}`
        : price(row.value_scaled, row.currency);
    return (
      <Stack>
        <Caption text={row.name} />
        <Caption text={`${row.kind === "rate" ? "汇率变动" : "标的价格变动"} · ${row.day}`} />
        <Facts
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
      </Stack>
    );
  };
}
export function ChangesPage(props: { data: NaviExtension.ValuationChangesResult }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Sections security={data.security} section="changes" />
        <Card title="估值变动记录">
          <Caption text="保留实际收到的汇率与价格观察、来源及记录时间；这不是净值变化或收益计算。" />
          {data.page.total === 0 ? (
            <Caption text="尚无估值变动记录。" />
          ) : (
            data.page.items.map((row) => <ChangeRow row={row} />)
          )}
          <Pager page={data.page} prefix="changes" noun="条变动" label="变动" />
        </Card>
      </Stack>
    );
  };
}
