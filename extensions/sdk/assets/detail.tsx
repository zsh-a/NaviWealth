import { fontScale, View } from "nsh";
import type { JSX } from "nsh/types";
import { FocusBand, IconMenu, type IconName, Stack, type Tone } from "../ui";
import { ActionPair, type ActionProps, AssetActions, Choice, KeyValueGrid } from "./ui";

export type DetailRange<T extends string> = {
  controlKey: string;
  label: string;
  value: string;
  options: readonly { value: T; label: string; shortLabel?: string }[];
  onChange: (value: T) => void;
};
export type DetailShortcut = Omit<ActionProps, "icon"> & { icon: IconName };

/** One reading order for every asset detail: the figure, its history with the
 * range attached, key figures, actions, then `children` for the records. */
export function DetailPage<T extends string>(props: {
  testID: string;
  summary: JSX.Element;
  chart?: JSX.Element;
  range?: DetailRange<T> | null;
  /** Coverage or sampling remarks about the chart above. */
  notes?: JSX.Element;
  facts?: { label: string; value: string; tone?: Tone }[];
  primary?: ActionProps | null;
  secondary?: ActionProps | null;
  /** Rarer actions, in one menu beside the main one. */
  menu?: { label: string; id: string; items: DetailShortcut[] } | null;
  children?: JSX.Element;
}) {
  const action = AssetActions();
  return (
    <Stack testID={props.testID} gap={20}>
      <FocusBand gap={10}>
        {props.summary}
        {props.chart}
        <If when={props.range}>
          {(range) => (
            <Choice
              quiet
              controlKey={range().controlKey}
              label={range().label}
              value={range().value}
              options={range().options}
              onChange={range().onChange}
            />
          )}
        </If>
        {props.notes}
      </FocusBand>
      <If when={(props.facts?.length ?? 0) > 0}>
        <KeyValueGrid items={props.facts ?? []} />
      </If>
      <If when={!!props.primary || !!props.menu}>
        <View
          style={{
            flexDirection: fontScale() > 1.2 ? "column" : "row",
            alignItems: fontScale() > 1.2 ? "stretch" : "center",
            gap: 8,
          }}
        >
          <If when={props.primary}>
            {(primary) => (
              <View style={{ flex: fontScale() > 1.2 ? undefined : 1 }}>
                <ActionPair primary={primary()} secondary={props.secondary} />
              </View>
            )}
          </If>
          <If when={props.menu}>
            {(menu) => (
              <IconMenu
                icon="more"
                id={menu().id}
                label={menu().label}
                items={menu().items.map((item) => ({ ...item, run: () => action(item.run) }))}
              />
            )}
          </If>
        </View>
      </If>
      {props.children}
    </Stack>
  );
}
