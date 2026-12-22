import { displayPrice } from "naviwealth-sdk/assets/money";
import {
  assetDate,
  Caption,
  formatObservedTime,
  formatValuationSource,
  HistoryDisclosure,
  InfoRow,
  KeyValueGrid,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { signal, View } from "nsh";
import { tr } from "./i18n";
import type { Sample } from "./price-view";

const EXT = "asset-overview";
const PAGE = 6;
type Bar = NaviExtension.ValuationBar;
type Change = NaviExtension.ValuationChange;

function BarFacts(props: { bar: Bar; currency: string }): JSX.Element {
  return () => {
    const { bar, currency } = props;
    return (
      <Stack gap={6}>
        <KeyValueGrid
          items={[
            { label: tr("开盘"), value: displayPrice(bar.open_scaled, currency) },
            { label: tr("最高"), value: displayPrice(bar.high_scaled, currency) },
            { label: tr("最低"), value: displayPrice(bar.low_scaled, currency) },
            { label: tr("收盘"), value: displayPrice(bar.close_scaled, currency) },
            ...(bar.volume === null ? [] : [{ label: tr("成交量"), value: bar.volume }]),
          ]}
        />
        <Caption
          text={[
            bar.provider === "mixed" ? tr("多个行情源") : formatValuationSource(bar.provider),
            formatObservedTime(bar.fetched_at),
          ].join(" · ")}
        />
      </Stack>
    );
  };
}

function ChangeRow(props: { row: Change }): JSX.Element {
  return () => {
    const { row } = props;
    const retracted = row.value_scaled === "0" && row.source === "manual_retracted";
    return (
      <InfoRow
        label={assetDate(row.day)}
        subtitle={[
          formatValuationSource(row.source),
          row.previous_binding ? tr("原绑定") : "",
          row.baseline ? tr("基线留存") : "",
          formatObservedTime(row.received_at),
        ]
          .filter(Boolean)
          .join(" · ")}
        value={retracted ? tr("已撤回") : displayPrice(row.value_scaled, row.currency ?? "")}
      />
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
  /** Source and date of the shown price, for the closed line. */
  summary: string;
  open: Signal<boolean>;
}): JSX.Element {
  const versionsOpen = signal(false);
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
    () => props.active && props.open() && versionsOpen(),
    PAGE,
    (data) => data.page,
  );
  const changes = useInfiniteQuery<NaviExtension.ValuationChangesResult, Change>(
    EXT,
    () => props.scope,
    (page) => ({ type: "valuation-changes", security: props.security, page }),
    () => props.active && props.open(),
    PAGE,
    (data) => data.page,
  );
  const currency = () => props.instrument?.currency ?? "";
  return (
    <HistoryDisclosure
      id="price-sources"
      title={tr("价格来源")}
      subtitle={props.summary}
      expanded={props.open()}
      toggle={() => props.open.set(!props.open())}
    >
      <Stack gap={12} testID="price-sources">
        {() => {
          const p = props.point;
          return p?.bar ? (
            <Stack gap={8}>
              <BarFacts bar={p.bar} currency={currency()} />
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
          ) : null;
        }}
        <If when={!props.point?.bar && changes.total() === 0}>
          <Caption text={tr("没有更多记录。")} />
        </If>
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
                <View testID={`close-version-${index()}`} style={{ gap: 10, paddingBottom: 10 }}>
                  {index() > 0 && <Hairline />}
                  <BarFacts bar={bar()} currency={currency()} />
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
                  <ChangeRow row={row()} />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
      </Stack>
    </HistoryDisclosure>
  );
}
