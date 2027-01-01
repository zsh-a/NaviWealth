import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import {
  Action,
  ActionGroup,
  ContextHeader,
  DesignText,
  DisclosureChevron,
  Footnote,
  PageStack,
  palette,
  pressed,
  RowList,
  type RowListItem,
  SelectRow,
  Stack,
} from "naviwealth-sdk/ui";
import type { Accessor, Signal } from "nsh";
import { computed, View } from "nsh";
import { Button } from "nsh/base";
import type { JSX } from "nsh/types";

export { ActionGroup, ContextHeader, Footnote, PageStack, SelectRow };
export type RowItem = RowListItem;
export const Rows = RowList;

// Review owns the composition and visualisation of its domain. Shared SDK
// primitives own the optical finish, text roles and interaction styling.
export const colors = palette();

export { Stack };

export function DisclosureRow(props: {
  testID: string;
  open: Signal<boolean>;
  model: Accessor<{ title: string; subtitle: string }>;
}) {
  return (
    <Button
      testID={props.testID}
      accessibilityState={{ expanded: props.open() }}
      accessibilityLabel={[props.model().title, props.model().subtitle].join(" · ")}
      activeStyle={pressed("row")}
      onPress={() => props.open.set(!props.open())}
      style={{
        minHeight: 56,
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        paddingVertical: 8,
      }}
    >
      <View style={{ flex: 1, gap: 4 }}>
        <DesignText variant="body">{props.model().title}</DesignText>
        <DesignText variant="caption" tone="muted">
          {props.model().subtitle}
        </DesignText>
      </View>
      <DisclosureChevron expanded={props.open()} />
    </Button>
  );
}

export function Label(props: { children?: JSX.Element; muted?: boolean; small?: boolean }) {
  return (
    <DesignText variant={props.small ? "subhead" : "body"} tone={props.muted ? "muted" : "body"}>
      {props.children}
    </DesignText>
  );
}

/** One continuous report, including the optional reading. */
export function Panel(props: {
  title?: string;
  trailing?: JSX.Element;
  children?: JSX.Element;
  first?: boolean;
}) {
  return (
    <View
      style={{
        gap: 10,
        paddingTop: props.first ? 0 : 20,
        borderTopWidth: props.first ? 0 : 0.5,
        borderColor: colors().line,
      }}
    >
      {props.title && <ContextHeader title={props.title} trailing={props.trailing} />}
      {props.children}
    </View>
  );
}

export function MoreLink(props: { id: string; label: string; text: string; onPress: () => void }) {
  return (
    <Action
      id={props.id}
      accessibilityLabel={props.label}
      variant="inline"
      label={props.text}
      run={props.onPress}
    />
  );
}

export type Point = { day: string; value: number | null };
export function Trend(props: {
  health?: boolean;
  label: string;
  unit: string;
  points: Point[];
  reference?: { value: number; label: string };
  connectObserved?: boolean;
  status?: string | null;
  selectionKey?: string;
  headline?: Signal<Inspection | null>;
}) {
  const points = computed(() =>
    props.points.map(({ day, value }) => ({
      day,
      value,
      amount: value === null ? null : `${value} ${props.unit}`,
    })),
  );
  return (
    <InteractiveTrend
      health={props.health}
      label={props.label}
      points={points()}
      status={props.status}
      selectionKey={props.selectionKey}
      headline={props.headline}
      compact={!!props.headline}
      reference={
        props.reference
          ? { ...props.reference, amount: `${props.reference.value} ${props.unit}` }
          : undefined
      }
      observations={props.health && props.connectObserved}
      connect_observed={props.connectObserved}
      readoutTestID="trend-value"
    />
  );
}

export { Heatmap } from "naviwealth-sdk/ui";
