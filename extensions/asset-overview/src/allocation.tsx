import {
  Caption,
  Choice,
  DistributionBar,
  HistoryDisclosure,
  InfoRow,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { displayAmount } from "naviwealth-sdk/money";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  DisclosureChevron,
  Note,
  palette,
  pressed,
  textStyle,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { Canvas, computed, signal, View } from "nsh";
import { Button, Input } from "nsh/base";
import { tr } from "./i18n";

const LABELS: Partial<Record<string, string>> = {
  holdings: tr("持仓"),
  funds: tr("资金账户"),
  unbound: tr("未绑定市场"),
  cn_a: tr("A 股"),
  hk_stock: tr("港股"),
  us_stock: tr("美股"),
  remainder: tr("其他资产"),
  bank: tr("银行账户"),
  wallet: tr("电子钱包"),
  cash: tr("现金"),
  brokerage: tr("证券资金"),
  "unclassified-cash": tr("资金账户"),
};
export function shareLabel(tenths: number): string {
  return tenths === 1000 ? "100%" : `${(tenths / 10).toFixed(1)}%`;
}

function Metric(props: { label: string; value: string }) {
  return (
    <Stack gap={3}>
      <DesignText tone="muted" variant="caption">
        {props.label}
      </DesignText>
      <DesignText numeric variant="callout">
        {props.value}
      </DesignText>
    </Stack>
  );
}

/** The debt ratio uses all assets, not the positive-only distribution below. */
function BalanceSheet(props: {
  data: NaviExtension.PortfolioSummary;
  interactive: boolean;
  open: boolean;
  toggle: () => void;
}) {
  const total = () => displayAmount(props.data.assets_minor, "CNY");
  const ratio = () => {
    const assets = BigInt(props.data.assets_minor);
    if (assets <= 0n || props.data.missing_currencies.length) {
      return "—";
    }
    const debt = BigInt(props.data.debt_minor);
    const tenths = ((debt < 0n ? -debt : debt) * 1000n + assets / 2n) / assets;
    return `${debt < 0n ? "−" : ""}${tenths / 10n}.${tenths % 10n}%`;
  };
  return (
    <View
      testID="asset-balance-sheet"
      style={{
        flexDirection: "row",
        justifyContent: "space-between",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 12,
      }}
    >
      <If when={props.interactive} else={<Metric label={tr("总资产")} value={total()} />}>
        <Button
          testID="extension-action-total-assets"
          accessibilityLabel={`${tr("总资产")} ${total()} · ${tr("资产分布")}`}
          accessibilityState={{ expanded: props.open }}
          onPress={props.toggle}
          activeStyle={pressed("row")}
          style={{ minHeight: 48, justifyContent: "center", backgroundColor: "transparent" }}
        >
          <Metric label={tr("总资产")} value={total()} />
        </Button>
      </If>
      <Metric label={tr("总负债")} value={displayAmount(props.data.debt_minor, "CNY")} />
      <Metric label={tr("负债率")} value={ratio()} />
    </View>
  );
}

function AllocationRing(props: { slices: NaviExtension.PortfolioAllocationSlice[] }) {
  const p = palette();
  const color = (index: number) => p().allocation[index % p().allocation.length];
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 20,
        paddingVertical: 12,
      }}
    >
      <Canvas
        accessibilityElementsHidden
        style={{ width: 108, height: 108 }}
        draw={(cx) => {
          let angle = -Math.PI / 2;
          props.slices.forEach((slice, index) => {
            const sweep = (Math.PI * 2 * slice.share_tenths) / 1000;
            if (!sweep) {
              return;
            }
            const gap = Math.min(0.025, sweep / 5);
            cx.beginPath();
            cx.arc(54, 54, 44, angle + gap, angle + sweep - gap);
            cx.lineWidth = 14;
            cx.strokeStyle = color(index);
            cx.stroke();
            angle += sweep;
          });
        }}
      />
      <View style={{ flex: 1, minWidth: 142, gap: 10 }}>
        <Each of={props.slices} key={(slice) => slice.key}>
          {(slice, i) => (
            <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
              <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: color(i()) }} />
              <View style={{ flex: 1, gap: 2 }}>
                <DesignText variant="caption" tone="muted">
                  {sliceLabel(slice().key)} · {shareLabel(slice().share_tenths)}
                </DesignText>
                <DesignText numeric variant="callout">
                  {displayAmount(slice().minor, "CNY")}
                </DesignText>
              </View>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

const sliceLabel = (key: string) => LABELS[key] ?? key.replace(/^[1-6]:/, "");

export function AllocationOverview(props: {
  scope: NaviExtension.Scope;
  data: NaviExtension.PortfolioSummary;
  expanded: boolean;
  toggle: () => void;
  canAnalyze: boolean;
}): JSX.Element {
  const p = palette();
  const allocation = () => props.data.allocation;
  const hasDebt = () =>
    props.data.debt_minor !== "0" ||
    (props.data.debts.total > 0 && props.data.missing_currencies.length > 0);
  const dimensions = computed(() => {
    const a = allocation();
    return [
      { value: "type", label: tr("按类型"), slices: a.by_type },
      { value: "market", label: tr("按市场"), slices: a.by_market ?? [] },
      { value: "currency", label: tr("按币种"), slices: a.by_currency },
      { value: "member", label: tr("按单项"), slices: a.by_member ?? [] },
    ].filter((dimension) => dimension.slices.length > 1);
  });
  const choice = signal("");
  const current = computed(() => dimensions().find((d) => d.value === choice()) ?? dimensions()[0]);
  const canExpand = () => !!current() || props.canAnalyze;
  return (
    <Stack gap={8}>
      <If when={canExpand()}>
        <View
          style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
        >
          <DesignText variant="headline">
            {current() || hasDebt() ? tr("资产分布") : tr("净资产变动")}
          </DesignText>
          <Button
            testID="extension-action-asset-analysis"
            accessibilityLabel={tr("分析")}
            accessibilityState={{ expanded: props.expanded }}
            onPress={props.toggle}
            activeStyle={pressed("row")}
            style={{
              minHeight: p().touch,
              minWidth: p().touch,
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "flex-end",
              gap: 4,
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="subhead" tone="accent">
              {tr("分析")}
            </DesignText>
            <DisclosureChevron expanded={props.expanded} size={15} />
          </Button>
        </View>
      </If>
      <If when={hasDebt()}>
        <BalanceSheet
          data={props.data}
          open={props.expanded}
          toggle={props.toggle}
          interactive={canExpand()}
        />
      </If>
      <If when={props.data.missing_currencies.length > 0}>
        <Caption text={tr("合计仅含可折算部分")} />
      </If>
      <If when={current()}>
        {(dimension) => (
          <If
            when={props.expanded}
            else={
              <DistributionBar
                label={tr("资产分布")}
                id="open-allocation"
                expanded={false}
                run={props.toggle}
                items={dimension().slices.map((slice) => ({
                  label: sliceLabel(slice.key),
                  value: slice.share_tenths,
                  share: shareLabel(slice.share_tenths),
                }))}
              />
            }
          >
            <Stack gap={4} testID="native-assets-allocation">
              <If when={dimensions().length > 1}>
                <Choice
                  controlKey="allocation-mode"
                  label={tr("资产分布")}
                  options={dimensions()}
                  value={dimension().value}
                  onChange={choice.set}
                />
              </If>
              <If
                when={dimension().value !== "member" && !allocation().excluded_currencies.length}
                else={<AllocationRing slices={dimension().slices} />}
              >
                <Each of={[dimension()]} key={(d) => d.value}>
                  {(item) => (
                    <Targets scope={props.scope} dimension={item().value} slices={item().slices} />
                  )}
                </Each>
              </If>
            </Stack>
          </If>
        )}
      </If>
      <If when={allocation().negative_asset_accounts > 0}>
        <Caption
          text={tr("分布不含 %{n} 个账户的负余额：%{v}", {
            n: allocation().negative_asset_accounts,
            v: Object.entries(allocation().negative_balances)
              .map(([code, minor]) => displayAmount(minor, code))
              .join(tr("、")),
          })}
        />
      </If>
    </Stack>
  );
}

type TargetWeights = Record<string, number>;
function targets(value: NaviExtension.Json | undefined): TargetWeights {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return {};
  }
  const result: TargetWeights = {};
  for (const [key, v] of Object.entries(value)) {
    if (
      (Object.hasOwn(LABELS, key) || ["CNY", "USD", "HKD"].includes(key)) &&
      typeof v === "number" &&
      Number.isInteger(v) &&
      v >= 0 &&
      v <= 1000
    ) {
      result[key] = v;
    }
  }
  return result;
}

function Targets(props: {
  dimension: string;
  scope: NaviExtension.Scope;
  slices: NaviExtension.PortfolioAllocationSlice[];
}) {
  const preference = `allocation-targets-${props.dimension}`;
  const source = usePreference("asset-overview", () => props.scope, preference);
  const saved = computed(() => targets(source.data()));
  const open = signal(false);
  const pending = signal(false);
  const error = signal("");
  const edit = signal<{ original: NaviExtension.Json; values: Record<string, string> } | null>(
    null,
  );
  const keys = computed(() => [
    ...new Set([...props.slices.map((s) => s.key), ...Object.keys(saved())]),
  ]);
  const current = (key: string) => props.slices.find((s) => s.key === key)?.share_tenths ?? 0;
  const p = palette();
  function start() {
    const original = source.data();
    if (original === undefined) {
      return;
    }
    edit.set({
      original,
      values: Object.fromEntries(Object.entries(saved()).map(([k, v]) => [k, String(v / 10)])),
    });
    error.set("");
  }
  async function save() {
    const draft = edit();
    if (!draft || pending()) {
      return;
    }
    const next: TargetWeights = {};
    let sum = 0;
    for (const [k, raw] of Object.entries(draft.values)) {
      const v = raw.trim();
      if (!v) {
        continue;
      }
      if (!/^\d{1,3}(\.\d)?$/.test(v)) {
        error.set(tr("请输入百分比，最多一位小数"));
        return;
      }
      const [whole, part] = v.split(".");
      next[k] = Number(whole) * 10 + Number(part ?? 0);
      sum += next[k];
    }
    if (sum > 1000) {
      error.set(tr("目标合计不能超过 100%"));
      return;
    }
    pending.set(true);
    try {
      await setPreference("asset-overview", props.scope, preference, next, draft.original);
      edit.set(null);
      error.set("");
    } catch {
      error.set(tr("保存失败，请重新编辑"));
    } finally {
      pending.set(false);
    }
  }
  return (
    <>
      <If when={!open() || !edit()}>
        <AllocationRing slices={props.slices} />
      </If>
      <HistoryDisclosure
        title={tr("配置目标")}
        id="targets"
        expanded={open()}
        toggle={() => open.set(!open())}
      >
        <Stack gap={6}>
          <If
            when={!edit()}
            else={
              <Stack gap={6}>
                <Caption text={tr("填写目标占比，留空表示不设目标。")} />
                <Each of={keys()} key={(key) => key}>
                  {(key) => (
                    <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
                      <View style={{ flex: 1 }}>
                        <DesignText>{sliceLabel(key())}</DesignText>
                        <DesignText variant="caption" tone="muted">
                          {shareLabel(current(key()))}
                        </DesignText>
                      </View>
                      <Input
                        testID={`target-${key()}`}
                        accessibilityLabel={`${sliceLabel(key())} %`}
                        placeholder="—"
                        maxLength={5}
                        value={edit()?.values[key()] ?? ""}
                        onChange={(e) => {
                          const old = edit();
                          if (old && !pending()) {
                            edit.set({ ...old, values: { ...old.values, [key()]: e.value } });
                          }
                        }}
                        style={{
                          ...textStyle("body"),
                          minHeight: 46,
                          width: 90,
                          paddingHorizontal: 10,
                          borderRadius: 12,
                          backgroundColor: p().track,
                          color: p().ink,
                          placeholderColor: p().muted,
                          caretColor: p().accentInk,
                        }}
                      />
                      <DesignText>%</DesignText>
                    </View>
                  )}
                </Each>
                <View style={{ flexDirection: "row", gap: 12 }}>
                  <Action
                    id="target-save"
                    label={tr("保存")}
                    variant="primary"
                    size="compact"
                    disabled={pending()}
                    run={() => void save()}
                  />
                  <Action
                    label={tr("取消")}
                    disabled={pending()}
                    run={() => {
                      edit.set(null);
                      error.set("");
                    }}
                  />
                </View>
              </Stack>
            }
          >
            <Each of={Object.keys(saved())} key={(key) => key}>
              {(key) => {
                const gap = () => current(key()) - saved()[key()];
                return (
                  <InfoRow
                    label={sliceLabel(key())}
                    subtitle={tr("当前 %{actual} · 目标 %{target}", {
                      actual: shareLabel(current(key())),
                      target: shareLabel(saved()[key()]),
                    })}
                    value={tr("%{n} 个百分点", {
                      n: (gap() > 0 ? "+" : "") + (gap() / 10).toFixed(1),
                    })}
                  />
                );
              }}
            </Each>
            <Action
              id="target-edit"
              label={tr("设置目标占比")}
              variant="inline"
              disabled={source.data() === undefined}
              run={start}
            />
          </If>
          <If when={error() || source.error()}>
            <Note error>{error() || source.error()}</Note>
          </If>
        </Stack>
      </HistoryDisclosure>
    </>
  );
}
