// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import {
  ACTION_LABELS,
  draftStatus,
  eventValue,
  KIND_LABELS,
  mealSlot,
  originLabel,
  postingItem,
  recordTitle,
  recordWhen,
  shortened,
} from "./records";

function Origin({ source }: { source: NaviExtension.RecordOrigin }): JSX.Element {
  const hasDetail =
    source.kind === "statement" ||
    source.kind === "investment" ||
    source.kind === "recognition" ||
    source.kind === "extension";
  const hasVersion = source.kind === "recognition" || source.kind === "extension";
  return (
    <section title="来源">
      <list
        items={[
          { title: "类型", value: originLabel(source) },
          ...(hasDetail
            ? [
                {
                  title: "详情",
                  value: source.detail === null ? "未记录" : shortened(source.detail, 160),
                },
              ]
            : []),
          ...(hasVersion
            ? [
                {
                  title: "版本",
                  value: source.version === null ? "未记录" : shortened(source.version, 160),
                },
              ]
            : []),
        ]}
      />
    </section>
  );
}

function GarminMeasurements({ summary }: { summary: NaviExtension.GarminDayInput }): JSX.Element {
  const rows: { title: string; value: string }[] = [];
  if (summary.sleep_seconds !== undefined) {
    rows.push({ title: "睡眠", value: `${summary.sleep_seconds} 秒` });
  }
  if (summary.sleep_score !== undefined) {
    rows.push({ title: "睡眠评分", value: String(summary.sleep_score) });
  }
  if (summary.resting_hr !== undefined) {
    rows.push({ title: "静息心率", value: `${summary.resting_hr} bpm` });
  }
  if (summary.hrv_ms !== undefined) {
    rows.push({ title: "心率变异性", value: `${summary.hrv_ms} ms` });
  }
  if (summary.body_battery_high !== undefined) {
    rows.push({ title: "最高身体能量", value: String(summary.body_battery_high) });
  }
  if (summary.steps !== undefined) {
    rows.push({ title: "步数", value: `${summary.steps} 步` });
  }
  if (summary.stress_avg !== undefined) {
    rows.push({ title: "平均压力", value: String(summary.stress_avg) });
  }
  if (summary.burned_kcal !== undefined) {
    rows.push({ title: "总消耗", value: `${summary.burned_kcal} kcal` });
  }
  return (
    <section title="Garmin 测量">
      {rows.length ? <list items={rows} /> : <text text="当日没有可显示的测量。" />}
      <text text="仅显示实际记录的测量；未记录的指标不填零。" />
    </section>
  );
}

function Summary({ summary }: { summary: NaviExtension.RecordSummary }): JSX.Element {
  switch (summary.type) {
    case "transaction":
      return (
        <stack>
          <section title="本人账户分录">
            <text text={`共 ${summary.posting_count} 条账户分录 · 保留账本符号及原币金额`} />
            {summary.postings.length > 0 ? (
              <list items={summary.postings.map(postingItem)} />
            ) : (
              <text text="没有可显示的本人账户分录。" />
            )}
            {summary.posting_count > summary.postings.length && (
              <text
                text={`显示 ${summary.postings.length}/${summary.posting_count} 条账户分录；更多详见原生记录。`}
              />
            )}
          </section>
          <Origin source={summary.source} />
        </stack>
      );
    case "meal":
      return (
        <stack>
          <section title="饮食记录">
            <list
              items={[
                { title: "餐次", value: mealSlot(summary.slot) },
                { title: "记录摄入", value: `${summary.kcal.toFixed(1)} kcal` },
                { title: "食物", value: `${summary.food_count} 项` },
              ]}
            />
          </section>
          <Origin source={summary.source} />
        </stack>
      );
    case "weight":
      return (
        <section title="体重">
          <figure scale="lead" label="记录体重" value={`${summary.kg} kg`} />
        </section>
      );
    case "garmin":
      return <GarminMeasurements summary={summary.summary} />;
    case "event":
      return (
        <section title="事件">
          <list
            items={[
              { title: "类型", value: shortened(summary.kind.name, 160) },
              { title: "记录值", value: shortened(eventValue(summary), 160) },
              { title: "扩展", value: shortened(summary.owner, 160) },
            ]}
          />
        </section>
      );
    case "draft":
      return (
        <section title="待审核草稿">
          <list
            items={[
              { title: "状态", value: draftStatus(summary.status) },
              { title: "拟议记录", value: `${summary.record_count} 条` },
            ]}
          />
          <text text="草稿尚未确认，审核进入原生流程。" />
        </section>
      );
  }
}

export function RecordDetail({ row }: { row: NaviExtension.RecordRow }): JSX.Element {
  return (
    <stack>
      <section title={shortened(recordTitle(row), 160)}>
        <text text={`${KIND_LABELS[row.record.kind]} · ${recordWhen(row)}`} />
      </section>
      <Summary summary={row.summary} />
      <section title="记录操作">
        {row.actions.length ? (
          row.actions.map((action) => (
            <action-button
              variant={action === "open" ? "primary" : "ghost"}
              label={ACTION_LABELS[action]}
              action={`record-${action}`}
              payload={{ record: row.record, action }}
            />
          ))
        ) : (
          <text text="此记录仅供查看。" />
        )}
        {row.actions.some((action) => action !== "open") && (
          <text text="编辑、删除和草稿审核由原生确认流程处理。" />
        )}
      </section>
    </stack>
  );
}
