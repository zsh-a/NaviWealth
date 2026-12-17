import { displayMoneyLabel, formatMillionths } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  assetDate,
  Caption,
  Facts,
  HistoryDisclosure,
  InfoRow,
  KeyValueGrid,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { InfiniteQueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal, View } from "nsh";
import { closeKey, marketLabel, price, sourceLabel } from "./common";
import { tr } from "./i18n";

type Group = NaviExtension.ValuationCloseGroup;
type Key = NaviExtension.ValuationCloseKey;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;

function GroupRow(props: { open: (key: Key) => void; row: Group; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    const { key, latest } = row;
    return (
      <ActionRow
        label={`${key.symbol} · ${assetDate(key.day)}`}
        accessibilityLabel={`${key.symbol} · ${key.day} · ${price(latest.close_scaled, key.currency)}`}
        subtitle={tr("%{v} · %{version_count} 个版本 · %{v1}", {
          v: marketLabel(key.market),
          version_count: row.version_count,
          v1: sourceLabel(latest.provider),
        })}
        value={price(latest.close_scaled, key.currency)}
        run={() => props.open(row.key)}
        id={`close-group-${index}`}
      />
    );
  };
}

export function ClosesPage(props: {
  open: (key: Key) => void;
  resource: InfiniteQueryResource<NaviExtension.ValuationClosesResult, Group>;
}): JSX.Element {
  return (
    <Section>
      <ContinuousList
        items={props.resource.items()}
        keyExtractor={(row) => closeKey(row.key)}
        resource={props.resource}
        testID="close-groups"
        empty={<Caption text={tr("尚无收盘价记录。")} />}
        moreLabel={tr("加载更多分组")}
      >
        {(row, index) => (
          <Stack gap={0}>
            <If when={index() > 0}>
              <Hairline />
            </If>
            <GroupRow open={props.open} row={row()} index={index()} />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

export function VersionRow(props: { bar: Bar; group: Key }): JSX.Element {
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
          <Caption text={bar.fetched_at} />
        </View>
        <KeyValueGrid
          items={[
            { label: tr("开盘"), value: price(bar.open_scaled, currency) },
            { label: tr("最高"), value: price(bar.high_scaled, currency) },
            { label: tr("最低"), value: price(bar.low_scaled, currency) },
            { label: tr("收盘"), value: price(bar.close_scaled, currency) },
          ]}
        />
        <If when={bar.volume !== null}>
          <Facts items={[{ title: tr("成交量"), value: bar.volume ?? "" }]} />
        </If>
      </Stack>
    );
  };
}

export function VersionsPage(props: {
  data: NaviExtension.ValuationCloseVersionsResult;
  resource: InfiniteQueryResource<NaviExtension.ValuationCloseVersionsResult, Bar>;
}): JSX.Element {
  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <DesignText variant="headline">{`${props.data.group.symbol} · ${props.data.group.day}`}</DesignText>
        <Caption text={`${marketLabel(props.data.group.market)} · ${props.data.group.currency}`} />
      </Stack>
      <Hairline />
      <Section>
        <If when={props.data.page.total > 0}>
          <Caption text={tr("共 %{total} 个版本", { total: props.data.page.total })} />
        </If>
        <ContinuousList
          items={props.resource.items()}
          keyExtractor={(bar) => JSON.stringify([bar.provider, bar.fetched_at])}
          resource={props.resource}
          estimatedItemSize={184}
          testID="close-versions"
          empty={<Caption text={tr("此分组没有可显示的版本。")} />}
          moreLabel={tr("加载更多版本")}
        >
          {(bar, index) => (
            <Stack gap={0} testID={`close-version-${index()}`}>
              <If when={index() > 0}>
                <Hairline />
              </If>
              <View style={{ paddingVertical: 10 }}>
                <VersionRow bar={bar()} group={props.data.group} />
              </View>
            </Stack>
          )}
        </ContinuousList>
      </Section>
    </Stack>
  );
}

function ChangeRow(props: { row: Change; index: number }): JSX.Element {
  const open = signal(false);
  return () => {
    const { row } = props;
    const isRetracted = row.value_scaled === "0" && row.source === "manual_retracted";
    const amount = isRetracted
      ? tr("已撤回")
      : row.kind === "rate"
        ? `${price(row.value_scaled, "CNY")}${row.currency === null ? "" : ` / ${row.currency}`}`
        : price(row.value_scaled, row.currency);
    const title = row.kind === "security" && row.symbol ? `${row.name} · ${row.symbol}` : row.name;
    const flags = [
      row.previous_binding ? tr("原绑定") : null,
      row.baseline ? tr("基线留存") : null,
    ].filter((part): part is string => part !== null);
    const meta = [assetDate(row.day), sourceLabel(row.source), ...flags].join(" · ");
    return (
      <Stack gap={0}>
        <HistoryDisclosure
          title={title}
          subtitle={meta}
          id={`valuation-receipt-${props.index}`}
          value={
            row.kind === "rate" && !isRetracted
              ? formatMillionths(row.value_scaled)
              : displayMoneyLabel(amount)
          }
          expanded={open()}
          toggle={() => open.set(!open())}
        >
          <Stack gap={6}>
            <InfoRow label={row.day} value={amount} />
            <Caption text={tr("接收时间：%{time}", { time: row.received_at })} />
          </Stack>
        </HistoryDisclosure>
      </Stack>
    );
  };
}

export function ChangesPage(props: {
  resource: InfiniteQueryResource<NaviExtension.ValuationChangesResult, Change>;
}): JSX.Element {
  return (
    <Section>
      <ContinuousList
        items={props.resource.items()}
        keyExtractor={(row) => row.id}
        resource={props.resource}
        testID="changes"
        empty={<Caption text={tr("尚无估值变动记录。")} />}
        moreLabel={tr("加载更多变动")}
      >
        {(row, index) => (
          <Stack gap={0} testID={`valuation-change-${index()}`}>
            <If when={index() > 0}>
              <Hairline />
            </If>
            <ChangeRow row={row()} index={index()} />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}
