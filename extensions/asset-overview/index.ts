function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  // The Rust portfolio service owns conversion, valuation and totals. This
  // extension formats the exact supplied strings and never saves portfolio data.
  function assetMoney(minor: string, currency: string): string {
    const negative = minor.startsWith("-");
    const digits = (negative ? minor.slice(1) : minor).padStart(3, "0");
    const major = digits.slice(0, -2).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return `${currency} ${negative ? "−" : ""}${major}.${digits.slice(-2)}`;
  }

  function units(scaled: string): string {
    const negative = scaled.startsWith("-");
    const digits = (negative ? scaled.slice(1) : scaled).padStart(7, "0");
    const fraction = digits.slice(-6).replace(/0+$/, "");
    return `${negative ? "−" : ""}${digits.slice(0, -6)}${fraction ? `.${fraction}` : ""}`;
  }

  function portfolioTotals(data: NaviExtension.PortfolioSummary): NaviExtension.View {
    const partial = data.missing_currencies.length > 0;
    const children: NaviExtension.View[] = [
      { type: "metric", value: assetMoney(data.net_minor, data.currency), caption: data.day },
      { type: "list", items: [
        { title: "资产合计", value: assetMoney(data.assets_minor, data.currency) },
        { title: "负债合计", value: assetMoney(data.debt_minor, data.currency) },
      ] },
    ];
    if (partial) {
      children.push({ type: "text", text: `缺少 ${data.missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。` });
    }
    children.push({ type: "text", text: "没有报价的持仓按成本估值，明细标明估值依据。" });
    return { type: "card", title: partial ? "可折算净资产" : "净资产", children };
  }

  function portfolioAccounts(data: NaviExtension.PortfolioSummary): NaviExtension.View {
    const shown = data.accounts.slice(0, 8);
    const children: NaviExtension.View[] = shown.map((row, i) => ({
      type: "stack", children: [
        { type: "button", label: row.name, action: `account-${i}`, payload: { id: row.id } },
        { type: "list", items: [{ title: row.kind === "liability" ? "负债余额" : "资产余额", value: assetMoney(row.balance_minor, row.currency) }] },
      ],
    }));
    if (data.account_count === 0) children.push({ type: "text", text: "暂无账户。" });
    else if (data.account_count > shown.length) children.push({ type: "text", text: `仅展示 ${data.account_count} 个账户中的前 ${shown.length} 个；总额涵盖全部可折算账户。` });
    return { type: "card", title: "账户", children };
  }

  function portfolioHoldings(data: NaviExtension.PortfolioSummary): NaviExtension.View {
    const shown = data.holdings.slice(0, 8);
    const children: NaviExtension.View[] = shown.map((row, i) => ({
      type: "stack", children: [
        { type: "button", label: row.name, action: `holding-${i}`, payload: { id: row.id } },
        { type: "list", items: [{
          title: row.basis === "quote" ? "市值" : "成本估值",
          sub: row.basis === "quote" ? `数量 ${units(row.quantity_scaled)} · 报价 ${row.quote_day}` : `数量 ${units(row.quantity_scaled)} · 暂无报价`,
          value: assetMoney(row.value_minor, row.currency),
        }] },
      ],
    }));
    if (data.holding_count === 0) children.push({ type: "text", text: "暂无持仓。" });
    else if (data.holding_count > shown.length) children.push({ type: "text", text: `仅展示 ${data.holding_count} 个持仓中的前 ${shown.length} 个；总额涵盖全部可折算持仓。` });
    return { type: "card", title: "持仓", children };
  }

  function portfolioAction(event: NaviExtension.API["event"]): NaviExtension.Command | null {
    if (event?.type !== "action" || typeof event.payload !== "object" || event.payload === null || Array.isArray(event.payload)) return null;
    const id = event.payload.id;
    if (typeof id !== "string") return null;
    if (event.id.startsWith("account-")) return { type: "open-account", id };
    if (event.id.startsWith("holding-")) return { type: "open-holding", id };
    return null;
  }

  function page(api: NaviExtension.API): NaviExtension.Output {
    const slot = "extension-page";
    if (!api.can("read-portfolio")) {
      return { views: [{ slot, view: { type: "text", text: "允许读取资产概览后，即可查看账本的净资产、账户与持仓。权限可在扩展详情中更改。" } }] };
    }
    const event = api.event;
    const command = portfolioAction(event);
    if (command) return { effect: { type: "command", command } };
    if (event?.type !== "query-result" || event.query !== "portfolio" || event.id !== "portfolio") {
      return { effect: { type: "query", id: "portfolio", query: { type: "portfolio" } } };
    }
    const data = event.value as NaviExtension.PortfolioSummary;
    return { views: [{ slot, view: { type: "stack", children: [
      portfolioTotals(data), portfolioAccounts(data), portfolioHoldings(data),
    ] } }] };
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
