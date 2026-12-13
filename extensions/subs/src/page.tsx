import { NativePages } from "naviwealth/native";
import { minorParts } from "naviwealth-sdk/assets/money";
import {
  type NativeData,
  type NativePageProps,
  setPreference,
  useExtensionData,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ActionRow,
  ContinuousList,
  DesignText,
  Hairline,
  Metric,
  Note,
  palette,
  Section,
  SettingsGroup,
  Tabs,
} from "naviwealth-sdk/ui";
import { fontScale, signal, View, windowSize } from "nsh";
import { tr } from "./i18n";
import {
  accountName,
  activeSubscriptions,
  dayNumber,
  hash,
  monthlyTotalMinor,
  type Subscription,
  subscriptions,
} from "./model";

export { assistantTool } from "./assistant-tool";
export { importCommitted as onImportCommitted } from "./import-hook";

const leadOptions = [
  { value: "d1", label: tr("1 天"), days: 1 },
  { value: "d3", label: tr("3 天"), days: 3 },
  { value: "d7", label: tr("7 天"), days: 7 },
] as const;
type LeadChoice = (typeof leadOptions)[number]["value"];

function yuan(minor: number): string {
  const { sign, decimal } = minorParts(String(minor));
  return `${sign}¥${decimal}`;
}

function leadChoice(storage: NativeData["storage"]): LeadChoice | null {
  const stored = storage.leadDays ?? null;
  if (stored === null) {
    return "d3";
  }
  return stored === "d1" || stored === "d3" || stored === "d7" ? stored : null;
}

function monthlyTotal(items: readonly Subscription[]) {
  const total = monthlyTotalMinor(items);
  return total <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(total) : null;
}

/** Facts are independent of mounting or rendering the Today card. */
export function readFacts(data: NativeData): NaviExtension.Fact[] {
  if (!data.permissions.includes("publish-facts")) {
    return [];
  }
  const items = activeSubscriptions(data);
  const total = monthlyTotal(items);
  return !items.length || total === null
    ? []
    : [{ id: "monthly", label: tr("订阅每月合计"), value: total, unit: "cny_minor" }];
}

/** Dismissals remain in the host; this projection only computes current candidates. */
export function readSuggestions(data: NativeData): NaviExtension.Suggestion[] {
  const lead = leadOptions.find((option) => option.value === leadChoice(data.storage))?.days ?? 3;
  return activeSubscriptions(data)
    .map((item) => ({ ...item, days: dayNumber(item.next) - dayNumber(data.today) }))
    .filter((item) => item.days >= 0 && item.days <= lead)
    .sort((a, b) => a.days - b.days)
    .slice(0, 12)
    .map((item) => ({
      key: `renewal-${item.next}-${hash([item.name, item.minor, item.account, item.next])}`,
      title:
        item.days === 0
          ? tr("%{name} 预计今日续费", { name: item.name })
          : tr("%{name} 预计 %{days} 天后续费", { name: item.name, days: item.days }),
      subtitle: `${yuan(item.minor)} · ${item.next}`,
    }));
}

function ChargeRow(props: { item: Subscription; showAccount?: boolean; share?: number }) {
  const p = palette();
  const large = () =>
    fontScale() > 1.2 ||
    (props.showAccount && windowSize().width / fontScale() < 365) ||
    yuan(props.item.minor).length * 8 * fontScale() > (windowSize().width - 56) * 0.47;
  return (
    <View style={{ gap: 8 }}>
      <View
        style={{
          flexDirection: large() ? "column" : "row",
          alignItems: large() ? "stretch" : "center",
          gap: large() ? 4 : 10,
          minHeight: 48,
          paddingVertical: 4,
        }}
      >
        <View style={{ flex: large() ? undefined : 1, minWidth: 0, gap: 3 }}>
          <DesignText variant="body">{props.item.name}</DesignText>
          <DesignText variant="caption" tone="muted">
            {props.showAccount
              ? accountName(props.item.account)
              : props.item.historical
                ? tr("此前扣款")
                : tr("预计下次 %{next}", { next: props.item.next })}
          </DesignText>
        </View>
        <View
          style={{
            maxWidth: large() ? "100%" : "47%",
            alignItems: large() ? "flex-start" : "flex-end",
            minWidth: 0,
            gap: 3,
          }}
        >
          <DesignText variant="callout" numeric>
            {yuan(props.item.minor)}
          </DesignText>
          {props.showAccount && (
            <DesignText variant="caption" tone="muted">
              {tr("预计 %{next}", { next: props.item.next })}
            </DesignText>
          )}
        </View>
      </View>
      {props.share !== undefined && (
        <View
          style={{ height: 4, borderRadius: 2, overflow: "hidden", backgroundColor: p().track }}
        >
          <View
            style={{
              height: 4,
              borderRadius: 2,
              backgroundColor: p().accent,
              width: `${props.share * 100}%`,
            }}
          />
        </View>
      )}
    </View>
  );
}

function ChargeList(props: {
  items: readonly Subscription[];
  showAccount?: boolean;
  total?: number;
}) {
  return (
    <ContinuousList
      items={props.items}
      keyExtractor={(item) =>
        JSON.stringify([item.name, item.minor, item.account, item.historical ?? false])
      }
      estimatedItemSize={70}
    >
      {(item, index) => (
        <View style={{ gap: 0 }}>
          {index() > 0 && <Hairline />}
          <View style={{ paddingVertical: 4 }}>
            <ChargeRow
              item={item()}
              showAccount={props.showAccount}
              share={props.total ? item().minor / props.total : undefined}
            />
          </View>
        </View>
      )}
    </ContinuousList>
  );
}

function LeadControl(props: NativePageProps & { data: NativeData; hideTitle?: boolean }) {
  const pending = signal(false);
  const error = signal<string | null>(null);
  const choice = () => leadChoice(props.data.storage);

  function choose(value: LeadChoice) {
    if (pending() || props.active === false || value === choice()) {
      return;
    }
    const current = props.data.storage.leadDays ?? null;
    pending.set(true);
    error.set(null);
    void setPreference(props.extension, props.scope, "leadDays", value, current)
      .catch((problem: unknown) => error.set(String(problem)))
      .finally(() => pending.set(false));
  }

  return (
    <View testID="extension-control-leadDays" style={{ gap: 6 }}>
      {!props.hideTitle && <DesignText variant="headline">{tr("提前提醒")}</DesignText>}
      {choice() === null && <Note error>{tr("保存的提前提醒设置无效，请重新选择。")}</Note>}
      <Tabs
        label={tr("提前提醒")}
        options={leadOptions.map((option) => ({
          ...option,
          disabled: pending() || props.active === false,
        }))}
        selected={choice() ?? "d3"}
        onChange={choose}
      />
      <Note>{tr("在打开应用时显示即将续费的提醒。")}</Note>
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function OpenSubscriptions(props: {
  extension: string;
  label: string;
  subtitle?: string;
  value?: string;
}) {
  const error = signal<string | null>(null);
  return (
    <View style={{ gap: 4 }}>
      <ActionRow
        id="subscription-page"
        label={props.label}
        subtitle={props.subtitle}
        value={props.value}
        accessibilityLabel={[props.label, props.subtitle, props.value, tr("查看订阅明细")]
          .filter(Boolean)
          .join(" · ")}
        run={() => {
          error.set(null);
          void NativePages.openExtension(props.extension).catch((problem: unknown) =>
            error.set(String(problem)),
          );
        }}
      />
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function TodayCard(props: { extension: string; data: NativeData }) {
  const items = activeSubscriptions(props.data);
  const total = monthlyTotal(items);
  if (!items.length || total === null) {
    return null;
  }
  return (
    <OpenSubscriptions
      extension={props.extension}
      label={tr("订阅")}
      subtitle={tr("%{length} 个订阅 · 每月", { length: items.length })}
      value={yuan(total)}
    />
  );
}

function AccountCard(props: { extension: string; data: NativeData }) {
  const items = subscriptions(props.data);
  if (!items.length || props.data.scope.type !== "account" || !props.data.scope.id) {
    return null;
  }
  const active = items.filter((item) => !item.historical);
  const history = items.filter((item) => item.historical);
  const total = monthlyTotal(active);
  if (total === null) {
    return null;
  }
  return (
    <Section title={tr("订阅扣款")}>
      {active.length > 0 && (
        <>
          <Note>{tr("预计每月合计 %{v}", { v: yuan(total) })}</Note>
          <ChargeList items={active} />
        </>
      )}
      {history.length > 0 && (
        <>
          {active.length > 0 && <Hairline />}
          <Note>{tr("历史扣款 · 已确认过账户变更")}</Note>
          <ChargeList items={history} />
        </>
      )}
      <Hairline />
      <OpenSubscriptions extension={props.extension} label={tr("全部订阅")} />
    </Section>
  );
}

function SettingsCard(props: NativePageProps & { data: NativeData }) {
  return (
    <SettingsGroup title={tr("提前提醒")}>
      <LeadControl {...props} hideTitle />
      <Hairline />
      <OpenSubscriptions extension={props.extension} label={tr("全部订阅")} />
    </SettingsGroup>
  );
}

function SubscriptionDetails(props: { data: NativeData }) {
  const items = activeSubscriptions(props.data);
  const total = monthlyTotal(items);
  if (!props.data.permissions.includes("read-finance")) {
    return <Note>{tr("请在扩展设置中允许读取近期人民币交易。")}</Note>;
  }
  if (!items.length) {
    return <Note>{tr("暂无可识别的月度订阅。按近期实际扣款自动识别。")}</Note>;
  }
  return (
    <>
      <Metric
        label={tr("预计每月")}
        value={total === null ? "—" : yuan(total)}
        caption={tr("%{length} 个订阅 · 按实际扣款识别", { length: items.length })}
        scale="lead"
      />
      <Hairline />
      <View style={{ gap: 8 }}>
        <DesignText variant="headline">{tr("订阅明细")}</DesignText>
        <Note>{tr("按金额排序 · 色条表示月度金额占比")}</Note>
        <ChargeList items={items} total={total ?? undefined} showAccount />
      </View>
    </>
  );
}

export function Page(props: NativePageProps) {
  const resource = useExtensionData(props.extension, () => props.scope);
  return (
    <View style={{ gap: 20 }}>
      {resource.error() && <Note error>{resource.error()}</Note>}
      {() => {
        const data = resource.data();
        if (!data) {
          return !resource.error() && <Note>{tr("正在读取…")}</Note>;
        }
        return (
          <>
            <SubscriptionDetails data={data} />
            <Hairline />
            <LeadControl {...props} data={data} />
          </>
        );
      }}
    </View>
  );
}

export function Contribution(props: NativePageProps) {
  const resource = useExtensionData(props.extension, () => props.scope);
  return () => {
    const data = resource.data();
    if (!data) {
      return (
        props.scope.type === "settings" && (
          <Note error={!!resource.error()}>{resource.error() ?? tr("正在读取…")}</Note>
        )
      );
    }
    switch (props.scope.type) {
      case "today":
        return <TodayCard extension={props.extension} data={data} />;
      case "account":
        return <AccountCard extension={props.extension} data={data} />;
      case "settings":
        return <SettingsCard {...props} data={data} />;
      default:
        return null;
    }
  };
}
