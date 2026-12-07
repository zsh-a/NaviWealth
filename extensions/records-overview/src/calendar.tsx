import { locale, localeSettings, signal, View } from "nsh";
import { Button } from "nsh/base";
import { shiftDay } from "../../native-sdk/format";
import { type PageScope, useDay, useQuery } from "../../native-sdk/runtime";
import {
  Action,
  DesignText,
  Note,
  palette,
  ResourceState,
  Row,
  Section,
} from "../../native-sdk/ui";
import { dateLabel, weekdays, weekdaysEn } from "./presentation";
import { ID, initialDay, kinds } from "./queries";
import { Drafts } from "./timeline-ui";

const GARMIN_FAILURE = {
  "key-rejected": "Garmin 密钥无效，请检查连接设置。",
  "rate-limited": "Garmin 请求过于频繁，请稍后重试。",
  network: "无法连接 Garmin，请检查网络后重试。",
  unreadable: "无法读取 Garmin 响应，请重试。",
};
export function GarminPanel(props: {
  status: NaviExtension.RecordGarminStatus;
  from: string;
  to: string;
  run: (target: NaviExtension.RecordUtilityTarget) => void;
}) {
  const status = () => props.status;
  const state = () => status().state;
  return (
    <Section title="Garmin">
      <Note>
        {!status().connected
          ? "尚未连接 Garmin。"
          : status().covered
            ? "所选日期的 Garmin 数据已覆盖。"
            : "所选日期尚未完整同步 Garmin 数据。"}
      </Note>
      {() => {
        const flow = state();
        if (flow.status === "syncing") {
          return (
            <Note>
              正在同步 Garmin
              {flow.progress ? ` · ${flow.progress.completed} / ${flow.progress.total}` : "…"}
            </Note>
          );
        }
        if (flow.status === "failed") {
          return <Note error>{GARMIN_FAILURE[flow.reason]}</Note>;
        }
        return null;
      }}
      {status().connected && state().status !== "syncing" && status().sync_supported && (
        <Action
          id="sync-garmin"
          label={state().status === "failed" ? "重试同步 Garmin" : "同步所选日期"}
          run={() => props.run({ type: "sync-garmin", from: props.from, to: props.to })}
        />
      )}
      {status().connected && !status().sync_supported && (
        <Note>所选日期超出单次同步范围，请缩小区间。</Note>
      )}
      {() => {
        const earlier = status().earlier;
        return status().connected && state().status !== "syncing" && earlier ? (
          <Action
            id="sync-garmin-earlier"
            label={`加载更早 Garmin 数据 · ${earlier.from} — ${earlier.to}`}
            run={() => props.run({ type: "sync-garmin", ...earlier })}
          />
        ) : null;
      }}
      <Action
        id="garmin-settings"
        label="Garmin 设置"
        run={() => props.run({ type: "garmin-settings" })}
      />
    </Section>
  );
}

export function Calendar(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const p = palette();
  const { day: current, error: clockError } = useDay();
  const selected = signal(initialDay(props.scope));
  const month = () => (selected() ?? current())?.slice(0, 7);
  const from = () => (month() ? `${month()}-01` : null);
  const to = () => {
    const first = from(),
      now = current();
    if (!first || !now) {
      return null;
    }
    const end = shiftDay(`${shiftDay(first, 32).slice(0, 7)}-01`, -1);
    if (end > now) {
      return now;
    }
    return end;
  };
  const resource = useQuery<NaviExtension.RecordDaysResult>(
    ID,
    () => props.scope,
    () => {
      const start = from(),
        end = to();
      return start && end
        ? { type: "record-days", from: start, to: end, kinds, search: null, weights_only: false }
        : null;
    },
    props.active,
  );
  function focus(day: string) {
    props.run({ type: "open-page", route: "record-day", params: { day, filter: "all" } });
  }
  const firstDay = () => localeSettings().firstDayOfWeek % 7;
  const weeks = () => {
    const days = resource.data()?.index.days;
    if (!days?.length) {
      return [];
    }
    const lead = (new Date(`${days[0].day}T00:00:00Z`).getUTCDay() + 7 - firstDay()) % 7;
    const cells = [...Array<NaviExtension.RecordDay | null>(lead).fill(null), ...days];
    while (cells.length % 7) {
      cells.push(null);
    }
    return Array.from({ length: cells.length / 7 }, (_, i) => cells.slice(i * 7, i * 7 + 7));
  };
  return (
    <View style={{ gap: 16 }}>
      {clockError() && <Note error>{clockError()}</Note>}
      <Section title="日期记录数">
        <Row>
          <Action
            label="上个月"
            id="calendar-prev"
            run={() => {
              const first = from();
              if (first) {
                selected.set(shiftDay(first, -1));
              }
            }}
          />
          <Note>{month()}</Note>
          <Action
            label="下个月"
            id="calendar-next"
            disabled={month() === current()?.slice(0, 7)}
            run={() => {
              const first = from();
              if (first) {
                selected.set(`${shiftDay(first, 32).slice(0, 7)}-01`);
              }
            }}
          />
          <Action
            label="今天"
            id="calendar-today"
            run={() => selected.set(current() || undefined)}
          />
        </Row>
        <ResourceState resource={resource} />
        <Note>
          {from()} — {to()}
        </Note>
        <View testID="extension-heatmap" style={{ gap: 4 }}>
          <View style={{ flexDirection: "row", gap: 4 }}>
            {Array.from({ length: 7 }, (_, i) => (i + firstDay()) % 7).map((day) => (
              <View style={{ flex: 1, minWidth: 0, alignItems: "center" }}>
                <DesignText variant="caption" tone="muted">
                  {locale().startsWith("zh") ? weekdays[day] : weekdaysEn[day].slice(0, 1)}
                </DesignText>
              </View>
            ))}
          </View>
          {weeks().map((week) => (
            <View style={{ flexDirection: "row", gap: 4 }}>
              {week.map((day) =>
                day ? (
                  <Button
                    testID={`extension-action-day-${day.day}`}
                    accessibilityLabel={`${dateLabel(day.day).date} · ${day.records} 条记录`}
                    onPress={() => focus(day.day)}
                    style={{
                      flex: 1,
                      minWidth: 0,
                      minHeight: 56,
                      paddingVertical: 6,
                      alignItems: "center",
                      justifyContent: "center",
                      gap: 2,
                      borderRadius: 12,
                      backgroundColor: day.records > 0 ? p().accentSoft : "transparent",
                      borderWidth: day.day === current() ? 1 : 0,
                      borderColor: p().accentInk,
                    }}
                    activeStyle={{ opacity: 0.7 }}
                  >
                    <DesignText variant="callout" tone={day.day === current() ? "accent" : "ink"}>
                      {Number(day.day.slice(-2))}
                    </DesignText>
                    <DesignText variant="caption" tone="muted">
                      {day.records}
                    </DesignText>
                  </Button>
                ) : (
                  <View style={{ flex: 1, minWidth: 0 }} />
                ),
              )}
            </View>
          ))}
        </View>
        <Note>显示所有正式记录；也可以查看没有记录的日期。</Note>
        <Action
          primary
          label="查看所选日期"
          id="calendar-focus"
          disabled={!selected() && !current()}
          run={() => {
            const day = selected() ?? current();
            if (day) {
              focus(day);
            }
          }}
        />
      </Section>
      <Drafts scope={props.scope} active={props.active} run={props.run} />
      {() => {
        const result = resource.data();
        return result?.index.garmin ? (
          <GarminPanel
            status={result.index.garmin}
            from={result.from}
            to={result.to}
            run={(target) => props.run({ type: "record-utility", target })}
          />
        ) : null;
      }}
    </View>
  );
}
