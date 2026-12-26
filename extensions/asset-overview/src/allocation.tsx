import { DesignAllocationGoals } from "naviwealth/native";
import { ActionRow as AssetActionRow, Caption, MoneyMetric, Stack } from "naviwealth-sdk/assets/ui";
import { ChartRange } from "naviwealth-sdk/charts/range";
import { displayAmount } from "naviwealth-sdk/money";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignText,
  LineInput,
  Note,
  palette,
  pressed,
  selectionHaptic,
  TaskSheet,
  useDraftExit,
} from "naviwealth-sdk/ui";
import {
  Canvas,
  computed,
  createAnimatedValue,
  createMotion,
  effect,
  fontScale,
  Keyboard,
  Loading,
  reduceMotion,
  type Signal,
  signal,
  View,
  windowSize,
} from "nsh";
import { Button } from "nsh/base";
import { DirectoryRows } from "./directory";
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
  return `${tenths / 10}%`;
}

type Slice = NaviExtension.PortfolioAllocationSlice;
const turn = Math.PI * 2;

type Dimension = NaviExtension.PortfolioDimension;
type Selection = Signal<{ dimension: Dimension; key: string } | null>;
function AllocationRing(props: {
  scope: NaviExtension.Scope;
  investments: boolean;
  totalLabel: string;
  currency: NaviExtension.CurrencyCode;
  dimension: Dimension;
  selection: Selection;
  slices: Slice[];
  targets?: TargetWeights;
}) {
  const p = palette();
  // Expand the space for larger text, not the stroke. Selection must not move the ring.
  const ring = computed(() => {
    const inset = 41;
    const size = Math.min(
      windowSize().width - 2 * p().gutter,
      154 * Math.max(1, fontScale()) + 2 * inset,
    );
    const center = size / 2;
    return {
      box: { width: size, height: size },
      center,
      radius: center - 17,
      readoutWidth: size - 2 * inset,
    };
  });
  const selected = () =>
    props.selection()?.dimension === props.dimension ? props.selection()?.key : null;
  const total = computed(() => props.slices.reduce((sum, s) => sum + BigInt(s.minor), 0n));
  const color = (index: number) => p().allocation[index % p().allocation.length];
  const active = computed(() => props.slices.find((s) => s.key === selected()));
  const arcs = computed(() => {
    let angle = 0;
    return props.slices.map((slice, i) => {
      const start = angle;
      // Use the exact amounts, not rounded percentage labels, for hit testing.
      angle += total() ? (Number((BigInt(slice.minor) * 1000000n) / total()) / 1000000) * turn : 0;
      return { start, end: i === props.slices.length - 1 ? turn : angle, key: slice.key };
    });
  });
  const readout = createMotion();
  const weight = createAnimatedValue(25);
  const choose = (key: string | null) => {
    selectionHaptic();
    void readout.play("fadeIn", { duration: 160 });
    if (!reduceMotion() && key && key !== selected()) {
      weight.set(20);
      void weight.timing(25, { duration: 180, easing: "easeOut" });
    }
    props.selection.set(!key || key === selected() ? null : { dimension: props.dimension, key });
  };
  const rows = computed(() => {
    const missing = Object.keys(props.targets ?? {}).filter(
      (key) => !props.slices.some((s) => s.key === key),
    );
    return [
      ...props.slices,
      ...missing.map((key) => ({ key, minor: "0", share_tenths: 0, member_count: 0 })),
    ];
  });
  return (
    <View style={{ alignItems: "center", gap: 16, paddingVertical: 8 }}>
      <If when={props.slices.length > 1}>
        <View style={{ ...ring().box, alignItems: "center", justifyContent: "center" }}>
          <Canvas
            testID="allocation-ring"
            accessibilityElementsHidden
            style={{ position: "absolute", ...ring().box }}
            onPress={({ position }) => {
              const { center, radius } = ring();
              const x = position.x - center,
                y = position.y - center;
              const distance = Math.hypot(x, y);
              if (distance < radius - 22) {
                if (active()) {
                  choose(null);
                }
                return;
              }
              if (distance > radius + 22) {
                return;
              }
              const angle = (Math.atan2(y, x) + Math.PI / 2 + turn) % turn;
              const hit = arcs().find((a) => a.start <= angle && angle < a.end);
              if (hit) {
                choose(hit.key);
              }
            }}
            draw={(cx) => {
              const { center, radius } = ring();
              const focus = active()?.key;
              arcs().forEach(({ start, end, key }, index) => {
                if (end <= start) {
                  return;
                }
                const gap = Math.min(0.023, (end - start) / 5);
                cx.beginPath();
                cx.arc(center, center, radius, start - Math.PI / 2 + gap, end - Math.PI / 2 - gap);
                cx.lineWidth = key === focus ? weight : 20;
                cx.strokeStyle =
                  focus && key !== focus ? `${color(index).slice(0, 7)}92` : color(index);
                cx.stroke();
              });
            }}
          />
          <View
            style={{
              ...readout.style,
              pointerEvents: "none",
              width: ring().readoutWidth,
              alignItems: "center",
              gap: 4,
            }}
          >
            <If
              when={active()}
              else={
                <DesignText tone="muted" variant="subhead">
                  {props.totalLabel}
                </DesignText>
              }
            >
              {(item) => (
                <>
                  <DesignText fit tone="muted" variant="subhead">
                    {sliceLabel(item().key)}
                  </DesignText>
                  <DesignText numeric fit variant="lead">
                    {shareLabel(item().share_tenths)}
                  </DesignText>
                </>
              )}
            </If>
            <View class="text-center" style={{ width: "100%", flexDirection: "row" }}>
              <MoneyMetric
                testID="allocation-value"
                currency={props.currency}
                minor={active()?.minor ?? String(total())}
                scale={active() ? "compact" : "lead"}
              />
            </View>
          </View>
        </View>
      </If>
      <View style={{ width: "100%", gap: 2 }}>
        <Each of={rows()} key={(s) => s.key}>
          {(slice, i) => {
            const label = () => sliceLabel(slice().key);
            const amount = () => displayAmount(slice().minor, props.currency);
            const ratio = () => shareLabel(slice().share_tenths);
            const focused = () => active()?.key === slice().key;
            const target = () => props.targets?.[slice().key];
            const drift = () => {
              const v = target();
              if (v === undefined) {
                return "";
              }
              const gap = slice().share_tenths - v;
              const delta = BigInt(slice().minor) - (total() * BigInt(v) + 500n) / 1000n;
              const diff = displayAmount(String(delta < 0n ? -delta : delta), props.currency);
              return [
                tr("目标 %{target}", { target: shareLabel(v) }),
                gap > 0
                  ? tr("高 %{n} 个百分点", { n: gap / 10 })
                  : gap < 0
                    ? tr("低 %{n} 个百分点", { n: -gap / 10 })
                    : "",
                delta === 0n
                  ? tr("已达标")
                  : delta > 0n
                    ? tr("超出 %{amount}", { amount: diff })
                    : tr("少 %{amount}", { amount: diff }),
              ]
                .filter(Boolean)
                .join(" · ");
            };
            const stack = () => windowSize().width / fontScale() < 345 || amount().length > 14;
            return (
              <Stack gap={0}>
                <Button
                  testID={`allocation-slice-${i()}`}
                  accessibilityLabel={[label(), ratio(), amount(), drift()]
                    .filter(Boolean)
                    .join(" · ")}
                  disabled={i() >= props.slices.length}
                  accessibilityState={{ selected: focused() }}
                  onPress={() => choose(slice().key)}
                  activeStyle={pressed("row")}
                  style={{
                    minHeight: 52,
                    paddingHorizontal: 10,
                    paddingVertical: 8,
                    borderRadius: 14,
                    gap: 4,
                    justifyContent: "center",
                    backgroundColor: focused() ? `${p().accent.slice(0, 7)}11` : "transparent",
                  }}
                >
                  <View
                    style={{ flexDirection: "row", gap: 8, alignItems: "center", flexWrap: "wrap" }}
                  >
                    <View
                      style={{
                        width: 9,
                        height: 9,
                        borderRadius: 5,
                        backgroundColor: i() < props.slices.length ? color(i()) : p().lineStrong,
                      }}
                    />
                    <View style={{ flex: 1, minWidth: 70 }}>
                      <DesignText variant="body" tone={focused() ? "accent" : "ink"}>
                        {label()}
                      </DesignText>
                    </View>
                    <DesignText numeric variant="callout" tone={focused() ? "accent" : "muted"}>
                      {ratio()}
                    </DesignText>
                    <View
                      style={{
                        minWidth: 102,
                        ...(stack() ? { width: "100%" as const } : {}),
                        alignItems: "flex-end",
                      }}
                    >
                      <DesignText numeric variant="headline" tone={focused() ? "accent" : "ink"}>
                        {amount()}
                      </DesignText>
                    </View>
                  </View>
                  <If when={drift()}>
                    {(text) => (
                      <View style={{ paddingLeft: 17 }}>
                        <DesignText variant="subhead" tone="muted">
                          {text()}
                        </DesignText>
                      </View>
                    )}
                  </If>
                </Button>
                <If when={focused()}>
                  <View style={{ paddingLeft: 26 }}>
                    <DirectoryRows
                      scope={props.scope}
                      currency={props.currency}
                      filter={{
                        type: "allocation",
                        investments: props.investments,
                        group: { dimension: props.dimension, key: slice().key },
                      }}
                    />
                  </View>
                </If>
              </Stack>
            );
          }}
        </Each>
      </View>
    </View>
  );
}

const sliceLabel = (key: string) => LABELS[key] ?? key.replace(/^[1-6]:/, "");

export function AllocationOverview(props: {
  day: string;
  choice: Signal<string>;
  selection: Selection;
  historical: string;
  editing: Signal<boolean>;
  scope: NaviExtension.Scope;
  data: NaviExtension.PortfolioAllocationSummary;
  currency: NaviExtension.CurrencyCode;
  investments: Signal<boolean>;
}) {
  const allocation = () => props.data;
  const dimensions = computed(() => {
    const a = allocation();
    const available: { value: Dimension; label: string; slices: Slice[] }[] = [
      { value: "type", label: tr("类型"), slices: a.by_type },
      { value: "market", label: tr("市场"), slices: a.by_market ?? [] },
      { value: "currency", label: tr("币种"), slices: a.by_currency },
      { value: "member", label: tr("标的"), slices: a.by_member ?? [] },
    ];
    const split = available.filter((d) => d.slices.length > 1);
    return split.length ? split : available.filter((d) => d.slices.length).slice(0, 1);
  });
  const choice = props.choice;
  const current = computed(() => dimensions().find((d) => d.value === choice()) ?? dimensions()[0]);
  const totalLabel = () =>
    props.investments() ? tr("当前持仓市值") : props.historical ? tr("当前正资产") : tr("正资产");
  const editable = () =>
    !props.investments() &&
    !allocation().excluded_currencies.length &&
    dimensions().some((d) => d.value !== "member");
  return (
    <Stack gap={12} testID="native-assets-allocation">
      <If
        when={
          props.investments() ||
          (allocation().by_type.length > 1 &&
            allocation().by_type.some((s) => s.key === "holdings"))
        }
        else={current()?.slices.length === 1 ? <Caption text={totalLabel()} /> : null}
      >
        <Action
          id="allocation-scope"
          variant="inline"
          size="compact"
          label={props.investments() ? tr("查看全部正资产") : tr("仅看持仓")}
          run={() => {
            props.selection.set(null);
            props.choice.set("");
            props.investments.set(!props.investments());
          }}
        />
      </If>
      <If when={props.editing() && current()?.value === "member" && editable()}>
        <TaskSheet
          mode="compact"
          id="target-dimension"
          title={tr("配置目标")}
          closeLabel={tr("关闭")}
          open
          close={() => props.editing.set(false)}
        >
          <Each of={dimensions().filter((d) => d.value !== "member")} key={(d) => d.value}>
            {(item) => (
              <ActionRow
                id={`target-dimension-${item().value}`}
                label={item().label}
                run={() => choice.set(item().value)}
              />
            )}
          </Each>
        </TaskSheet>
      </If>
      <If when={props.data.excluded_currencies.length > 0}>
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
            <Each of={[dimension()]} key={(d) => d.value}>
              {(item) => (
                <If
                  when={item().value !== "member" && editable()}
                  else={
                    <AllocationRing
                      totalLabel={totalLabel()}
                      currency={props.currency}
                      scope={props.scope}
                      investments={props.investments()}
                      selection={props.selection}
                      dimension={item().value}
                      slices={item().slices}
                    />
                  }
                >
                  <Targets
                    totalLabel={totalLabel()}
                    day={props.day}
                    currency={props.currency}
                    selection={props.selection}
                    scope={props.scope}
                    dimension={item().value}
                    label={item().label}
                    slices={item().slices}
                    editing={props.editing}
                  />
                </If>
              )}
            </Each>
          </Stack>
        )}
      </If>
      <If when={props.editing() && !editable()}>
        <TaskSheet
          mode="compact"
          id="targets-unavailable"
          title={tr("配置目标")}
          closeLabel={tr("关闭")}
          open
          close={() => props.editing.set(false)}
        >
          <Note>{tr("需要可折算的分类资产才能设置目标。")}</Note>
        </TaskSheet>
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
  totalLabel: string;
  day: string;
  currency: NaviExtension.CurrencyCode;
  selection: Selection;
  label: string;
  editing: Signal<boolean>;
  dimension: Dimension;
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
  const targetWidth = () => Math.min(128, 96 * fontScale());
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
  effect(() => {
    if (props.editing() && !edit() && source.data() !== undefined) {
      start();
    }
  });
  function finish() {
    props.editing.set(false);
    edit.set(null);
    error.set("");
  }
  const validation = computed(() => {
    const weights: TargetWeights = {};
    let remaining = 1000;
    for (const [k, raw] of Object.entries(edit()?.values ?? {})) {
      const v = raw.trim();
      if (!v) {
        continue;
      }
      if (!/^\d{1,3}(\.\d?)?$/.test(v)) {
        return { error: tr("请输入百分比，最多一位小数") };
      }
      const [whole, part] = v.split(".");
      weights[k] = Number(whole) * 10 + Number(part ?? 0);
      remaining -= weights[k];
    }
    return remaining < 0 ? { error: tr("目标合计不能超过 100%") } : { weights, remaining };
  });
  const dirty = computed(() => {
    const draft = edit();
    if (!draft) {
      return false;
    }
    const original = targets(draft.original);
    const next = validation().weights;
    return (
      !next ||
      Object.keys(original).length !== Object.keys(next).length ||
      Object.keys(next).some((k) => original[k] !== next[k])
    );
  });
  const exit = useDraftExit({
    dirty,
    busy: pending,
    close: finish,
    title: tr("放弃未保存的修改？"),
    keep: tr("继续编辑"),
    discard: tr("放弃"),
  });
  const canSave = () => dirty() && !!validation().weights && !exit.blocked();
  async function save() {
    const draft = edit();
    const next = validation().weights;
    if (!draft || !next || !canSave()) {
      return;
    }
    pending.set(true);
    try {
      await setPreference("asset-overview", props.scope, preference, next, draft.original);
      Keyboard.dismiss();
      finish();
    } catch {
      error.set(tr("保存失败，请重新编辑"));
    } finally {
      pending.set(false);
    }
  }
  return (
    <>
      <AllocationRing
        totalLabel={props.totalLabel}
        currency={props.currency}
        scope={props.scope}
        investments={false}
        dimension={props.dimension}
        selection={props.selection}
        slices={props.slices}
        targets={saved()}
      />
      <If when={Object.keys(saved()).length > 0}>
        <AssetActionRow
          id="ask-allocation"
          label={tr("解读配置偏离")}
          run={{
            type: "ask-asset",
            question: { type: "allocation", dimension: props.dimension },
            currency: props.currency,
            from: props.day,
            to: props.day,
          }}
        />
      </If>
      <DesignAllocationGoals dimension={props.dimension} />
      <If when={props.editing()}>
        <TaskSheet
          open
          mode="compact"
          id="targets"
          title={`${tr("配置目标")} · ${props.label}`}
          closeLabel={tr("关闭")}
          close={exit.cancel}
          footer={
            <Action
              id="target-save"
              label={tr("保存")}
              primary
              disabled={!canSave()}
              run={() => void save()}
            />
          }
        >
          <If
            when={edit()}
            else={source.error() ? <Note error>{source.error()}</Note> : <Loading />}
          >
            <View
              style={{
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "flex-end",
                gap: 16,
              }}
            >
              <DesignText variant="subhead" tone="muted">
                {tr("当前")}
              </DesignText>
              <View style={{ width: targetWidth(), alignItems: "flex-end" }}>
                <DesignText variant="subhead" tone="muted">
                  {tr("目标")}
                </DesignText>
              </View>
            </View>
            <Each of={keys()} key={(key) => key}>
              {(key) => (
                <View style={{ flexDirection: "row", alignItems: "center", gap: 16 }}>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <DesignText>{sliceLabel(key())}</DesignText>
                  </View>
                  <DesignText numeric variant="subhead" tone="muted">
                    {shareLabel(current(key()))}
                  </DesignText>
                  <View style={{ width: targetWidth() }}>
                    <LineInput
                      testID={`target-${key()}`}
                      label={`${sliceLabel(key())} ${tr("目标")} %`}
                      placeholder={tr("未设")}
                      maxLength={5}
                      value={edit()?.values[key()] ?? ""}
                      onChange={(value) => {
                        const old = edit();
                        if (old && !pending()) {
                          error.set("");
                          edit.set({ ...old, values: { ...old.values, [key()]: value } });
                        }
                      }}
                      numeric
                      unit={edit()?.values[key()]?.trim() ? "%" : undefined}
                    />
                  </View>
                </View>
              )}
            </Each>
          </If>
          <If when={edit()}>
            <If
              when={validation().error || error()}
              else={
                <Note>{tr("剩余可分配 %{v}", { v: shareLabel(validation().remaining ?? 0) })}</Note>
              }
            >
              {(message) => <Note error>{message()}</Note>}
            </If>
          </If>
        </TaskSheet>
      </If>
    </>
  );
}
