function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const api = request.api;
  const slot = request.slot;
  const event = api.event;
  type Account = NaviExtension.PortfolioAccount;
  type Holding = NaviExtension.PortfolioHolding;
  type Portfolio = NaviExtension.PortfolioSummary;
  type History = NaviExtension.PortfolioHistory;
  type Period = "week" | "month" | "quarter";
  const PAGE_SIZE = 8;
  const HISTORY_PAGE_SIZE = 14;
  const tools: readonly NaviExtension.AssetTool[] = [
    "statement-import", "archived-accounts", "closed-holdings", "prices-and-rates", "asset-history", "asset-snapshots",
  ];

  // All displayed financial amounts retain their exact minor-unit strings.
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

  function source(value: string | null): string {
    if (!value) return "";
    const chars = Array.from(value);
    return ` · ${chars.length > 30 ? chars.slice(0, 30).join("") + "…" : value}`;
  }

  function fxLine(row: { currency: string; fx_day: string | null; fx_source: string | null }): string {
    if (row.currency === "CNY") return "";
    return row.fx_day ? ` · 汇率 ${row.fx_day}${source(row.fx_source)}` : " · 缺少汇率";
  }

  function ToolButton({ tool, label }: { tool: NaviExtension.AssetTool; label: string }): JSX.Element {
    return <button label={label} action={`tool-${tool}`} payload={{ tool }} />;
  }

  function PortfolioTotals({ data }: { data: Portfolio }): JSX.Element {
    const partial = data.missing_currencies.length > 0;
    return <card title={partial ? "可折算净资产" : "净资产"}>
      <metric value={assetMoney(data.net_minor, data.currency)} caption={data.day} />
      <list items={[
        { title: "资产合计", value: assetMoney(data.assets_minor, data.currency) },
        { title: "负债合计", value: assetMoney(data.debt_minor, data.currency) },
      ]} />
      {partial && <text text={`缺少 ${data.missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。`} />}
      <text text="没有报价的持仓按成本估值，明细标明估值依据。" />
      <button label="查看资产估算历史" action="open-history" />
    </card>;
  }

  function Pager({ page, kind }: { page: NaviExtension.Page<Account | Holding>; kind: "accounts" | "holdings" }): JSX.Element {
    const label = kind === "accounts" ? "账户" : "持仓";
    return <stack>
      <text text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${label}`} />
      {page.offset > 0 && <button label={`上一页${label}`} action={`${kind}-prev`} payload={{ offset: Math.max(0, page.offset - page.limit) }} />}
      {page.offset + page.items.length < page.total && <button label={`下一页${label}`} action={`${kind}-next`} payload={{ offset: page.offset + page.limit }} />}
    </stack>;
  }

  function AccountRow({ row, index }: { row: Account; index: number }): JSX.Element {
    const details = `${row.archived ? "已归档 · " : ""}${row.checked_day ? `核对 ${row.checked_day}` : "未核对"}${fxLine(row)}`;
    return <stack>
      <button label={row.name} action={`account-${index}`} payload={{ id: row.id }} />
      <list items={[{
        title: row.kind === "liability" ? "负债余额" : "资产余额",
        value: row.balance_minor === null ? "尚无确认余额" : assetMoney(row.balance_minor, row.currency),
        sub: details,
      }]} />
    </stack>;
  }

  function HoldingRow({ row, index }: { row: Holding; index: number }): JSX.Element {
    const basis = row.basis === "quote" ? `报价 ${row.quote_day}${source(row.quote_source)}` : "暂无报价";
    return <stack>
      <button label={row.name} action={`holding-${index}`} payload={{ id: row.id }} />
      <list items={[{
        title: row.basis === "quote" ? "市值" : "成本估值",
        value: assetMoney(row.value_minor, row.currency),
        sub: `数量 ${units(row.quantity_scaled)} · ${basis}${fxLine(row)}`,
      }]} />
    </stack>;
  }

  function PortfolioPage({ data }: { data: Portfolio }): JSX.Element {
    return <stack>
      <PortfolioTotals data={data} />
      <card title="账户">
        {data.accounts.total === 0 ? <text text="暂无账户。" /> : [
          data.accounts.items.map((row, i) => <AccountRow row={row} index={i} />),
          <Pager page={data.accounts} kind="accounts" />,
        ]}
      </card>
      <card title="持仓">
        {data.holdings.total === 0 ? <text text="暂无持仓。" /> : [
          data.holdings.items.map((row, i) => <HoldingRow row={row} index={i} />),
          <Pager page={data.holdings} kind="holdings" />,
        ]}
      </card>
      <card title="资产维护">
        <ToolButton tool="statement-import" label="导入账单" />
        <ToolButton tool="archived-accounts" label={`已归档账户（${data.archived_account_count}）`} />
        <ToolButton tool="closed-holdings" label={`清仓记录（${data.closed_holding_count}）`} />
        <ToolButton tool="prices-and-rates" label="价格与汇率" />
        <ToolButton tool="asset-history" label="原生资产变化" />
        <ToolButton tool="asset-snapshots" label="净值快照" />
      </card>
    </stack>;
  }

  function offset(value: NaviExtension.Json | undefined): number {
    return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
  }

  function portfolioQuery(accounts: number, holdings: number): NaviExtension.Effect {
    return { type: "query", id: "portfolio", query: {
      type: "portfolio", accounts: { offset: accounts, limit: PAGE_SIZE }, holdings: { offset: holdings, limit: PAGE_SIZE },
    } };
  }

  function payload(): Record<string, NaviExtension.Json> | null {
    if (event?.type !== "action" || event.payload === null || typeof event.payload !== "object" || Array.isArray(event.payload)) return null;
    return event.payload;
  }

  function nativeCommand(): NaviExtension.Command | null {
    if (!api.can("read-portfolio") || event?.type !== "action") return null;
    const props = payload();
    if (!props) return null;
    if (typeof props.id === "string") {
      if (/^account-\d+$/.test(event.id)) return { type: "open-account", id: props.id };
      if (/^holding-\d+$/.test(event.id)) return { type: "open-holding", id: props.id };
    }
    const tool = tools.find(candidate => candidate === props.tool);
    if (tool && event.id === `tool-${tool}`) return { type: "open-asset-tool", tool };
    return null;
  }

  function dateAt(day: string, offset: number): string {
    const date = new Date(`${day}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + offset);
    return date.toISOString().slice(0, 10);
  }

  function historyQuery(period: Period): NaviExtension.Effect {
    const days = period === "week" ? 7 : period === "quarter" ? 90 : 30;
    return { type: "query", id: "history", query: { type: "portfolio-history", from: dateAt(api.today, 1 - days), to: api.today } };
  }

  function historyStatus(point: NaviExtension.PortfolioHistoryPoint): string {
    if (point.status === "complete") return "估算";
    if (point.status === "missing-fx") return `缺少 ${point.missing_currencies.join("、")} 汇率`;
    return "无法估值";
  }

  function HistoryPage({ data, detailOffset }: { data: History; detailOffset: number }): JSX.Element {
    const complete = data.points.filter(point => point.status === "complete" && point.net_minor !== null);
    const latest = complete[complete.length - 1];
    // Only geometry may convert to numbers. An unsafe observed amount
    // suppresses the entire chart rather than looking like a missing quote.
    const chartSafe = complete.every(point => {
      const minor = Number(point.net_minor);
      return Number.isSafeInteger(minor) && Math.abs(minor / 100) <= 1_000_000_000_000;
    });
    const points = data.points.map(point => ({
      day: point.day,
      value: point.status === "complete" && point.net_minor !== null ? Number(point.net_minor) / 100 : null,
    }));
    const detail = [...data.points].reverse().slice(detailOffset, detailOffset + HISTORY_PAGE_SIZE);
    const missing = [...new Set(data.points.flatMap(point => point.missing_currencies))];
    const missingCount = data.points.filter(point => point.status === "missing-fx").length;
    const unavailableCount = data.points.filter(point => point.status === "unavailable").length;
    return <stack>
      <card title="资产估算历史">
        <text text={`${data.from} — ${data.to}`} />
        <button label="近 7 天" action="history-week" />
        <button label="近 30 天" action="history-month" />
        <button label="近 90 天" action="history-quarter" />
        {latest && latest.net_minor !== null ? <metric value={assetMoney(latest.net_minor, data.currency)} caption={`最近完整估值 · ${latest.day}`} /> : <text text="所选区间没有可用的完整估值。" />}
        {latest && chartSafe && points.length >= 2 ? <sparkline label="估算净资产" unit="CNY" points={points} /> : latest && !chartSafe ? <text text="金额超出图表安全精度，以下保留精确金额。" /> : null}
        {missing.length > 0 && <text text={`部分日期缺少 ${missing.join("、")} 汇率。`} />}
        {(missingCount > 0 || unavailableCount > 0) && <text text={`${missingCount} 日缺少汇率 · ${unavailableCount} 日无法估值。`} />}
        <text text="缺少汇率或无法估值的日期留空，不填零。依据账本、已有日期报价及汇率估算；无报价持仓按成本，不是已保存的净值快照。" />
      </card>
      <card title="每日估值">
        <list items={detail.map(point => ({
          title: point.day,
          sub: historyStatus(point),
          value: point.net_minor === null ? "—" : assetMoney(point.net_minor, data.currency),
        }))} />
        <text text={`第 ${detailOffset + 1}–${detailOffset + detail.length} 日 / 共 ${data.points.length} 日`} />
        {detailOffset > 0 && <button label="较新估值" action="history-newer" payload={{ offset: Math.max(0, detailOffset - HISTORY_PAGE_SIZE) }} />}
        {detailOffset + detail.length < data.points.length && <button label="较早估值" action="history-older" payload={{ offset: detailOffset + HISTORY_PAGE_SIZE }} />}
      </card>
      {api.can("read-portfolio") && <card title="净值快照与明细">
        <ToolButton tool="asset-history" label="原生资产变化" />
        <ToolButton tool="asset-snapshots" label="净值快照" />
      </card>}
    </stack>;
  }

  const command = nativeCommand();
  if (command) return { effect: { type: "command", command } };

  if (api.scope.type === "feature") {
    if (api.scope.route !== "history") throw new Error("Unsupported feature route");
    if (!api.can("read-portfolio-history")) return { views: [{ slot, view: <text text="允许读取资产估算历史后，即可查看日期估值。权限可在扩展详情中更改。" /> }] };
    let period: Period = api.state["history-period"] === "week" ? "week" : api.state["history-period"] === "quarter" ? "quarter" : "month";
    if (event?.type === "action") {
      if (event.id === "history-week" || event.id === "history-month" || event.id === "history-quarter") {
        period = event.id === "history-week" ? "week" : event.id === "history-quarter" ? "quarter" : "month";
        return { effect: historyQuery(period), state: { ...api.state, "history-period": period, "history-offset": 0 } };
      }
      if (event.id === "history-newer" || event.id === "history-older") {
        return { effect: historyQuery(period), state: { ...api.state, "history-offset": offset(payload()?.offset) } };
      }
    }
    if (event?.type === "query-result" && event.query === "portfolio-history" && event.id === "history") {
      const data = event.value as History;
      const detailOffset = Math.min(offset(api.state["history-offset"]), Math.max(0, Math.floor((data.points.length - 1) / HISTORY_PAGE_SIZE) * HISTORY_PAGE_SIZE));
      return { views: [{ slot, view: <HistoryPage data={data} detailOffset={detailOffset} /> }] };
    }
    return { effect: historyQuery(period) };
  }

  if (event?.type === "action" && event.id === "open-history") {
    return { effect: { type: "command", command: { type: "open-page", route: "history", params: {} } } };
  }
  if (!api.can("read-portfolio")) {
    return { views: [{ slot, view: <stack>
      <text text="允许读取资产概览后，即可查看账本的净资产、账户与持仓。权限可在扩展详情中更改。" />
      <button label="查看资产估算历史" action="open-history" />
    </stack> }] };
  }
  const accountOffset = offset(api.state["account-offset"]);
  const holdingOffset = offset(api.state["holding-offset"]);
  if (event?.type === "action") {
    if (event.id === "accounts-prev" || event.id === "accounts-next") {
      const next = offset(payload()?.offset);
      return { effect: portfolioQuery(next, holdingOffset), state: { ...api.state, "account-offset": next } };
    }
    if (event.id === "holdings-prev" || event.id === "holdings-next") {
      const next = offset(payload()?.offset);
      return { effect: portfolioQuery(accountOffset, next), state: { ...api.state, "holding-offset": next } };
    }
  }
  if (event?.type === "query-result" && event.query === "portfolio" && event.id === "portfolio") {
    const data = event.value as Portfolio;
    const validOffset = (page: NaviExtension.Page<Account | Holding>) => Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
    const accounts = validOffset(data.accounts);
    const holdings = validOffset(data.holdings);
    if (accounts !== data.accounts.offset || holdings !== data.holdings.offset) {
      return { effect: portfolioQuery(accounts, holdings), state: { ...api.state, "account-offset": accounts, "holding-offset": holdings } };
    }
    return { views: [{ slot, view: <PortfolioPage data={data} /> }] };
  }
  return { effect: portfolioQuery(accountOffset, holdingOffset) };
}
