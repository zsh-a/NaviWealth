import { NativePages } from "naviwealth/native";
import { minorParts } from "naviwealth-sdk/assets/money";
import {
  type NativeData,
  type NativePageProps,
  setPreference,
  useExtensionData,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, Note, palette, Row, Section, textStyle } from "naviwealth-sdk/ui";
import { locale, signal, Text, View } from "nsh";
import { accountName, dayNumber, hash, type Subscription, subscriptions } from "./model";

export { importCommitted as onImportCommitted } from "./import-hook";

const leadOptions = [
  { value: "d1", label: "1 天", days: 1 },
  { value: "d3", label: "3 天", days: 3 },
  { value: "d7", label: "7 天", days: 7 },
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

function activeSubscriptions(data: NativeData) {
  return subscriptions(data).filter((item) => !item.historical);
}

function monthlyTotal(items: readonly Subscription[]) {
  const total = items.reduce((sum, item) => sum + item.minor, 0);
  return Number.isSafeInteger(total) ? total : null;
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
    : [{ id: "monthly", label: "订阅每月合计", value: total, unit: "cny_minor" }];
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
        item.days === 0 ? `${item.name} 预计今日续费` : `${item.name} 预计 ${item.days} 天后续费`,
      subtitle: `${yuan(item.minor)} · ${item.next}`,
    }));
}

function ChargeRow(props: { item: Subscription; subtitle?: string }) {
  const p = palette();
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: 12, minHeight: 44 }}>
      <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
        <Text style={{ ...textStyle("headline"), color: p().ink }}>{props.item.name}</Text>
        {props.subtitle && <Note>{props.subtitle}</Note>}
      </View>
      <Text style={{ ...textStyle("headline"), fontVariant: ["tabular-nums"], color: p().ink }}>
        {yuan(props.item.minor)}
      </Text>
    </View>
  );
}

function LeadControl(props: NativePageProps & { data: NativeData }) {
  const p = palette();
  const pending = signal(false);
  const error = signal<string | null>(null);
  const choice = () => leadChoice(props.data.storage);

  function choose(value: LeadChoice) {
    const current = props.data.storage.leadDays ?? null;
    pending.set(true);
    error.set(null);
    void setPreference(props.extension, props.scope, "leadDays", value, current)
      .catch((problem: unknown) => error.set(String(problem)))
      .finally(() => pending.set(false));
  }

  return (
    <View testID="extension-control-leadDays" style={{ gap: 8 }}>
      {choice() === null ? (
        <Note error>保存的提前提醒设置无效。</Note>
      ) : (
        <>
          <Text style={{ ...textStyle("headline"), color: p().ink }}>提前提醒</Text>
          <Row>
            {leadOptions.map((option) => (
              <Action
                label={option.label}
                accessibilityLabel={`提前提醒: ${option.label}`}
                selected={choice() === option.value}
                disabled={pending() || props.active === false || choice() === option.value}
                run={() => choose(option.value)}
              />
            ))}
          </Row>
        </>
      )}
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function ContributionFooter(props: { extension: string }) {
  const error = signal<string | null>(null);
  return (
    <View style={{ gap: 4 }}>
      <Action
        label={locale().startsWith("zh") ? "打开扩展页面" : "Open extension page"}
        run={() => {
          error.set(null);
          void NativePages.openExtension(props.extension).catch((problem: unknown) =>
            error.set(String(problem)),
          );
        }}
      />
      <Note>由扩展「订阅追踪」提供</Note>
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}

function TodayCard(props: { extension: string; data: NativeData }) {
  const p = palette();
  const items = activeSubscriptions(props.data);
  const total = monthlyTotal(items);
  if (!items.length || total === null) {
    return null;
  }
  return (
    <Section glass title="订阅">
      <Text style={{ ...textStyle("lead"), fontVariant: ["tabular-nums"], color: p().ink }}>
        {yuan(total)}
      </Text>
      <Note>{`${items.length} 个订阅 · 每月`}</Note>
      {items.slice(0, 3).map((item) => (
        <ChargeRow item={item} subtitle={item.confirmed ? accountName(item.account) : undefined} />
      ))}
      <ContributionFooter extension={props.extension} />
    </Section>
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
    <Section glass title="订阅扣款">
      {active.slice(0, 24).map((item) => (
        <ChargeRow item={item} subtitle={`预计下次 ${item.next}`} />
      ))}
      {active.length > 0 && <Note>{`预计每月合计 ${yuan(total)}`}</Note>}
      {history.length > 0 && (
        <>
          <Note>历史扣款 · 已确认过账户变更</Note>
          {history.slice(0, 24).map((item) => (
            <ChargeRow item={item} subtitle="此前扣款" />
          ))}
        </>
      )}
      <ContributionFooter extension={props.extension} />
    </Section>
  );
}

function Distribution(props: { items: Subscription[] }) {
  const p = palette();
  const max = props.items[0]?.minor;
  if (!max) {
    return null;
  }
  return (
    <View style={{ gap: 12 }}>
      {props.items.slice(0, 24).map((item) => (
        <View style={{ gap: 5 }}>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
            <Text style={{ flex: 1, minWidth: 0, ...textStyle("callout"), color: p().muted }}>
              {item.name}
            </Text>
            <Text
              style={{ ...textStyle("callout"), fontVariant: ["tabular-nums"], color: p().ink }}
            >
              {yuan(item.minor)}
            </Text>
          </View>
          <View
            style={{ height: 6, borderRadius: 3, backgroundColor: p().well, overflow: "hidden" }}
          >
            <View
              style={{
                height: 6,
                width: `${(item.minor / max) * 100}%`,
                backgroundColor: p().accentInk,
                borderRadius: 3,
              }}
            />
          </View>
        </View>
      ))}
    </View>
  );
}

function SettingsCard(props: NativePageProps & { data: NativeData }) {
  return (
    <Section glass title="订阅分布">
      <LeadControl {...props} />
      <Distribution items={activeSubscriptions(props.data)} />
      <Note>按实际扣款识别 · 仅在打开应用时提醒</Note>
      <ContributionFooter extension={props.extension} />
    </Section>
  );
}

export function Page(props: NativePageProps) {
  const resource = useExtensionData(props.extension, () => props.scope);
  return (
    <Section glass title="订阅明细">
      {resource.error() && <Note error>{resource.error()}</Note>}
      {() => {
        const data = resource.data();
        if (!data) {
          return !resource.error() && <Note>正在读取…</Note>;
        }
        const items = activeSubscriptions(data);
        return (
          <>
            <LeadControl {...props} data={data} />
            {items.length > 0 ? (
              items
                .slice(0, 24)
                .map((item) => (
                  <ChargeRow
                    item={item}
                    subtitle={`${accountName(item.account)} · 预计下次 ${item.next}`}
                  />
                ))
            ) : (
              <Note>暂无可识别的月度订阅</Note>
            )}
          </>
        );
      }}
    </Section>
  );
}

export function Contribution(props: NativePageProps) {
  const resource = useExtensionData(props.extension, () => props.scope);
  return () => {
    const data = resource.data();
    if (!data) {
      return (
        props.scope.type === "settings" && (
          <Note error={!!resource.error()}>{resource.error() ?? "正在读取…"}</Note>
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
