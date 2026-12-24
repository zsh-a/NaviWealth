import type {
  MeasurementAlgorithm,
  MeasurementAlgorithmId,
  measurementClient,
} from "naviwealth-sdk/measurements";
import {
  Action,
  DesignText,
  Note,
  outcomeHaptic,
  palette,
  pressed,
  selectionHaptic,
} from "naviwealth-sdk/ui";
import { type Signal, signal, View } from "nsh";
import { Button, Toggle, ToggleGroup } from "nsh/base";
import type { ScaleCopy } from "./copy";

type Client = ReturnType<typeof measurementClient>;

export function algorithmPreferences(client: Client) {
  const config = signal<Awaited<ReturnType<Client["algorithms"]>> | null>(null);
  const saving = signal(false);
  const failed = signal(false);
  const options = () => config()?.options ?? [];
  const preferred = () => options().find((option) => option.id === config()?.selected);

  // A preference write never rotates a draft token or restarts the BLE session.
  async function save(id: MeasurementAlgorithmId) {
    const current = config();
    if (!current || saving() || current.selected === id) {
      return;
    }
    saving.set(true);
    failed.set(false);
    try {
      await client.setAlgorithm(id);
      if (config() === current) {
        config.set({ ...current, selected: id });
        selectionHaptic();
      }
    } catch {
      failed.set(true);
      outcomeHaptic(false);
    } finally {
      saving.set(false);
    }
  }

  return { config, options, preferred, saving, failed, save };
}

export function AlgorithmPicker(props: {
  labels: ScaleCopy;
  preferences: ReturnType<typeof algorithmPreferences>;
  open: Signal<boolean>;
  locked?: boolean;
  sessionAlgorithm?: MeasurementAlgorithm | null;
  onDraft?: (id: MeasurementAlgorithmId) => Promise<void>;
}) {
  const { labels, preferences, open } = props;
  const p = palette();
  const current = () => props.sessionAlgorithm ?? preferences.preferred();
  const selected = (id: MeasurementAlgorithmId) => current()?.id === id;
  const locked = () => props.locked || preferences.saving();
  const temporary = () => !!props.onDraft && current()?.id !== preferences.preferred()?.id;
  async function choose(id: MeasurementAlgorithmId) {
    if (locked()) {
      return;
    }
    if (!selected(id)) {
      await (props.onDraft ?? preferences.save)(id);
    }
    if (selected(id)) {
      open.set(false);
    }
  }
  return (
    <If when={current()}>
      <View testID="scale-algorithms" style={{ gap: 4 }}>
        <Button
          accessibilityLabel={open() ? labels.hideAlgorithms : labels.chooseAlgorithm}
          accessibilityState={{ expanded: open() }}
          onPress={() => open.set(!open())}
          disabled={locked()}
          style={{
            minHeight: 52,
            flexDirection: "row",
            alignItems: "center",
            gap: 10,
            paddingVertical: 8,
            opacity: locked() ? 0.72 : 1,
          }}
          activeStyle={pressed("row")}
        >
          <View style={{ flex: 1, minWidth: 0 }}>
            <DesignText variant="callout" tone="muted">
              {temporary() ? labels.draftAlgorithm : labels.defaultAlgorithm}
            </DesignText>
          </View>
          <View
            style={{
              flexDirection: "row",
              gap: 6,
              flexShrink: 1,
              flexWrap: "wrap",
              alignItems: "baseline",
            }}
          >
            <DesignText variant="body">{current()?.name}</DesignText>
            <If when={current()?.experimental}>
              <DesignText variant="caption" tone="muted">
                {labels.experimental}
              </DesignText>
            </If>
          </View>
          <View
            style={{
              width: 7,
              height: 7,
              marginRight: 3,
              borderRightWidth: 1.5,
              borderBottomWidth: 1.5,
              borderColor: p().muted,
              transform: [{ rotate: open() ? "225deg" : "45deg" }],
            }}
          />
        </Button>
        <If when={open() && !locked()}>
          <ToggleGroup testID="scale-algorithm-options" style={{ gap: 4 }}>
            <Note>{props.onDraft ? labels.draftAlgorithmHint : labels.defaultAlgorithmHint}</Note>
            <Each of={preferences.options()} key={(option) => option.id}>
              {(option) => (
                <Toggle
                  accessibilityLabel={`${labels.chooseAlgorithm}: ${option().name}`}
                  pressed={selected(option().id)}
                  onChange={() => void choose(option().id)}
                  disabled={locked()}
                  style={{
                    minHeight: 60,
                    paddingVertical: 10,
                    gap: 4,
                    borderBottomWidth: 0.5,
                    borderColor: p().line,
                  }}
                  activeStyle={pressed("row")}
                >
                  <View
                    style={{
                      flexDirection: "row",
                      alignItems: "baseline",
                      gap: 8,
                      flexWrap: "wrap",
                    }}
                  >
                    <DesignText variant="headline" tone={selected(option().id) ? "accent" : "ink"}>
                      {option().name}
                    </DesignText>
                    {option().experimental && (
                      <DesignText variant="caption" tone="muted">
                        {labels.experimental}
                      </DesignText>
                    )}
                    {selected(option().id) && (
                      <DesignText variant="caption" tone="accent">
                        {labels.selectedAlgorithm}
                      </DesignText>
                    )}
                  </View>
                  <Note>{option().description}</Note>
                </Toggle>
              )}
            </Each>
          </ToggleGroup>
        </If>
        <If when={temporary() && !open()}>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
            <View style={{ flex: 1 }}>
              <Note>{`${labels.defaultAlgorithm} · ${preferences.preferred()?.name}`}</Note>
            </View>
            <Action
              label={labels.setDefault}
              variant="inline"
              feedback="none"
              disabled={locked()}
              run={() => {
                const choice = current();
                if (choice) {
                  void preferences.save(choice.id);
                }
              }}
            />
          </View>
        </If>
        {preferences.failed() && <Note error>{labels.defaultFailed}</Note>}
      </View>
    </If>
  );
}
