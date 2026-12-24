import { Caption, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import { ChartRange } from "naviwealth-sdk/charts/range";
import { displayAmount } from "naviwealth-sdk/money";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, fieldStyle, Note, palette } from "naviwealth-sdk/ui";
import { Canvas, computed, signal, View } from "nsh";
import { Input } from "nsh/base";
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

function AllocationRing(props: { slices: NaviExtension.PortfolioAllocationSlice[] }) {
  const p = palette();
  const color = (index: number) => p().allocation[index % p().allocation.length];
  return (
    <View
      style={{
        alignItems: "center",
        gap: 16,
        paddingVertical: 12,
      }}
    >
      <If when={props.slices.length > 1}>
        <View style={{ width: 184, height: 184, alignItems: "center", justifyContent: "center" }}>
          <Canvas
            accessibilityElementsHidden
            style={{ position: "absolute", width: 184, height: 184 }}
            draw={(cx) => {
              let angle = -Math.PI / 2;
              props.slices.forEach((slice, index) => {
                const sweep = (Math.PI * 2 * slice.share_tenths) / 1000;
                if (!sweep) {
                  return;
                }
                const gap = Math.min(0.025, sweep / 5);
                cx.beginPath();
                cx.arc(92, 92, 82, angle + gap, angle + sweep - gap);
                cx.lineWidth = 14;
                cx.strokeStyle = color(index);
                cx.stroke();
                angle += sweep;
              });
            }}
          />
          <View style={{ width: 130, alignItems: "center", gap: 4 }}>
            <DesignText variant="caption" tone="muted">
              {tr("分布合计")}
            </DesignText>
            <DesignText numeric fit variant="headline">
              {displayAmount(
                String(props.slices.reduce((sum, item) => sum + BigInt(item.minor), 0n)),
                "CNY",
              )}
            </DesignText>
          </View>
        </View>
      </If>
      <View style={{ width: "100%", gap: 14 }}>
        <Each of={props.slices} key={(slice) => slice.key}>
          {(slice, i) => (
            <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
              <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: color(i()) }} />
              <View style={{ flex: 1 }}>
                <DesignText variant="body">{sliceLabel(slice().key)}</DesignText>
              </View>
              <DesignText numeric variant="subhead" tone="muted">
                {shareLabel(slice().share_tenths)}
              </DesignText>
              <View style={{ minWidth: 102, alignItems: "flex-end" }}>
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
}) {
  const allocation = () => props.data.allocation;
  const dimensions = computed(() => {
    const a = allocation();
    const available = [
      { value: "type", label: tr("按类型"), slices: a.by_type },
      { value: "market", label: tr("按市场"), slices: a.by_market ?? [] },
      { value: "currency", label: tr("按币种"), slices: a.by_currency },
      { value: "member", label: tr("按单项"), slices: a.by_member ?? [] },
    ];
    const split = available.filter((d) => d.slices.length > 1);
    return split.length ? split : available.filter((d) => d.slices.length).slice(0, 1);
  });
  const choice = signal("");
  const current = computed(() => dimensions().find((d) => d.value === choice()) ?? dimensions()[0]);
  return (
    <Stack gap={12} testID="native-assets-allocation">
      <If when={props.data.missing_currencies.length > 0}>
        <Caption text={tr("合计仅含可折算部分")} />
      </If>
      <If when={current()} else={<Caption text={tr("暂无可分配的资产")} />}>
        {(dimension) => (
          <Stack gap={12}>
            <If when={dimensions().length > 1}>
              <ChartRange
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
      <If when={!edit()}>
        <AllocationRing slices={props.slices} />
      </If>
      <Stack gap={4} testID="targets">
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            minHeight: 44,
          }}
        >
          <DesignText variant="headline">{tr("配置目标")}</DesignText>
          <If when={!edit()}>
            <Action
              id="target-edit"
              label={tr("编辑")}
              size="compact"
              variant="inline"
              disabled={source.data() === undefined}
              run={start}
            />
          </If>
        </View>
        <Stack gap={6}>
          <If
            when={!edit()}
            else={
              <Stack gap={6}>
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
                        placeholder={tr("未设")}
                        maxLength={5}
                        value={edit()?.values[key()] ?? ""}
                        onChange={(e) => {
                          const old = edit();
                          if (old && !pending()) {
                            edit.set({ ...old, values: { ...old.values, [key()]: e.value } });
                          }
                        }}
                        keyboardType="decimal-pad"
                        style={{ ...fieldStyle(p(), true), width: 96 }}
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
          </If>
          <If when={error() || source.error()}>
            <Note error>{error() || source.error()}</Note>
          </If>
        </Stack>
      </Stack>
    </>
  );
}
