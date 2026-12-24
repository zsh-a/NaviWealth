import { DesignToday } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { Contribution, TodaySuggestions } from "naviwealth-sdk/contributions";
import { civilDate } from "naviwealth-sdk/format";
import { useJournalActions } from "naviwealth-sdk/journal";
import { useQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, section } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ActionRow,
  DesignText,
  IconAction,
  Note,
  QueryContent,
  reflowOnChange,
  Screen,
  TabQueryContent,
} from "naviwealth-sdk/ui";
import { computed, locale, signal, View } from "nsh";
import { QuickActions } from "./actions";
import { Attention } from "./attention";
import { Body } from "./body";
import type { Summary } from "./format";
import { tr } from "./i18n";
import { Guide } from "./onboarding";
import { Overview } from "./overview";
import { PAGE_SIZE, Recent } from "./recent";

const ID = "today-overview";
export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-today")) {
    return <Note>{tr("请授权读取今日汇总。可在扩展权限中更改授权。")}</Note>;
  }
  const canReadRecords = props.granted.includes("read-records");
  const error = signal<string | null>(null);
  const enabled = () => props.active !== false;
  const data = useQuery<Summary>(
    ID,
    () => props.scope,
    () => ({ type: "today-summary" }),
    enabled,
  );
  const recordDay = computed(() => {
    const s = data.data();
    return s && !s.first_use && canReadRecords ? s.day : null;
  });
  const records = useQuery<NaviExtension.RecordsResult>(
    ID,
    () => props.scope,
    () => {
      const day = recordDay();
      return day
        ? {
            type: "records",
            from: day,
            to: day,
            kinds: ["transaction", "meal", "weight", "garmin", "event"],
            search: null,
            weights_only: false,
            page: { offset: 0, limit: PAGE_SIZE },
          }
        : null;
    },
    enabled,
  );
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(ID, props.scope, intent).catch((e: unknown) => error.set(String(e)));
  }
  const actions = useJournalActions(enabled, records.display, run);
  const action = (target: NaviExtension.TodayAction) => run({ type: "today-action", target });
  const date = (s: Summary) => (
    <DesignText variant="subhead" tone="muted" accessibilityLabel={s.day}>
      {civilDate(s.day, locale(), true)}
    </DesignText>
  );
  const hasGarminFigures = computed(() => {
    const garmin = data.display()?.garmin.summary;
    return garmin?.sleep_seconds !== undefined || garmin?.burned_kcal !== undefined;
  });
  const body = section(() => {
    const summary = data.display();
    return {
      day: summary?.day ?? "",
      body: summary?.body ?? null,
      wearable: summary?.garmin.summary ?? null,
    };
  });
  const hasBody = computed(() => !!body().body || hasGarminFigures());
  const missing = computed(() => {
    const summary = data.display();
    if (!summary?.account_ready) {
      return null;
    }
    switch (summary.missing_meal) {
      case "breakfast":
        return tr("还没记早饭");
      case "lunch":
        return tr("还没记午饭");
      case "dinner":
        return tr("还没记晚饭");
      default:
        return null;
    }
  });
  const content = () => (
    <View
      testID="native-today-overview"
      onMoveShouldSetResponderCapture={actions.dismissOnScroll}
      style={{ gap: 12 }}
    >
      {error() && <Note error>{error()}</Note>}
      <TabQueryContent
        query={data}
        render={(current) => {
          const firstUse = computed(() => current().first_use);
          const nutrition = section(() => current().nutrition);
          const goal = computed(() => current().goal_kcal);
          const pending = section(() => {
            const {
              pending_count,
              pending_names,
              receipt_count,
              receipt_action,
              statement_pending,
              review_ready,
              first_use,
            } = current();
            return {
              pending_count,
              pending_names,
              receipt_count,
              receipt_action,
              statement_pending,
              review_ready: review_ready && !first_use,
            };
          });
          const guided = computed(
            () =>
              firstUse() &&
              !current().has_favorites &&
              !current().pending_count &&
              !current().receipt_count &&
              !current().statement_pending,
          );
          const weigh = computed(() => current().body?.day !== current().day);
          const settle = reflowOnChange(() =>
            [
              guided(),
              !!nutrition(),
              !!current().budget,
              current().has_favorites,
              weigh(),
              pending().pending_count,
              pending().receipt_count,
              pending().statement_pending,
              pending().review_ready,
            ].join(":"),
          );
          return (
            <View ref={settle} style={{ gap: 8 }}>
              {props.scope.type !== "tab" && date(current())}
              {props.scope.type === "tab" && <DesignToday part="live" />}
              {guided() && (
                <Guide
                  ready={current().account_ready}
                  goal={goal()}
                  weigh={weigh()}
                  action={action}
                />
              )}
              {(!guided() || !!current().budget) && <Overview current={current} action={action} />}
              <View>
                <Attention summary={pending()} host={props.scope.type === "tab"} action={action} />
                <TodaySuggestions extension={ID} scope={props.scope} />
              </View>
              {!guided() && (
                <QuickActions
                  favorites={current().has_favorites}
                  ready={current().account_ready}
                  action={action}
                />
              )}
            </View>
          );
        }}
      />
      {data.display() && !data.display()?.first_use && (
        <View style={{ gap: 4 }}>
          {!canReadRecords && <Note>{tr("请授权读取今日记录，可在扩展权限中更改授权。")}</Note>}
          <QueryContent query={records} />
          <Recent
            data={records.data()}
            bodyDay={data.display()?.body?.day}
            hasGarmin={hasGarminFigures()}
            action={action}
            actions={actions}
          />
          {missing() && (
            <ActionRow
              label={missing() ?? ""}
              value={tr("补记")}
              valueTone="accent"
              id="missing-meal"
              run={() => action("new-entry")}
            />
          )}
        </View>
      )}
      {hasBody() && (
        <Body
          openWearable={
            canReadRecords
              ? (day) =>
                  run({
                    type: "record-action",
                    record: { kind: "garmin", day, id: day },
                    action: "open",
                  })
              : undefined
          }
          day={body().day}
          body={body().body}
          wearable={body().wearable}
          action={action}
        />
      )}
      {/* Keep contributions mounted while Today refreshes after a log or preference change. */}
      <View style={{ gap: 4 }}>
        <Contribution kind="today" extension={ID} scope={props.scope} nativePlacement="quick-log" />
      </View>
      {props.scope.type === "tab" && <DesignToday part="view" />}
    </View>
  );
  return props.scope.type === "tab" ? (
    <Screen
      title={tr("今天")}
      context={() => {
        const s = data.data();
        return s ? date(s) : null;
      }}
      pinTitle
      tab="today"
      actions={
        <>
          <IconAction
            icon="photo"
            label={tr("拍照或选图记录")}
            id="capture-photo"
            run={() => action("new-photo")}
          />
          <IconAction icon="bell" label={tr("提醒")} id="alerts" run={() => action("alerts")} />
          <IconAction
            icon="settings"
            label={tr("设置")}
            id="settings"
            run={() => action("settings")}
          />
        </>
      }
    >
      {content()}
    </Screen>
  ) : (
    content()
  );
}
