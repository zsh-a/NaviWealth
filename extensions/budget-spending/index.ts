function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  // This feature requests ledger aggregates on demand. It neither reconstructs
  // account totals from a partial snapshot nor writes a budget to the ledger.
  type SpendingPeriod = "month" | "week";

  function currency(minor: string): string {
    // Keep signed integer strings exact even beyond Number.MAX_SAFE_INTEGER.
    const negative = minor.startsWith("-");
    const digits = (negative ? minor.slice(1) : minor).padStart(3, "0");
    const major = digits.slice(0, -2).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return `${negative ? "−" : ""}¥${major}.${digits.slice(-2)}`;
  }

  function requestSpending(api: NaviExtension.API, period: SpendingPeriod): NaviExtension.Effect {
    // The host supplies a civil date. UTC arithmetic here merely shifts its
    // calendar day, independent of the phone's time zone or DST.
    const day = new Date(`${api.today}T00:00:00Z`);
    day.setUTCDate(day.getUTCDate() - 6);
    const from = period === "month"
      ? `${api.today.slice(0, 7)}-01`
      : day.toISOString().slice(0, 10);
    return { type: "query", id: period, query: { type: "spending", from, to: api.today } };
  }

  function spendingReply(api: NaviExtension.API): NaviExtension.SpendingSummary | null {
    const event = api.event;
    if (event?.type !== "query-result" || event.query !== "spending" || (event.id !== "month" && event.id !== "week"))
      return null;
    // The typed host query owns this response and the sample contracts exercise
    // the same reply shape. No money is converted to a JS number.
    return event.value as NaviExtension.SpendingSummary;
  }

  function overview(data: NaviExtension.SpendingSummary): NaviExtension.View {
    return {
      type: "card",
      title: "人民币净支出",
      children: [
        { type: "metric", value: currency(data.total_minor), caption: `${data.from} — ${data.to}` },
        { type: "text", text: "已确认的人民币支出，包含退款。" },
      ],
    };
  }

  function breakdown(data: NaviExtension.SpendingSummary): NaviExtension.View {
    const children: NaviExtension.View[] = data.categories.length === 0
      ? [{ type: "text", text: "这段时间没有人民币支出记录。" }]
      : [{ type: "list", items: data.categories.slice(0, 10).map(({ name, minor }) => ({
          title: name, value: currency(minor),
        })) }];
    if (data.category_count > 10) {
      children.push({ type: "text", text: `仅显示 ${data.category_count} 个分类中金额排序前 10 项，净支出合计涵盖所有分类。` });
    }
    return { type: "card", title: "支出分类", children };
  }

  function proposedBudgetYuan(api: NaviExtension.API): number | null {
    const saved = api.storage.get("budget-yuan");
    if (saved === null) return 3000;
    return typeof saved === "number" && Number.isSafeInteger(saved)
      && saved >= 100 && saved <= 100000 && saved % 100 === 0 ? saved : null;
  }

  function budget(api: NaviExtension.API): NaviExtension.View {
    const yuan = proposedBudgetYuan(api);
    let children: NaviExtension.View[];
    if (!api.can("propose-records")) {
      children = [{ type: "text", text: "允许此扩展提出预算草稿后，可在这里设置拟议金额；权限可在扩展详情中更改。" }];
    } else if (yuan === null) {
      children = [{ type: "text", text: "保存的拟议金额无效，请检查扩展数据。" }];
    } else {
      children = [
        { type: "control", control: {
            key: "budget-yuan", label: "拟设月预算", value: yuan,
            spec: { type: "stepper", min: 100, max: 100000, step: 100, unit: "元" },
          } },
        { type: "button", label: "预览月预算草稿", action: "propose-budget" },
        { type: "text", text: "拟议金额并非当前预算，只有在宿主草稿中确认后才会生效。" },
      ];
    }
    return { type: "card", title: "预算", children };
  }

  function financeAccess(): NaviExtension.View {
    return { type: "text", text: "允许读取财务数据后，即可查看已确认账本的消费统计。" };
  }

  function page(api: NaviExtension.API): NaviExtension.Output {
    const slot = "extension-page";
    const event = api.event;
    if (event?.type === "action" && event.id === "propose-budget") {
      const yuan = proposedBudgetYuan(api);
      if (api.can("propose-records") && yuan !== null) {
        return { effect: { type: "command", command: { type: "propose-records", records: [{ kind: "budget", day: api.today, budget: { monthly: `${yuan}.00` } }] } } };
      }
    }
    if (!api.can("read-finance")) {
      return { views: [{ slot, view: { type: "stack", children: [financeAccess(), budget(api)] } }] };
    }
    const data = spendingReply(api);
    if (!data) {
      const selected = event?.type === "action" && (event.id === "week" || event.id === "month")
        ? event.id : null;
      const period = selected ?? (api.storage.get("period") === "week" ? "week" : "month");
      const effect = requestSpending(api, period);
      if (selected === null) return { effect };

      // A period tap stages just the owner's preference; the host commits it
      // only after the fresh query completes. Preserve the other private setting.
      const storage: NaviExtension.Storage = { period };
      const yuan = api.storage.get("budget-yuan");
      if (yuan !== null) storage["budget-yuan"] = yuan;
      return { effect, storage };
    }
    return {
      views: [{ slot, view: { type: "stack", children: [
        overview(data),
        { type: "button", label: "本月至今", action: "month" },
        { type: "button", label: "近 7 天", action: "week" },
        breakdown(data),
        budget(api),
      ] } }],
    };
  }

  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "extension-page": return page(request.api);
      }
      break;
  }
  throw new Error("Unsupported invocation");
}
