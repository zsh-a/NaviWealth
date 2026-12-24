import { DesignToday } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { Contribution, TodaySuggestions } from "naviwealth-sdk/contributions";
import { civilDate } from "naviwealth-sdk/format";
import { JournalRow, useJournalActions } from "naviwealth-sdk/journal";
import { useQuery } from "naviwealth-sdk/queries";
import { type NativePageProps, section } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  IconAction,
  Note,
  palette,
  pressed,
  QueryContent,
  Reveal,
  reflowOnChange,
  Screen,
  TabQueryContent,
} from "naviwealth-sdk/ui";
import { Canvas, computed, locale, signal, View } from "nsh";
import { Button } from "nsh/base";
import { Attention } from "./attention";
import { Body } from "./body";
import { grouped, measure, type Summary, type TodayActions, wideMetrics } from "./format";
import { tr } from "./i18n";
import { Intake, Macros, paired, Spending } from "./totals";

const ID = "today-overview";
// A weigh-in and wearable observation may already be in the daily brief.
const PREVIEW = 3;
const PAGE_SIZE = PREVIEW + 2;

function LogWeight(props: TodayActions & { shortcut?: boolean }) {
  return (
    <Action
      label={tr("记录体重")}
      id="log-weight"
      variant={props.shortcut ? "glass" : "inline"}
      size="compact"
      leading={<DesignIcon icon="scale" size={15} tone="accent" />}
      run={() => props.action("log-weight")}
    />
  );
}

function QuickActions(
  props: TodayActions & {
    entry: boolean;
    importFile: boolean;
    favorites: boolean;
    weigh: boolean;
  },
) {
  return (
    <View testID="today-actions" style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 8 }}>
      <Action
        id="quick-expense"
        label={tr("快捷支出")}
        leading={<DesignIcon icon="plus" size={15} tone="accent" />}
        variant="glass"
        size="compact"
        run={() => props.action("quick-expense")}
      />
      {props.entry ? (
        <Action
          id="new-entry"
          label={tr("记一笔")}
          leading={<DesignIcon icon="sparkle" size={15} tone="accent" />}
          variant="glass"
          size="compact"
          run={() => props.action("new-entry")}
        />
      ) : (
        props.importFile && (
          <Action
            id="statement-file"
            label={tr("导入账单")}
            leading={<DesignIcon icon="import" size={15} tone="accent" />}
            variant="glass"
            size="compact"
            run={() => props.action("statement-file")}
          />
        )
      )}
      {props.favorites && (
        <Action
          label={tr("收藏餐食")}
          id="favorite-meals"
          variant="glass"
          size="compact"
          leading={<DesignIcon icon="meal" size={15} tone="accent" />}
          run={() => props.action("favorite-meals")}
        />
      )}
      {props.weigh && <LogWeight shortcut action={props.action} />}
    </View>
  );
}

function IntakeGoal(props: TodayActions & { goal: number | null }) {
  return () => {
    const goal = props.goal;
    return (
      <Action
        label={goal === null ? tr("设置热量目标") : tr("目标 %{v}", { v: grouped(goal) })}
        accessibilityLabel={
          goal === null
            ? tr("设置每日热量目标")
            : tr("每日目标 %{v} · 修改", { v: measure(goal, "kcal") })
        }
        id="calorie-goal"
        variant="inline"
        size="compact"
        leading={<DesignIcon icon="pencil" size={15} tone="accent" />}
        run={() => props.action("calorie-goal")}
      />
    );
  };
}

/** The owner's empty journal. The mirrored mark is the app's Threshold. */
function Notebook() {
  const p = palette();
  return (
    <Canvas
      style={{ width: 112, height: 116 }}
      draw={(c) => {
        const { action, ink, onAction, canvas, accent, bodyMark } = p();
        c.save();
        c.translate(52, 54);
        c.rotate(0.2);
        const round = (x: number, y: number, w: number, h: number, r: number, fill: string) => {
          c.beginPath();
          c.roundRect(x, y, w, h, r);
          c.fillStyle = fill;
          c.fill();
        };
        round(-34, -41, 68, 90, 7, ink);
        round(-32, -39, 65, 86, 6, canvas);
        round(9, 41, 6, 13, 1, bodyMark);
        round(-34, -45, 68, 89, 6, action);
        c.globalAlpha = 0.3;
        round(-28, -44, 1, 87, 0.5, onAction);
        round(-26, -44, 2, 87, 1, ink);
        c.globalAlpha = 1;
        c.fillStyle = onAction;
        for (const d of [-1, 1]) {
          c.beginPath();
          c.moveTo(2 + d * 2, -17);
          c.lineTo(2 + d * 12, -12);
          c.lineTo(2 + d * 12, 11);
          c.lineTo(2 + d * 2, 6);
          c.closePath();
          c.fill();
        }
        c.translate(42, 4);
        round(-3, -35, 6, 66, 3, accent);
        round(-1, -34, 1, 58, 0.5, canvas);
        round(-3, 24, 6, 5, 1, ink);
        round(-1, 29, 2, 6, 1, ink);
        c.restore();
      }}
    />
  );
}

/** The first screen: every way to start, in one place. */
function Guide(props: TodayActions & { ready: boolean; goal: number | null; weigh: boolean }) {
  return (
    <FocusBand gap={12}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
        <View style={{ flex: 1, minWidth: 0, gap: 8 }}>
          <DesignText variant="title">{tr("从第一条记录开始")}</DesignText>
          <Note>
            {props.ready
              ? tr("说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。")
              : tr("输入金额就能记支出。用文字或照片记录，请先设置模型。")}
          </Note>
        </View>
        {wideMetrics() && <Notebook />}
      </View>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 12, alignItems: "center" }}>
        <Action
          primary
          label={tr("快捷支出")}
          id="quick-expense"
          run={() => props.action("quick-expense")}
        />
        {props.ready ? (
          <Action
            variant="inline"
            label={tr("开始记录")}
            id="new-entry"
            run={() => props.action("new-entry")}
          />
        ) : (
          <Action
            variant="link"
            label={tr("设置模型")}
            id="setup-model"
            run={() => props.action("model-settings")}
          />
        )}
        <Action
          variant="inline"
          label={tr("导入账单")}
          id="statement-file"
          run={() => props.action("statement-file")}
        />
      </View>
      <Hairline />
      <View style={{ flexDirection: "row", flexWrap: "wrap", columnGap: 16 }}>
        {props.weigh && <LogWeight action={props.action} />}
        <IntakeGoal goal={props.goal} action={props.action} />
      </View>
    </FocusBand>
  );
}

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-today")) {
    return <Note>{tr("请授权读取今日汇总。可在扩展权限中更改授权。")}</Note>;
  }
  const macros = signal(false);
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
  const total = computed(() => records.data()?.page.total);
  const preview = computed(() =>
    (records.data()?.page.items ?? [])
      .filter(
        ({ record }) =>
          !(record.kind === "weight" && record.day === data.display()?.body?.day) &&
          !(record.kind === "garmin" && hasGarminFigures()),
      )
      .slice(0, PREVIEW),
  );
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
          const spending = section(() => {
            const { spending, spending_count, budget } = current();
            return { spending, spending_count, budget };
          });
          const columns = computed(() => paired(current()));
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
          // The dock already opens the focused composer on the main tab.
          const entry = () => props.scope.type !== "tab" && current().account_ready;
          const importFile = () =>
            !current().account_ready &&
            !current().statement_pending &&
            current().receipt_count === 0;
          const settle = reflowOnChange(() =>
            [
              guided(),
              !!nutrition(),
              !!spending().budget,
              current().has_favorites,
              weigh(),
              pending().pending_count,
              pending().receipt_count,
              pending().statement_pending,
              pending().review_ready,
            ].join(":"),
          );
          return (
            <View ref={settle} style={{ gap: 12 }}>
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
              {(!guided() || !!spending().budget) && (
                <FocusBand testID="today-totals">
                  <Reveal
                    open={macros() && !!nutrition()}
                    gap={8}
                    content={() => {
                      const n = nutrition();
                      return n && <Macros nutrition={n} />;
                    }}
                  >
                    <View
                      style={{
                        flexDirection: columns() ? "row" : "column",
                        gap: columns() ? 24 : 12,
                      }}
                    >
                      <Spending
                        summary={spending()}
                        paired={columns()}
                        level={columns() && goal() !== null}
                        action={action}
                      />
                      <Intake
                        nutrition={nutrition()}
                        goal={goal()}
                        paired={columns()}
                        action={action}
                        level={columns() && !!spending().budget}
                        expanded={macros()}
                        toggle={() => macros.set(!macros())}
                      />
                    </View>
                  </Reveal>
                </FocusBand>
              )}
              <View>
                <Attention summary={pending()} host={props.scope.type === "tab"} action={action} />
                <TodaySuggestions extension={ID} scope={props.scope} />
              </View>
              {!guided() && (
                <QuickActions
                  entry={entry()}
                  importFile={importFile()}
                  favorites={current().has_favorites}
                  weigh={weigh()}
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
          <If when={!!total()}>
            <Button
              testID="extension-action-all-today-records"
              accessibilityLabel={tr("当日明细 (%{total})", { total: total() ?? 0 })}
              onPress={() => action("day-records")}
              style={{
                minHeight: 48,
                justifyContent: "center",
                backgroundColor: "transparent",
              }}
              activeStyle={pressed("row")}
            >
              <View
                style={{
                  flexDirection: "row",
                  alignItems: "center",
                  justifyContent: "space-between",
                  flexWrap: "wrap",
                  gap: 4,
                }}
              >
                {preview().length > 0 && (
                  <DesignText variant="headline">{tr("最近记录")}</DesignText>
                )}
                <View style={{ flexDirection: "row", alignItems: "center", gap: 3 }}>
                  <DesignText variant="caption" tone={preview().length ? "muted" : "accent"}>
                    {preview().length > 0 && (total() ?? 0) > preview().length
                      ? tr("全部 (%{total})", { total: total() ?? 0 })
                      : preview().length
                        ? String(total())
                        : tr("当日明细 (%{total})", { total: total() ?? 0 })}
                  </DesignText>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </View>
              </View>
            </Button>
            <Each of={preview()} key={({ record }) => `${record.kind}:${record.id}`}>
              {(latest, index) => (
                <JournalRow
                  row={latest()}
                  id={["latest-record", "previous-record", "earlier-record"][index()]}
                  last={index() === preview().length - 1}
                  actions={actions}
                />
              )}
            </Each>
          </If>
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
        <Body day={body().day} body={body().body} wearable={body().wearable} action={action} />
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
