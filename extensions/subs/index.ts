function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  // 订阅追踪: identifies equal charges 27–32 days apart in the granted local
  // CNY ledger. Account identity is exact only for a single owned posting.
  type Subscription = {
    name: string;
    minor: number;
    account: string | null;
    last: string;
    next: string;
    confirmed?: boolean;
    historical?: boolean;
  };
  type AccountChange = {
    name: string;
    minor: number;
    from: string;
    to: string;
    newId: string;
    newDay: string;
    oldLast: string;
  };
  type LeadChoice = "d1" | "d3" | "d7";

  function yuan(minor: number): string {
    const s = (minor / 100).toFixed(2),
      [i, f] = s.split(".");
    return "¥" + i.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + "." + f;
  }
  function dayNumber(day: string): number {
    return (
      Date.UTC(+day.slice(0, 4), +day.slice(5, 7) - 1, +day.slice(8, 10)) /
      86400000
    );
  }
  function nextDay(day: string): string {
    const y = +day.slice(0, 4),
      m = +day.slice(5, 7),
      d = +day.slice(8, 10);
    const length = new Date(Date.UTC(y, m + 1, 0)).getUTCDate();
    return new Date(Date.UTC(y, m, Math.min(d, length)))
      .toISOString()
      .slice(0, 10);
  }
  function hash(value: NaviExtension.Json): string {
    let h = 14695981039346656037n;
    for (const c of JSON.stringify(value))
      h = BigInt.asUintN(64, (h ^ BigInt(c.codePointAt(0)!)) * 1099511628211n);
    return h.toString(16);
  }
  function accountName(account: string | null) {
    return account ? account.slice(account.indexOf(":") + 1) : "账户未知";
  }
  function metadataKey(name: string, minor: number) {
    return "subscription-" + hash([name, minor]);
  }
  function metadata(raw: NaviExtension.Json): AccountChange | null {
    if (typeof raw !== "string") return null;
    try {
      const m = JSON.parse(raw) as Partial<AccountChange> | null;
      return m &&
        typeof m.name === "string" &&
        typeof m.minor === "number" &&
        Number.isSafeInteger(m.minor) &&
        m.minor > 0 &&
        typeof m.from === "string" &&
        typeof m.to === "string" &&
        m.from !== m.to &&
        typeof m.newId === "string" &&
        typeof m.newDay === "string" &&
        /^\d{4}-\d{2}-\d{2}$/.test(m.newDay) &&
        typeof m.oldLast === "string" &&
        /^\d{4}-\d{2}-\d{2}$/.test(m.oldLast)
        ? {
            name: m.name,
            minor: m.minor,
            from: m.from,
            to: m.to,
            newId: m.newId,
            newDay: m.newDay,
            oldLast: m.oldLast,
          }
        : null;
    } catch (_) {
      return null;
    }
  }
  function detect(transactions: readonly NaviExtension.Txn[]): Subscription[] {
    const byCharge: Record<string, NaviExtension.Txn[]> = Object.create(null);
    for (const t of transactions)
      if (t.minor < 0 && Number.isSafeInteger(t.minor) && t.payee.trim()) {
        const key = JSON.stringify([t.payee, t.minor, t.account || null]);
        (byCharge[key] = byCharge[key] || []).push(t);
      }
    const subs: Subscription[] = [];
    for (const list of Object.values(byCharge)) {
      if (list.length < 2) continue;
      list.sort((a, b) => a.day.localeCompare(b.day));
      const days = list.map((t) => dayNumber(t.day));
      if (!days.slice(1).every((d, i) => d - days[i] >= 27 && d - days[i] <= 32))
        continue;
      const t = list[list.length - 1];
      subs.push({
        name: t.payee,
        minor: -t.minor,
        account: t.account || null,
        last: t.day,
        next: nextDay(t.day),
      });
    }
    return subs.sort((a, b) => b.minor - a.minor);
  }
  function subscriptions(api: NaviExtension.API): Subscription[] {
    if (!api.can("read-finance")) return [];
    try {
      const rows = api.query.transactions();
      let subs = detect(rows);
      const seen = new Set();
      for (const t of rows) {
        if (t.minor >= 0 || !Number.isSafeInteger(t.minor)) continue;
        const key = metadataKey(t.payee, -t.minor);
        if (seen.has(key)) continue;
        seen.add(key);
        const m = metadata(api.storage.get(key));
        if (!m || m.name !== t.payee || m.minor !== -t.minor) continue;
        const matching = rows.find(
          (r) =>
            r.id === m.newId &&
            r.day === m.newDay &&
            r.payee === m.name &&
            r.minor === -m.minor &&
            r.account === m.to,
        );
        if (matching) {
          // The owner confirmed this observed move, and its exact row still
          // exists in this granted scope. Never invent an active charge after Undo.
          const current = subs.find(
            (s) => s.name === m.name && s.minor === m.minor && s.account === m.to,
          );
          subs = subs.filter(
            (s) =>
              !(
                s.name === m.name &&
                s.minor === m.minor &&
                (s.account === m.from || s.account === m.to)
              ),
          );
          subs.push({
            ...(current || {
              name: m.name,
              minor: m.minor,
              account: m.to,
              last: m.newDay,
              next: nextDay(m.newDay),
            }),
            confirmed: true,
          });
        } else if (api.scope.type === "account" && api.scope.id === m.from) {
          // This scope contains only the old account's rows. Keep their history
          // visible, without claiming the other account is active here.
          subs = subs.map((s) =>
            s.name === m.name && s.minor === m.minor && s.account === m.from
              ? { ...s, historical: true }
              : s,
          );
        }
      }
      return subs.sort((a, b) => b.minor - a.minor);
    } catch (_) {
      return [];
    }
  }
  function leadChoice(api: NaviExtension.API): LeadChoice | null {
    const stored = api.storage.get("leadDays");
    return stored === null
      ? "d3"
      : stored === "d1" || stored === "d3" || stored === "d7"
        ? stored
        : null;
  }
  function leadControl(api: NaviExtension.API): NaviExtension.View {
    const value = leadChoice(api);
    if (value === null) return { type: "text", text: "保存的提前提醒设置无效。" };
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
    return "renewal-" + s.next + "-" + hash([s.name, s.minor, s.account, s.next]);
  }
  function today(api: NaviExtension.API): NaviExtension.Output {
    const subs = subscriptions(api).filter((s) => !s.historical);
    if (!subs.length) return {};
    const total = subs.reduce((s, x) => s + x.minor, 0);
    if (!Number.isSafeInteger(total)) return {};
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
                caption: subs.length + " 个订阅 · 每月",
              },
              {
                type: "list",
                items: subs
                  .slice(0, 3)
                  .map((s) => ({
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
  function suggestions(api: NaviExtension.API): NaviExtension.Output {
    const lead = { d1: 1, d3: 3, d7: 7 }[leadChoice(api) ?? "d3"];
    const soon = subscriptions(api)
      .filter((s) => !s.historical)
      .map((s) => ({ ...s, days: dayNumber(s.next) - dayNumber(api.today) }))
      .filter((s) => s.days >= 0 && s.days <= lead)
      .sort((a, b) => a.days - b.days);
    return {
      suggestions: soon.slice(0, 12).map((s) => ({
        key: suggestionKey(s),
        title:
          s.name +
          (s.days === 0 ? " 预计今日续费" : " 预计 " + s.days + " 天后续费"),
        subtitle: yuan(s.minor) + " · " + s.next,
      })),
    };
  }
  function account(api: NaviExtension.API): NaviExtension.Output {
    const subs = subscriptions(api);
    if (!subs.length || api.scope.type !== "account" || !api.scope.id) return {};
    const active = subs.filter((s) => !s.historical),
      history = subs.filter((s) => s.historical);
    const total = active.reduce((s, x) => s + x.minor, 0);
    if (!Number.isSafeInteger(total)) return {};
    const children: NaviExtension.View[] = [];
    if (active.length)
      children.push(
        {
          type: "list",
          items: active
            .slice(0, 24)
            .map((s) => ({
              title: s.name,
              sub: "预计下次 " + s.next,
              value: yuan(s.minor),
            })),
        },
        { type: "text", text: "预计每月合计 " + yuan(total) },
      );
    if (history.length)
      children.push(
        { type: "text", text: "历史扣款 · 已确认过账户变更" },
        {
          type: "list",
          items: history
            .slice(0, 24)
            .map((s) => ({
              title: s.name,
              sub: "此前扣款",
              value: yuan(s.minor),
            })),
        },
      );
    return {
      views: [
        {
          slot: "account-details",
          view: { type: "card", title: "订阅扣款", children },
        },
      ],
    };
  }
  function settings(api: NaviExtension.API): NaviExtension.Output {
    const subs = subscriptions(api).filter((s) => !s.historical);
    const children: NaviExtension.View[] = [leadControl(api)];
    if (subs.length)
      children.push({
        type: "bars",
        items: subs
          .slice(0, 24)
          .map((s) => ({
            label: s.name,
            value: s.minor,
            max: subs[0].minor,
            display: yuan(s.minor),
          })),
      });
    children.push({ type: "text", text: "按实际扣款识别 · 仅在打开应用时提醒" });
    return {
      views: [
        { slot: "settings", view: { type: "card", title: "订阅分布", children } },
      ],
    };
  }
  function page(api: NaviExtension.API): NaviExtension.Output {
    const subs = subscriptions(api).filter((s) => !s.historical);
    const children: NaviExtension.View[] = [leadControl(api)];
    if (subs.length)
      children.push({
        type: "list",
        items: subs
          .slice(0, 24)
          .map((s) => ({
            title: s.name,
            sub: accountName(s.account) + " · 预计下次 " + s.next,
            value: yuan(s.minor),
          })),
      });
    else children.push({ type: "text", text: "暂无可识别的月度订阅" });
    return {
      views: [
        {
          slot: "extension-page",
          view: { type: "card", title: "订阅明细", children },
        },
      ],
    };
  }
  // A hook sees only the just-committed CNY rows and the bounded *prior* ledger.
  // It cannot write storage. The owner must separately confirm the proposed move.
  function importCommitted(
    input: NaviExtension.HookInput,
  ): NaviExtension.HookOutput {
    const prior = detect(input.transactions).filter((s) => s.account);
    const candidates = new Map<string, NaviExtension.HookSuggestion[]>();
    for (const row of input.rows) {
      if (
        !row.id ||
        !row.account ||
        row.minor >= 0 ||
        !Number.isSafeInteger(row.minor)
      )
        continue;
      const possible = prior.filter(
        (s) =>
          s.name === row.payee &&
          s.minor === -row.minor &&
          s.account !== row.account &&
          dayNumber(row.day) - dayNumber(s.last) >= 27 &&
          dayNumber(row.day) - dayNumber(s.last) <= 32,
      );
      if (possible.length !== 1) continue;
      const old = possible[0],
        key = metadataKey(old.name, old.minor);
      const previous = Object.prototype.hasOwnProperty.call(input.storage, key)
        ? input.storage[key]
        : null;
      const priorMeta = metadata(previous);
      if (
        previous !== null &&
        (typeof previous !== "string" ||
          !priorMeta ||
          priorMeta.to !== old.account)
      )
        continue;
      if (priorMeta && priorMeta.to === row.account) continue;
      const value = JSON.stringify({
        name: old.name,
        minor: old.minor,
        from: old.account,
        to: row.account,
        oldLast: old.last,
        newDay: row.day,
        newId: row.id,
      });
      if (value.length > 1024) continue;
      const proposal: NaviExtension.HookSuggestion = {
        key:
          "account-change-" +
          hash([old.name, old.minor, old.account, row.account, row.id]),
        title: old.name + " 换了扣款账户？",
        subtitle:
          "账单使用「" +
          accountName(row.account) +
          "」，之前连续扣款在「" +
          accountName(old.account) +
          "」",
        patch: [{ key, expected: previous, value }],
      };
      if (proposal.title.length > 160 || proposal.subtitle.length > 160) continue;
      const group = candidates.get(key) || [];
      group.push(proposal);
      candidates.set(key, group);
    }
    return {
      suggestions: Array.from(candidates.values())
        .filter((group) => group.length === 1)
        .map((group) => group[0])
        .slice(0, 12),
    };
  }

  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "today-cards": return today(request.api);
        case "today-suggestions": return suggestions(request.api);
        case "account-details": return account(request.api);
        case "settings": return settings(request.api);
        case "extension-page": return page(request.api);
      }
      break;
    case "import-committed": return importCommitted(request.input);
  }
  throw new Error("Unsupported invocation");
}
