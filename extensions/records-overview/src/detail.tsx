import { RecordPhoto } from "naviwealth/native";
import { fontScale, View } from "nsh";
import { amount, kindNames, recordValue } from "../../native-sdk/format";
import { type PageScope, useQuery } from "../../native-sdk/runtime";
import {
  Action,
  DesignText,
  Hairline,
  Metric,
  Note,
  ResourceState,
  Section,
  Surface,
} from "../../native-sdk/ui";
import { recordSubtitle, sourceName } from "./presentation";
import { ID } from "./queries";

const actions: Record<NaviExtension.RecordAction, string> = {
  open: "打开原生记录",
  edit: "编辑记录",
  delete: "删除记录",
  review: "继续审核草稿",
};
export function Detail(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const record =
    props.scope.type === "feature" ? (props.scope.params as NaviExtension.RecordRef) : null;
  const resource = useQuery<NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    () => (record ? { type: "record", record } : null),
    props.active,
  );
  return (
    <View style={{ gap: 16 }}>
      <ResourceState resource={resource} />
      {() => {
        const r = resource.data();
        if (!r) {
          return null;
        }
        const s = r.summary;
        return (
          <>
            <View style={{ gap: 7 }}>
              <DesignText variant="title">{r.title || kindNames[r.record.kind]}</DesignText>
              <Metric value={recordValue(r)} scale="lead" />
              <Note>
                {r.record.day} · {r.time?.slice(0, 5) ?? "时间未记录"} · {kindNames[r.record.kind]}
              </Note>
            </View>
            {s.type === "transaction" && (
              <Surface padding={16} gap={9}>
                <DesignText variant="headline">本人账户分录</DesignText>
                {s.postings.map((p, i) => (
                  <>
                    {i > 0 && <Hairline />}
                    <View
                      style={{
                        flexDirection: fontScale() > 1.2 ? "column" : "row",
                        justifyContent: "space-between",
                        gap: 8,
                        flexWrap: "wrap",
                      }}
                    >
                      <View style={{ flexShrink: 1, minWidth: 0 }}>
                        <Note>{p.account}</Note>
                      </View>
                      <DesignText variant="body">{amount(p.minor, p.currency)}</DesignText>
                    </View>
                  </>
                ))}
                {s.posting_count > s.postings.length && (
                  <Note>共 {s.posting_count} 条分录，完整账本请打开原生记录。</Note>
                )}
              </Surface>
            )}
            {s.type === "meal" && (
              <Surface padding={16} gap={8}>
                {s.has_photo && (
                  <RecordPhoto
                    extension={ID}
                    scope={JSON.stringify(props.scope)}
                    record={JSON.stringify(r.record)}
                    height={160}
                  />
                )}
                <DesignText variant="headline">饮食记录</DesignText>
                <Note>{recordSubtitle(r)}</Note>
              </Surface>
            )}
            {(s.type === "transaction" || s.type === "meal") && (
              <Section title="来源">
                <DesignText variant="callout">{sourceName(s.source)}</DesignText>
                {s.source.detail && s.source.detail !== sourceName(s.source) && (
                  <Note>{s.source.detail}</Note>
                )}
                {s.source.version && <Note>{s.source.version}</Note>}
              </Section>
            )}
            {s.type === "garmin" && (
              <Section title="Garmin 测量">
                {[
                  ["日期", s.summary.day],
                  [
                    "睡眠",
                    s.summary.sleep_seconds == null
                      ? null
                      : `${Math.floor(s.summary.sleep_seconds / 3600)} 小时 ${Math.floor(s.summary.sleep_seconds / 60) % 60} 分钟`,
                  ],
                  ["睡眠分数", s.summary.sleep_score],
                  ["静息心率", s.summary.resting_hr == null ? null : `${s.summary.resting_hr} bpm`],
                  ["心率变异性", s.summary.hrv_ms == null ? null : `${s.summary.hrv_ms} ms`],
                  ["最高身体电量", s.summary.body_battery_high],
                  ["步数", s.summary.steps],
                  ["平均压力", s.summary.stress_avg],
                  [
                    "活动消耗",
                    s.summary.burned_kcal == null ? null : `${s.summary.burned_kcal} kcal`,
                  ],
                ].map(([label, value]) =>
                  value == null ? null : (
                    <View
                      style={{
                        flexDirection: "row",
                        justifyContent: "space-between",
                        flexWrap: "wrap",
                        gap: 8,
                      }}
                    >
                      <Note>{label}</Note>
                      <DesignText variant="body">{String(value)}</DesignText>
                    </View>
                  ),
                )}
              </Section>
            )}
            <View style={{ gap: 8 }}>
              {r.actions.map((a) => (
                <Action
                  label={actions[a]}
                  id={`record-${a}`}
                  variant={
                    a === "open" || a === "review" ? "primary" : a === "edit" ? "tonal" : "ghost"
                  }
                  run={() => props.run({ type: "record-action", record: r.record, action: a })}
                />
              ))}
            </View>
          </>
        );
      }}
    </View>
  );
}
