import { shiftDay } from "../../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

type HealthProps = { summary: NaviExtension.HealthSummary };
export type WeightForm = { allowed: boolean; input: string; kg: number | null };

const ACCESS_MESSAGE = "允许读取健康汇总后，可查看体重和饮食观察。权限可在扩展详情中更改。";

function WeightDraft({ allowed, input, kg }: WeightForm): JSX.Element {
  return (
    <card title="记录体重">
      {!allowed ? (
        <text text="在扩展详情中允许提出记录草稿，才能在这里录入体重。" />
      ) : (
        [
          <control
            control={{
              key: "weight-entry",
              binding: "state",
              label: "实测体重（kg）",
              value: input,
              spec: { type: "text", max_chars: 6, allow_empty: true },
            }}
          />,
          kg !== null && <button label="预览体重草稿" action="propose-weight" />,
          <text text="输入本次实测值（20–400 kg）并保存输入，再预览草稿。健康记录仅在宿主确认后才会保存。" />,
        ]
      )}
    </card>
  );
}

function PeriodView({ summary }: HealthProps): JSX.Element {
  return (
    <card title="观察区间">
      <text text={`${summary.from} — ${summary.to}`} />
      <button label="近 7 天" action="week" />
      <button label="近 30 天" action="month" />
    </card>
  );
}

function WeightSeries({ summary }: HealthProps): JSX.Element {
  const rows = [...(summary.series.weight ?? [])].sort((a, b) => a.day.localeCompare(b.day));
  if (!rows.length) {
    return (
      <card title="体重变化">
        <text text="所选区间没有体重记录。" />
      </card>
    );
  }
  const measured = new Map(rows.map((row) => [row.day, row.kg]));
  // The chart's civil calendar has explicit gaps; no invented measurements.
  const points: { day: string; value: number | null }[] = [];
  for (let day = summary.from; day <= summary.to; day = shiftDay(day, 1)) {
    points.push({ day, value: measured.get(day) ?? null });
  }
  const latest = rows[rows.length - 1];
  return (
    <card title="体重变化">
      <metric value={`${latest.kg} kg`} caption={`最近实测 · ${latest.day}`} />
      <sparkline label="区间体重" unit="kg" points={points} />
      <text text={`共记录 ${rows.length} 天；缺测日不插值。`} />
      <button label="查看最近实测详情" action="observe-weight" payload={{ day: latest.day }} />
    </card>
  );
}

function NutritionSeries({ summary }: HealthProps): JSX.Element {
  const rows = [...(summary.series.nutrition ?? [])].sort((a, b) => b.day.localeCompare(a.day));
  return (
    <card title="饮食记录">
      {rows.length ? (
        [
          <list
            items={rows.slice(0, 7).map((row) => ({
              title: row.day,
              value: `${row.kcal.toFixed(1)} kcal`,
              sub: `记录 ${row.meals} 餐 · 蛋白质 ${row.protein_g.toFixed(1)} g`,
            }))}
          />,
          <text
            text={`共 ${rows.length} 个记录日${rows.length > 7 ? "，展示最近 7 天记录" : ""}；未记录日不计为零摄入。`}
          />,
          <button
            label="查看最近饮食详情"
            action="observe-nutrition"
            payload={{ day: rows[0].day }}
          />,
        ]
      ) : (
        <text text="所选区间没有饮食记录。" />
      )}
    </card>
  );
}

export function DayView({ summary }: HealthProps): JSX.Element {
  const weight = summary.series.weight?.[0];
  const nutrition = summary.series.nutrition?.[0];
  return (
    <stack>
      <card title="当日健康记录">
        <text text={summary.from} />
        {weight ? (
          <metric value={`${weight.kg} kg`} caption="实测体重" />
        ) : (
          <text text="当日没有体重记录。" />
        )}
      </card>
      <card title="饮食记录">
        {nutrition ? (
          <list
            items={[
              { title: "记录摄入", value: `${nutrition.kcal.toFixed(1)} kcal` },
              { title: "记录餐数", value: `${nutrition.meals} 餐` },
              { title: "蛋白质", value: `${nutrition.protein_g.toFixed(1)} g` },
              { title: "碳水化合物", value: `${nutrition.carbs_g.toFixed(1)} g` },
              { title: "脂肪", value: `${nutrition.fat_g.toFixed(1)} g` },
            ]}
          />
        ) : (
          <text text="当日没有饮食记录。" />
        )}
      </card>
    </stack>
  );
}

export function HealthDenied(): JSX.Element {
  return <text text={ACCESS_MESSAGE} />;
}

export function OverviewDenied({ weight }: { weight: WeightForm }): JSX.Element {
  return (
    <stack>
      <text text={ACCESS_MESSAGE} />
      <WeightDraft {...weight} />
    </stack>
  );
}

export function Overview({ summary, weight }: HealthProps & { weight: WeightForm }): JSX.Element {
  return (
    <stack>
      <PeriodView summary={summary} />
      <WeightSeries summary={summary} />
      <NutritionSeries summary={summary} />
      <WeightDraft {...weight} />
    </stack>
  );
}
