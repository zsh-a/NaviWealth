import {
  assetDate,
  Caption,
  formatObservedTime,
  formatValuationSource,
  HistoryDisclosure,
  InfoRow,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { displayPrice } from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { FeatureInput } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline, TaskSheet } from "naviwealth-sdk/ui";
import { type JSX, signal, View } from "nsh";
import { tr } from "./i18n";
import type { Sample } from "./price-view";

const EXT = "asset-overview";
const PAGE = 6;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;

export function chartSource(provider: string | null): string {
  if (provider === "tencent:live") {
    return tr("腾讯行情 · 暂定");
  }
  return provider === "mixed" ? tr("多个行情源") : formatValuationSource(provider);
}

function BarSource(props: { bar: Bar; close: string }): JSX.Element {
  return () => {
    const { bar, close } = props;
    return (
      <InfoRow
        label={chartSource(bar.provider)}
        subtitle={[
          formatObservedTime(bar.fetched_at),
          bar.volume !== null ? tr("成交量 %{v}", { v: bar.volume }) : "",
        ]
          .filter(Boolean)
          .join(" · ")}
        value={close}
      />
    );
  };
}

function changeSource(row: Change): string {
  return [
    formatValuationSource(row.source),
    row.previous_binding ? tr("原绑定") : "",
    row.baseline ? tr("基线留存") : "",
    formatObservedTime(row.received_at),
  ]
    .filter(Boolean)
    .join(" · ");
}

function ChangeRow(props: { row: Change; previous?: Change }): JSX.Element {
  return () => {
    const { row, previous } = props;
    const retracted = row.value_scaled === "0" && row.source === "manual_retracted";
    const source = changeSource(row);
    return (
      <Stack gap={0}>
        {(!previous || changeSource(previous) !== source) && (
          <View style={{ paddingTop: 8 }}>
            <Caption text={source} />
          </View>
        )}
        <InfoRow
          label={assetDate(row.day)}
          value={retracted ? tr("已撤回") : displayPrice(row.value_scaled, row.currency ?? "")}
        />
      </Stack>
    );
  };
}

/** Where the shown price came from: its bar, every saved version of that close
 * and the owner's own corrections. Read only while it is open. */
export function PriceSources(props: {
  scope: NaviExtension.Scope;
  active: boolean;
  security: string;
  instrument: NaviExtension.ValuationInstrument | undefined;
  point: Sample | undefined;
  summary: string;
  name?: string;
  input?: FeatureInput;
}): JSX.Element {
  const dismissed = signal(0);
  const open = () =>
    props.active && props.input?.action === "more" && props.input.revision !== dismissed();
  const versionsOpen = signal(false);
  const close = () => {
    dismissed.set(props.input?.revision ?? 0);
    versionsOpen.set(false);
  };
  const group = () => {
    const { market, symbol, currency } = props.instrument ?? {};
    const point = props.point;
    return market && symbol && currency && point && point.versions > 1
      ? { market, symbol, currency, day: point.day }
      : null;
  };
  const versions = useInfiniteQuery<NaviExtension.ValuationCloseVersionsResult, Bar>(
    EXT,
    () => props.scope,
    (page) => {
      const key = group();
      return key
        ? { type: "valuation-close-versions", security: props.security, group: key, page }
        : null;
    },
    () => open() && versionsOpen(),
    PAGE,
    (data) => data.page,
  );
  const changes = useInfiniteQuery<NaviExtension.ValuationChangesResult, Change>(
    EXT,
    () => props.scope,
    (page) => ({ type: "valuation-changes", security: props.security, page }),
    open,
    PAGE,
    (data) => data.page,
  );
  const currency = () => props.instrument?.currency ?? "";
  return (
    <TaskSheet
      id="price-sources"
      title={tr("价格来源与历史")}
      closeLabel={tr("关闭")}
      mode="detail"
      open={open()}
      close={close}
    >
      <Stack gap={12}>
        <If when={props.name}>{(name) => <Caption text={name()} />}</If>
        {() => {
          const p = props.point;
          return p?.bar ? (
            <Stack gap={8}>
              <InfoRow
                label={props.summary}
                subtitle={tr("获取于 %{time}", { time: formatObservedTime(p.bar.fetched_at) })}
                value={p.bar.volume === null ? undefined : tr("成交量 %{v}", { v: p.bar.volume })}
              />
              {p.bucket && (
                <Caption
                  text={[
                    tr("根据 %{n} 个交易日汇总", { n: p.bucket.sessions }),
                    p.bucket.partial ? tr("本期数据可能不完整") : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                />
              )}
            </Stack>
          ) : (
            <InfoRow label={props.summary} />
          );
        }}
        <If when={group() !== null}>
          <HistoryDisclosure
            id="price-versions"
            title={tr("收盘价版本")}
            value={String(props.point?.versions ?? 0)}
            expanded={versionsOpen()}
            toggle={() => versionsOpen.set(!versionsOpen())}
          >
            <ContinuousList
              items={versions.items()}
              keyExtractor={(bar) => JSON.stringify([bar.provider, bar.fetched_at])}
              resource={versions}
              autoLoad={false}
              testID="close-versions"
            >
              {(bar, index) => (
                <View testID={`close-version-${index()}`}>
                  {index() > 0 && <Hairline />}
                  <BarSource bar={bar()} close={displayPrice(bar().close_scaled, currency())} />
                </View>
              )}
            </ContinuousList>
          </HistoryDisclosure>
        </If>
        <If when={(changes.total() ?? 0) > 0}>
          <Stack gap={4}>
            <DesignText variant="subhead" tone="muted">
              {tr("修改记录")}
            </DesignText>
            <ContinuousList
              items={changes.items()}
              keyExtractor={(row) => row.id}
              resource={changes}
              autoLoad={false}
              testID="changes"
            >
              {(row, index) => (
                <Stack gap={0} testID={`valuation-change-${index()}`}>
                  {index() > 0 && <Hairline />}
                  <ChangeRow row={row()} previous={changes.items()[index() - 1]} />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
      </Stack>
    </TaskSheet>
  );
}
