import { NativePages } from "naviwealth/native";
import { type MeasurementPreview, measurementClient } from "naviwealth-sdk/measurements";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { ActionRow, DesignIcon, DesignText, Note, SettingsGroup } from "naviwealth-sdk/ui";
import { cleanup, effect, locale, signal, View } from "nsh";
import { copy } from "./copy";
import { ScalePanel } from "./panel";

function authorized(props: NativePageProps) {
  return props.granted.includes("use-ble") && props.granted.includes("write-measurement-drafts");
}
function language() {
  return locale().toLowerCase().startsWith("zh") ? "zh" : "en";
}
function PermissionNotice() {
  return (
    <Note>
      {language() === "zh"
        ? "请在扩展权限中允许蓝牙与测量草稿。"
        : "Allow Bluetooth and measurement drafts in extension permissions."}
    </Note>
  );
}
export function Page(props: NativePageProps) {
  const busy = signal(false);
  return (
    <If when={authorized(props)} else={<PermissionNotice />}>
      <ScalePanel
        extension={props.extension}
        scope={props.scope}
        active={props.active}
        granted={props.granted}
        busy={busy}
        close={() => NativePages.back()}
      />
    </If>
  );
}
function LastMeasurement(props: NativePageProps) {
  const client = measurementClient(
    props.extension,
    () => props.scope,
    () => props.active !== false,
  );
  const latest = signal<MeasurementPreview | null>(null);
  let revision = 0;
  cleanup(() => {
    revision++;
  });
  effect(() => {
    if (props.active === false) {
      return;
    }
    const ticket = ++revision;
    void client
      .latest()
      .then((value) => {
        if (ticket === revision) {
          latest.set(value);
        }
      })
      .catch(() => {});
  });
  return (
    <If when={latest()}>
      {(reading) => (
        <View style={{ gap: 4 }}>
          <Note>{reading().day}</Note>
          <DesignText variant="figure">
            {(reading().measurement.weight_grams / 1000).toFixed(2)} kg
          </DesignText>
        </View>
      )}
    </If>
  );
}
export function Contribution(props: NativePageProps) {
  const labels = copy[language()];
  const error = signal<string | null>(null);
  const opening = signal(false);
  const open = () => {
    if (opening()) {
      return;
    }
    error.set(null);
    opening.set(true);
    void NativePages.openExtension(props.extension)
      .catch((problem: unknown) => error.set(String(problem)))
      .finally(() => opening.set(false));
  };
  const link = (settings: boolean) => (
    <ActionRow
      id="scale"
      label={labels.title}
      leading={settings ? <DesignIcon icon="scale" tone="accent" size={19} /> : undefined}
      subtitle={labels.device}
      disabled={opening()}
      run={open}
    />
  );
  return (
    <View testID="scale-contribution" style={{ gap: 8 }}>
      <If when={authorized(props)} else={<PermissionNotice />}>
        <If when={props.scope.type === "settings"} else={link(false)}>
          <SettingsGroup>
            <LastMeasurement
              extension={props.extension}
              scope={props.scope}
              active={props.active}
              granted={props.granted}
            />
            {link(true)}
          </SettingsGroup>
        </If>
      </If>
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}
