import {
  Action,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  Note,
  palette,
} from "naviwealth-sdk/ui";
import { Canvas, View } from "nsh";
import { grouped, measure, type TodayActions, wideMetrics } from "./format";
import { tr } from "./i18n";

function LogWeight(props: TodayActions) {
  return (
    <Action
      label={tr("记录体重")}
      id="log-weight"
      variant="inline"
      size="compact"
      leading={<DesignIcon icon="scale" size={15} tone="accent" />}
      run={() => props.action("log-weight")}
    />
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
export function Guide(
  props: TodayActions & { ready: boolean; goal: number | null; weigh: boolean },
) {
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
