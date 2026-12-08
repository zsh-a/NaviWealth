import { NativePages } from "naviwealth/native";
import {
  type NativeData,
  type NativePageProps,
  setPreference,
  useExtensionData,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, Note, palette, Section, textStyle } from "naviwealth-sdk/ui";
import { type Accessor, locale, signal, Text, View } from "nsh";
import { Progress } from "nsh/base";
import { configuration, type Estimate, readEstimate, SETTINGS, type SettingKey } from "./estimate";

function EstimateCard(props: { result: Estimate | { error: string } }) {
  const p = palette();
  return (
    <Section title="今日咖啡因">
      {() => {
        const result = props.result;
        if ("error" in result) {
          return <Note>{result.error}</Note>;
        }
        const { mg, cups, kind, limitMg, mgPerCup } = result;
        const over = mg > limitMg;
        return (
          <>
            <Text style={{ ...textStyle("figure"), color: p().ink, fontVariant: ["tabular-nums"] }}>
              {mg} mg
            </Text>
            <Note>今日记录 {cups} 杯 · 估算</Note>
            <View style={{ flexDirection: "row", justifyContent: "space-between", gap: 8 }}>
              <Note>个人上限（mg）</Note>
              <Text
                style={{ color: p().ink, ...textStyle("callout"), fontVariant: ["tabular-nums"] }}
              >
                {mg} / {limitMg}
              </Text>
            </View>
            <Progress
              accessibilityLabel={`个人上限（mg），${mg} / ${limitMg}`}
              value={Math.min((mg / limitMg) * 100, 100)}
              trackStyle={{ height: 6, borderRadius: 3, backgroundColor: p().line }}
              indicatorStyle={{
                height: 6,
                borderRadius: 3,
                backgroundColor: over ? p().danger : p().ink,
              }}
            />
            <Note>
              按每杯 {mgPerCup} mg 估算 · 来源：今日「{kind.name}」事件
            </Note>
            {over && <Note error>已超过你设定的个人上限。</Note>}
          </>
        );
      }}
    </Section>
  );
}

function SettingStepper(props: {
  setting: SettingKey;
  label: string;
  value: number;
  change(value: number): void;
  busy: boolean;
}) {
  const p = palette();
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 6 }}>
      <Text style={{ flex: 1, minWidth: 110, ...textStyle("headline"), color: p().ink }}>
        {props.label}
      </Text>
      <View
        testID={`extension-control-${props.setting}`}
        style={{ flexDirection: "row", alignItems: "center", gap: 4 }}
      >
        <Action
          label="−"
          accessibilityLabel={`${locale().startsWith("zh") ? "减少" : "Decrease "}${props.label}`}
          disabled={props.busy || props.value <= SETTINGS[props.setting].min}
          run={() => props.change(props.value - SETTINGS[props.setting].step)}
        />
        <Text style={{ ...textStyle("headline"), color: p().ink, fontVariant: ["tabular-nums"] }}>
          {props.value} mg
        </Text>
        <Action
          label="+"
          accessibilityLabel={`${locale().startsWith("zh") ? "增加" : "Increase "}${props.label}`}
          disabled={props.busy || props.value >= SETTINGS[props.setting].max}
          run={() => props.change(props.value + SETTINGS[props.setting].step)}
        />
      </View>
    </View>
  );
}

function Controls(props: { owner: NativePageProps; data: Accessor<NativeData | undefined> }) {
  const pending = signal(false);
  const error = signal<string | null>(null);

  function change(key: SettingKey, value: number, expected: NaviExtension.Json) {
    const spec = SETTINGS[key];
    if (pending() || value < spec.min || value > spec.max || (value - spec.min) % spec.step !== 0) {
      return;
    }
    error.set(null);
    pending.set(true);
    void setPreference(props.owner.extension, props.owner.scope, key, value, expected)
      .catch((problem) => error.set(String(problem)))
      .finally(() => pending.set(false));
  }

  return (
    <Section title="估算设置">
      {() => {
        const data = props.data();
        if (!data) {
          return null;
        }
        const settings = configuration(data.storage);
        if (settings.limitMg === null || settings.mgPerCup === null) {
          return <Note error>保存的设置值无效，请检查扩展数据。</Note>;
        }
        return (
          <>
            <SettingStepper
              setting="limitMg"
              label="每日个人上限"
              value={settings.limitMg}
              busy={pending()}
              change={(value) => change("limitMg", value, data.storage.limitMg ?? null)}
            />
            <SettingStepper
              setting="mgPerCup"
              label="每杯咖啡因"
              value={settings.mgPerCup}
              busy={pending()}
              change={(value) => change("mgPerCup", value, data.storage.mgPerCup ?? null)}
            />
            <Note>这些是你自行设定的估算参数，不是医疗建议。</Note>
          </>
        );
      }}
      {error() && <Note error>{error()}</Note>}
    </Section>
  );
}

function Content(props: { owner: NativePageProps; estimate: boolean; settings: boolean }) {
  const resource = useExtensionData(props.owner.extension, () => props.owner.scope);
  const navigationError = signal<string | null>(null);
  function openPage() {
    navigationError.set(null);
    void NativePages.openExtension(props.owner.extension).catch((problem) => {
      navigationError.set(String(problem));
    });
  }
  return (
    <Section glass>
      {resource.error() && <Note error>{resource.error()}</Note>}
      {() => {
        const data = resource.data();
        if (!data) {
          return !resource.error() && <Note>正在读取…</Note>;
        }
        return (
          props.estimate && (
            <EstimateCard result={readEstimate(data, configuration(data.storage))} />
          )
        );
      }}
      {props.settings && <Controls owner={props.owner} data={resource.data} />}
      {props.owner.scope.type === "today" && resource.data() && (
        <Action
          label={locale().startsWith("zh") ? "打开扩展页面" : "Open extension page"}
          run={openPage}
        />
      )}
      {navigationError() && <Note error>{navigationError()}</Note>}
      {resource.data() && <Note>由扩展「咖啡因估算」提供</Note>}
    </Section>
  );
}

export function Page(props: NativePageProps) {
  return <Content owner={props} estimate settings />;
}

export function Contribution(props: NativePageProps) {
  return (
    <Content
      owner={props}
      estimate={props.scope.type === "today"}
      settings={props.scope.type === "settings"}
    />
  );
}

export function assistantTool(request: { id: string; data: NativeData }): NaviExtension.ToolOutput {
  if (request.id !== "today-estimate") {
    throw new Error("Unknown tool");
  }
  const result = readEstimate(request.data, configuration(request.data.storage));
  if ("error" in result) {
    return { text: result.error, facts: [] };
  }
  const { mg, cups, limitMg, mgPerCup } = result;
  return {
    text: "Derived from today’s recorded events/coffee and owner-set estimates. This is not measured caffeine or medical advice.",
    facts: [
      {
        id: "coffee-cups",
        label: "今日记录咖啡（杯）",
        value: cups,
        unit: "count",
      },
      {
        id: "estimated-caffeine",
        label: "今日咖啡因估算",
        value: mg,
        unit: "milligrams",
      },
      {
        id: "personal-limit",
        label: "个人设定每日上限",
        value: limitMg,
        unit: "milligrams",
      },
      {
        id: "caffeine-per-cup",
        label: "每杯咖啡因估算",
        value: mgPerCup,
        unit: "milligrams_per_cup",
      },
    ],
  };
}
