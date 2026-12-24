import { NativePages } from "naviwealth/native";
import { type MeasurementPreview, measurementClient } from "naviwealth-sdk/measurements";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { ActionRow, DesignText, FocusBand, Note, SettingsGroup } from "naviwealth-sdk/ui";
import { cleanup, effect, locale, signal, View } from "nsh";
import { AlgorithmPicker, algorithmPreferences } from "./algorithms";
import { copy } from "./copy";
import { ScalePanel } from "./panel";

function authorized(props: NativePageProps) {
  return props.granted.includes("use-ble") && props.granted.includes("write-measurement-drafts");
}
function language() {
  return locale().toLowerCase().startsWith("zh") ? "zh" : "en";
}
export function Page(props: NativePageProps) {
  const busy = signal(false);
  return (
    <If when={authorized(props)}>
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
function ScaleSettings(props: NativePageProps & { open: () => void; opening: boolean }) {
  const client = measurementClient(
    props.extension,
    () => props.scope,
    () => props.active !== false,
  );
  const preferences = algorithmPreferences(client);
  const open = signal(false);
  const labels = copy[language()];
  const unavailable = signal(false);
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
      .algorithms()
      .then((value) => {
        if (ticket === revision) {
          preferences.config.set(value);
          unavailable.set(false);
        }
      })
      .catch(() => {
        if (ticket === revision) {
          unavailable.set(true);
        }
      });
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
    <View style={{ gap: 16 }}>
      <FocusBand>
        <If when={latest()}>
          {(reading) => (
            <View style={{ gap: 4 }}>
              <DesignText variant="figure">
                {(reading().measurement.weight_grams / 1000).toFixed(2)} kg
              </DesignText>
              <Note>{reading().day}</Note>
            </View>
          )}
        </If>
        <ActionRow id="scale" label={labels.title} disabled={props.opening} run={props.open} />
      </FocusBand>
      <SettingsGroup>
        <AlgorithmPicker labels={labels} preferences={preferences} open={open} />
        {unavailable() && <Note error>{labels.loadFailed}</Note>}
      </SettingsGroup>
    </View>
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
  const link = () => (
    <ActionRow
      id="scale"
      label={labels.title}
      subtitle={labels.device}
      disabled={opening()}
      run={open}
    />
  );
  return (
    <View testID="scale-contribution" style={{ gap: 8 }}>
      <If when={authorized(props)}>
        <If when={props.scope.type === "settings"} else={link()}>
          <ScaleSettings
            open={open}
            opening={opening()}
            extension={props.extension}
            scope={props.scope}
            active={props.active}
            granted={props.granted}
          />
        </If>
      </If>
      {error() && <Note error>{error()}</Note>}
    </View>
  );
}
