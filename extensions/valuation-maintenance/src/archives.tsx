import {
  ActionRow,
  Caption,
  Facts,
  InfoRow,
  InlineBack,
  KeyValueGrid,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { View } from "nsh";
import { formatObservedTime, marketLabel, Pager, price, sourceLabel } from "./common";

type Group = NaviExtension.ValuationCloseGroup;
type Key = NaviExtension.ValuationCloseKey;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;

function GroupRow(props: { row: Group; index: number; pending: boolean }): JSX.Element {
  return () => {
    const { row, index } = props;
    const { key, latest } = row;
    return (
      <ActionRow
        label={`${key.symbol} · ${key.day}`}
        subtitle={`${marketLabel(key.market)} · ${row.version_count} 个版本 · ${sourceLabel(latest.provider)}`}
        value={price(latest.close_scaled, key.currency)}
        action={`close-group-${index}`}
        payload={{ group: key }}
        disabled={props.pending}
      />
    );
  };
}

export function ClosesPage(props: {
  data: NaviExtension.ValuationClosesResult;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title="收盘价分组">
      <Caption text="按市场、标的和日期保存原始收盘价，点开可查看历史版本。" />
      {props.data.page.total === 0 ? (
        <Caption text="尚无收盘价记录。" />
      ) : (
        <Stack gap={0}>
          {props.data.page.items.map((row, index) => (
            <Stack gap={0}>
              {index > 0 && <Hairline />}
              <GroupRow row={row} index={index} pending={props.pending} />
            </Stack>
          ))}
        </Stack>
      )}
      <Pager page={props.data.page} prefix="close-groups" noun="个分组" disabled={props.pending} />
    </Section>
  );
}

function VersionRow(props: { bar: Bar; group: Key }): JSX.Element {
  return () => {
    const { bar, group } = props;
    const currency = group.currency;
    return (
      <Stack gap={10}>
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            justifyContent: "space-between",
            alignItems: "baseline",
            gap: 6,
          }}
        >
          <DesignText variant="subhead">{sourceLabel(bar.provider)}</DesignText>
          <Caption text={formatObservedTime(bar.fetched_at)} />
        </View>
        <KeyValueGrid
          items={[
            { label: "开盘", value: price(bar.open_scaled, currency) },
            { label: "最高", value: price(bar.high_scaled, currency) },
            { label: "最低", value: price(bar.low_scaled, currency) },
            { label: "收盘", value: price(bar.close_scaled, currency) },
          ]}
        />
        <If when={bar.volume !== null}>
          <Facts items={[{ title: "成交量", value: bar.volume ?? "" }]} />
        </If>
      </Stack>
    );
  };
}

export function VersionsPage(props: {
  data: NaviExtension.ValuationCloseVersionsResult;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack gap={16}>
      <InlineBack label="返回收盘价分组" action="close-back" />
      <Stack gap={4}>
        <DesignText variant="headline">{`${props.data.group.symbol} · ${props.data.group.day}`}</DesignText>
        <Caption text={`${marketLabel(props.data.group.market)} · ${props.data.group.currency}`} />
      </Stack>
      <Hairline />
      <Section title="收盘价历史版本">
        {props.data.page.total === 0 ? (
          <Caption text="此分组没有可显示的版本。" />
        ) : (
          <Stack gap={0}>
            {props.data.page.items.map((bar, index) => (
              <Stack gap={0}>
                {index > 0 && <Hairline />}
                <View style={{ paddingVertical: 10 }}>
                  <VersionRow bar={bar} group={props.data.group} />
                </View>
              </Stack>
            ))}
          </Stack>
        )}
        <Pager
          page={props.data.page}
          prefix="close-versions"
          noun="个版本"
          disabled={props.pending}
        />
      </Section>
    </Stack>
  );
}

function ChangeRow(props: { row: Change }): JSX.Element {
  return () => {
    const { row } = props;
    const isRetracted = row.value_scaled === "0" && row.source === "manual_retracted";
    const amount = isRetracted
      ? "已撤回"
      : row.kind === "rate"
        ? `${price(row.value_scaled, "CNY")}${row.currency === null ? "" : ` / ${row.currency}`}`
        : price(row.value_scaled, row.currency);
    const title = row.kind === "security" && row.symbol ? `${row.name} · ${row.symbol}` : row.name;
    const flags = [row.previous_binding ? "原绑定" : null, row.baseline ? "基线留存" : null].filter(
      (part): part is string => part !== null,
    );
    const meta = [
      row.day,
      sourceLabel(row.source),
      formatObservedTime(row.received_at),
      ...flags,
    ].join(" · ");
    return (
      <InfoRow
        label={title}
        subtitle={meta}
        value={amount}
        valueTone={isRetracted ? "muted" : "ink"}
      />
    );
  };
}

export function ChangesPage(props: {
  data: NaviExtension.ValuationChangesResult;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title="估值变动记录">
      <Caption text="记录实际收到的汇率与标的价格观察及来源。" />
      {props.data.page.total === 0 ? (
        <Caption text="尚无估值变动记录。" />
      ) : (
        <Stack gap={0}>
          {props.data.page.items.map((row, index) => (
            <Stack gap={0}>
              {index > 0 && <Hairline />}
              <ChangeRow row={row} />
            </Stack>
          ))}
        </Stack>
      )}
      <Pager page={props.data.page} prefix="changes" noun="条变动" disabled={props.pending} />
    </Section>
  );
}
