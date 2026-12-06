function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const api = request.api;
  const slot = request.slot;
  const event = api.event;
  type Period = "week" | "month";
  type HealthProps = { summary: NaviExtension.HealthSummary };

  function dateAt(day: string, offset: number): string {
    const date = new Date(`${day}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + offset);
    return date.toISOString().slice(0, 10);
  }

  function weightInput(): string {
    const value = api.state["weight-entry"];
    return typeof value === "string" && value.length <= 6 ? value : "";
  }

  function proposedKg(): number | null {
    const input = weightInput().trim();
    if (!/^\d{2,3}(?:\.\d{1,2})?$/.test(input)) return null;
    const value = Number(input);
    return value >= 20 && value <= 400 ? value : null;
  }

  function WeightDraft(): JSX.Element {
    return <card title="记录体重">
      {!api.can("propose-records") ?
        <text text="在扩展详情中允许提出记录草稿，才能在这里录入体重。" /> : [
          <control control={{
            key: "weight-entry", binding: "state", label: "实测体重（kg）", value: weightInput(),
            spec: { type: "text", max_chars: 6, allow_empty: true },
          }} />,
          proposedKg() !== null && <button label="预览体重草稿" action="propose-weight" />,
          <text text="输入本次实测值（20–400 kg）并保存输入，再预览草稿。健康记录仅在宿主确认后才会保存。" />,
        ]}
    </card>;
  }

  function PeriodView({ summary }: HealthProps): JSX.Element {
    return <card title="观察区间">
      <text text={`${summary.from} — ${summary.to}`} />
      <button label="近 7 天" action="week" />
      <button label="近 30 天" action="month" />
    </card>;
  }

  function WeightSeries({ summary }: HealthProps): JSX.Element {
    const rows = [...(summary.series.weight ?? [])].sort((a, b) => a.day.localeCompare(b.day));
    if (!rows.length) return <card title="体重变化">
      <text text="所选区间没有体重记录。" />
    </card>;
    const measured = new Map(rows.map(row => [row.day, row.kg]));
    // The chart's civil calendar has explicit gaps; no invented measurements.
    const points: { day: string; value: number | null }[] = [];
    for (let day = summary.from; day <= summary.to; day = dateAt(day, 1)) {
      points.push({ day, value: measured.get(day) ?? null });
    }
    const latest = rows[rows.length - 1];
    return <card title="体重变化">
      <metric value={`${latest.kg} kg`} caption={`最近实测 · ${latest.day}`} />
      <sparkline label="区间体重" unit="kg" points={points} />
      <text text={`共记录 ${rows.length} 天；缺测日不插值。`} />
      <button label="查看最近实测详情" action="observe-weight" payload={{ day: latest.day }} />
    </card>;
  }

  function NutritionSeries({ summary }: HealthProps): JSX.Element {
    const rows = [...(summary.series.nutrition ?? [])].sort((a, b) => b.day.localeCompare(a.day));
    return <card title="饮食记录">
      {rows.length ? [
        <list items={rows.slice(0, 7).map(row => ({
          title: row.day,
          value: `${row.kcal.toFixed(1)} kcal`,
          sub: `记录 ${row.meals} 餐 · 蛋白质 ${row.protein_g.toFixed(1)} g`,
        }))} />,
        <text text={`共 ${rows.length} 个记录日${rows.length > 7 ? "，展示最近 7 天记录" : ""}；未记录日不计为零摄入。`} />,
        <button label="查看最近饮食详情" action="observe-nutrition" payload={{ day: rows[0].day }} />,
      ] : <text text="所选区间没有饮食记录。" />}
    </card>;
  }

  function DayView({ summary }: HealthProps): JSX.Element {
    const weight = summary.series.weight?.[0];
    const nutrition = summary.series.nutrition?.[0];
    return <stack>
      <card title="当日健康记录">
        <text text={summary.from} />
        {weight ? <metric value={`${weight.kg} kg`} caption="实测体重" /> : <text text="当日没有体重记录。" />}
      </card>
      <card title="饮食记录">
        {nutrition ? <list items={[
          { title: "记录摄入", value: `${nutrition.kcal.toFixed(1)} kcal` },
          { title: "记录餐数", value: `${nutrition.meals} 餐` },
          { title: "蛋白质", value: `${nutrition.protein_g.toFixed(1)} g` },
          { title: "碳水化合物", value: `${nutrition.carbs_g.toFixed(1)} g` },
          { title: "脂肪", value: `${nutrition.fat_g.toFixed(1)} g` },
        ]} /> : <text text="当日没有饮食记录。" />}
      </card>
    </stack>;
  }

  function query(id: string, from: string, to: string): NaviExtension.Effect {
    return { type: "query", id, query: { type: "health", from, to } };
  }

  function result(id: string): NaviExtension.HealthSummary | null {
    if (event?.type !== "query-result" || event.query !== "health" || event.id !== id) return null;
    return event.value as unknown as NaviExtension.HealthSummary;
  }

  const accessMessage = "允许读取健康汇总后，可查看体重和饮食观察。权限可在扩展详情中更改。";

  // The nested feature route has its own state and data request. It never
  // depends on an observation cached by the calling page.
  if (api.scope.type === "feature") {
    if (api.scope.route !== "observation" || typeof api.scope.params.day !== "string") {
      throw new Error("Unsupported feature route");
    }
    if (!api.can("read-health-series")) return { views: [{ slot, view: <text text={accessMessage} /> }] };
    const summary = result("observation");
    if (summary) return { views: [{ slot, view: <DayView summary={summary} /> }] };
    const day = api.scope.params.day;
    return { effect: query("observation", day, day) };
  }

  if (event?.type === "action" && event.id === "propose-weight" && api.can("propose-records")) {
    const kg = proposedKg();
    if (kg !== null) return { effect: { type: "command", command: {
      type: "propose-records", records: [{ kind: "weight", day: api.today, weight_kg: kg }],
    } } };
  }
  if (!api.can("read-health-series")) return { views: [{ slot, view: <stack>
    <text text={accessMessage} />
    <WeightDraft />
  </stack> }] };

  if (event?.type === "action" && (event.id === "observe-weight" || event.id === "observe-nutrition")) {
    const payload = event.payload;
    if (payload !== null && typeof payload === "object" && !Array.isArray(payload) && typeof payload.day === "string") {
      return { effect: { type: "command", command: {
        type: "open-page", route: "observation", params: { day: payload.day },
      } } };
    }
  }
  const summary = result("week") ?? result("month");
  if (summary) return { views: [{ slot, view: <stack>
    <PeriodView summary={summary} />
    <WeightSeries summary={summary} />
    <NutritionSeries summary={summary} />
    <WeightDraft />
  </stack> }] };

  const selected = event?.type === "action" && (event.id === "week" || event.id === "month") ? event.id : null;
  const period: Period = selected ?? (api.state.period === "month" ? "month" : "week");
  const from = dateAt(api.today, period === "week" ? -6 : -29);
  const effect = query(period, from, api.today);
  if (selected === null) return { effect };
  // Stage the owner's transient selection with the query; no durable data is written.
  return { effect, state: { ...api.state, period } };
}
