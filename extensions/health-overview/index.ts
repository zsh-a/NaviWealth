function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const api = request.api;
  type Period = "week" | "month";

  function dateAt(day: string, offset: number): string {
    const date = new Date(`${day}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + offset);
    return date.toISOString().slice(0, 10);
  }

  function weightInput(): string {
    const saved = api.storage.get("weight-entry");
    return typeof saved === "string" && saved.length <= 6 ? saved : "";
  }

  function proposedKg(): number | null {
    const input = weightInput().trim();
    if (!/^\d{2,3}(?:\.\d{1,2})?$/.test(input)) return null;
    const value = Number(input);
    return value >= 20 && value <= 400 ? value : null;
  }

  function weightDraft(): NaviExtension.View {
    const children: NaviExtension.View[] = [];
    if (!api.can("propose-records")) {
      children.push({ type: "text", text: "在扩展详情中允许提出记录草稿，才能在这里录入体重。" });
    } else {
      children.push({ type: "control", control: {
        key: "weight-entry", label: "实测体重（kg）", value: weightInput(),
        spec: { type: "text", max_chars: 6, allow_empty: true },
      } });
      if (proposedKg() !== null) {
        children.push({ type: "button", label: "预览体重草稿", action: "propose-weight" });
      }
      children.push({ type: "text", text: "输入本次实测值（20–400 kg）并保存输入，再预览草稿。健康记录仅在宿主确认后才会保存。" });
    }
    return { type: "card", title: "记录体重", children };
  }

  function periodView(from: string, to: string): NaviExtension.View {
    return { type: "card", title: "观察区间", children: [
      { type: "text", text: `${from} — ${to}` },
      { type: "button", label: "近 7 天", action: "week" },
      { type: "button", label: "近 30 天", action: "month" },
    ] };
  }

  function weightSeries(summary: NaviExtension.HealthSummary): NaviExtension.View {
    const rows = [...(summary.series.weight ?? [])].sort((a, b) => a.day.localeCompare(b.day));
    if (!rows.length) return { type: "card", title: "体重变化", children: [
      { type: "text", text: "所选区间没有体重记录。" },
    ] };
    const measured = new Map(rows.map(row => [row.day, row.kg]));
    // The chart's civil calendar has explicit gaps; no invented measurements.
    const points: { day: string; value: number | null }[] = [];
    for (let day = summary.from; day <= summary.to; day = dateAt(day, 1)) {
      points.push({ day, value: measured.get(day) ?? null });
    }
    const latest = rows[rows.length - 1];
    return { type: "card", title: "体重变化", children: [
      { type: "metric", value: `${latest.kg} kg`, caption: `最近实测 · ${latest.day}` },
      { type: "sparkline", label: "区间体重", unit: "kg", points },
      { type: "text", text: `共记录 ${rows.length} 天；缺测日不插值。` },
    ] };
  }

  function nutritionSeries(summary: NaviExtension.HealthSummary): NaviExtension.View {
    const rows = [...(summary.series.nutrition ?? [])].sort((a, b) => b.day.localeCompare(a.day));
    const children: NaviExtension.View[] = rows.length ? [
      { type: "list", items: rows.slice(0, 7).map(row => ({
        title: row.day,
        value: `${row.kcal.toFixed(1)} kcal`,
        sub: `记录 ${row.meals} 餐 · 蛋白质 ${row.protein_g.toFixed(1)} g`,
      })) },
      { type: "text", text: `共 ${rows.length} 个记录日${rows.length > 7 ? "，展示最近 7 天记录" : ""}；未记录日不计为零摄入。` },
    ] : [{ type: "text", text: "所选区间没有饮食记录。" }];
    return { type: "card", title: "饮食记录", children };
  }

  const event = api.event;
  if (event?.type === "action" && event.id === "propose-weight" && api.can("propose-records")) {
    const kg = proposedKg();
    if (kg !== null) return { effect: { type: "command", command: {
      type: "propose-records", records: [{ kind: "weight", day: api.today, weight_kg: kg }],
    } } };
  }
  const slot = request.slot;
  if (!api.can("read-health-series")) return { views: [{ slot, view: {
    type: "stack", children: [
      { type: "text", text: "允许读取健康汇总后，可查看体重和饮食观察。权限可在扩展详情中更改。" },
      weightDraft(),
    ],
  } }] };
  if (event?.type === "query-result" && event.query === "health" && (event.id === "week" || event.id === "month")) {
    const summary = event.value as unknown as NaviExtension.HealthSummary;
    return { views: [{ slot, view: { type: "stack", children: [
      periodView(summary.from, summary.to), weightSeries(summary), nutritionSeries(summary), weightDraft(),
    ] } }] };
  }
  const selected = event?.type === "action" && (event.id === "week" || event.id === "month") ? event.id : null;
  const period: Period = selected ?? (api.storage.get("period") === "month" ? "month" : "week");
  const from = dateAt(api.today, period === "week" ? -6 : -29);
  const effect: NaviExtension.Effect = { type: "query", id: period, query: { type: "health", from, to: api.today } };
  if (selected === null) return { effect };
  const storage: NaviExtension.Storage = { period };
  const saved = api.storage.get("weight-entry");
  if (saved !== null) storage["weight-entry"] = saved;
  return { effect, storage };
}
