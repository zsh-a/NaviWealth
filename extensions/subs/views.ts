import {
  accountName,
  dayNumber,
  hash,
  type Subscription,
  type SubscriptionInputs,
  subscriptions,
} from "./model";

type LeadChoice = "d1" | "d3" | "d7";

function yuan(minor: number): string {
  const [integer, fraction] = (minor / 100).toFixed(2).split(".");
  return `¥${integer.replace(/\B(?=(\d{3})+(?!\d))/g, ",")}.${fraction}`;
}

function leadChoice(storage: NaviExtension.API["storage"]): LeadChoice | null {
  const stored = storage.get("leadDays");
  if (stored === null) {
    return "d3";
  }
  return stored === "d1" || stored === "d3" || stored === "d7" ? stored : null;
}
function leadControl(storage: NaviExtension.API["storage"]): NaviExtension.View {
  const value = leadChoice(storage);
  if (value === null) {
    return { type: "text", text: "保存的提前提醒设置无效。" };
  }
  return {
    type: "control",
    control: {
      key: "leadDays",
      label: "提前提醒",
      value,
      spec: {
        type: "chips",
        options: [
          { value: "d1", label: "1 天" },
          { value: "d3", label: "3 天" },
          { value: "d7", label: "7 天" },
        ],
      },
    },
  };
}
function suggestionKey(s: Subscription) {
  return `renewal-${s.next}-${hash([s.name, s.minor, s.account, s.next])}`;
}
export function today(api: SubscriptionInputs): NaviExtension.Output {
  const subs = subscriptions(api).filter((s) => !s.historical);
  if (!subs.length) {
    return {};
  }
  const total = subs.reduce((s, x) => s + x.minor, 0);
  if (!Number.isSafeInteger(total)) {
    return {};
  }
  return {
    views: [
      {
        slot: "today-cards",
        view: {
          type: "card",
          title: "订阅",
          children: [
            {
              type: "metric",
              value: yuan(total),
              caption: `${subs.length} 个订阅 · 每月`,
            },
            {
              type: "list",
              items: subs.slice(0, 3).map((s) => ({
                title: s.name,
                value: yuan(s.minor),
                ...(s.confirmed ? { sub: accountName(s.account) } : {}),
              })),
            },
          ],
        },
      },
    ],
    facts: api.can("publish-facts")
      ? [
          {
            id: "monthly",
            label: "订阅每月合计",
            value: total,
            unit: "cny_minor",
          },
        ]
      : [],
  };
}
export function suggestions(
  api: SubscriptionInputs & Pick<NaviExtension.API, "today">,
): NaviExtension.Output {
  const lead = { d1: 1, d3: 3, d7: 7 }[leadChoice(api.storage) ?? "d3"];
  const soon = subscriptions(api)
    .filter((s) => !s.historical)
    .map((s) => ({ ...s, days: dayNumber(s.next) - dayNumber(api.today) }))
    .filter((s) => s.days >= 0 && s.days <= lead)
    .sort((a, b) => a.days - b.days);
  return {
    suggestions: soon.slice(0, 12).map((s) => ({
      key: suggestionKey(s),
      title: s.days === 0 ? `${s.name} 预计今日续费` : `${s.name} 预计 ${s.days} 天后续费`,
      subtitle: `${yuan(s.minor)} · ${s.next}`,
    })),
  };
}
export function account(api: SubscriptionInputs): NaviExtension.Output {
  const subs = subscriptions(api);
  if (!subs.length || api.scope.type !== "account" || !api.scope.id) {
    return {};
  }
  const active = subs.filter((s) => !s.historical);
  const history = subs.filter((s) => s.historical);
  const total = active.reduce((s, x) => s + x.minor, 0);
  if (!Number.isSafeInteger(total)) {
    return {};
  }
  const children: NaviExtension.View[] = [];
  if (active.length) {
    children.push(
      {
        type: "list",
        items: active.slice(0, 24).map((s) => ({
          title: s.name,
          sub: `预计下次 ${s.next}`,
          value: yuan(s.minor),
        })),
      },
      { type: "text", text: `预计每月合计 ${yuan(total)}` },
    );
  }
  if (history.length) {
    children.push(
      { type: "text", text: "历史扣款 · 已确认过账户变更" },
      {
        type: "list",
        items: history.slice(0, 24).map((s) => ({
          title: s.name,
          sub: "此前扣款",
          value: yuan(s.minor),
        })),
      },
    );
  }
  return {
    views: [
      {
        slot: "account-details",
        view: { type: "card", title: "订阅扣款", children },
      },
    ],
  };
}
export function settings(api: SubscriptionInputs): NaviExtension.Output {
  const subs = subscriptions(api).filter((s) => !s.historical);
  const children: NaviExtension.View[] = [leadControl(api.storage)];
  if (subs.length) {
    children.push({
      type: "bars",
      items: subs.slice(0, 24).map((s) => ({
        label: s.name,
        value: s.minor,
        max: subs[0].minor,
        display: yuan(s.minor),
      })),
    });
  }
  children.push({ type: "text", text: "按实际扣款识别 · 仅在打开应用时提醒" });
  return {
    views: [{ slot: "settings", view: { type: "card", title: "订阅分布", children } }],
  };
}
export function page(api: SubscriptionInputs): NaviExtension.Output {
  const subs = subscriptions(api).filter((s) => !s.historical);
  const children: NaviExtension.View[] = [leadControl(api.storage)];
  if (subs.length) {
    children.push({
      type: "list",
      items: subs.slice(0, 24).map((s) => ({
        title: s.name,
        sub: `${accountName(s.account)} · 预计下次 ${s.next}`,
        value: yuan(s.minor),
      })),
    });
  } else {
    children.push({ type: "text", text: "暂无可识别的月度订阅" });
  }
  return {
    views: [
      {
        slot: "extension-page",
        view: { type: "card", title: "订阅明细", children },
      },
    ],
  };
}
