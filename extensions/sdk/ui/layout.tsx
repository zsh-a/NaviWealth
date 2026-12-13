import { DesignNotices, DesignSurface, DesignTitle } from "naviwealth/native";
import { computed, fontScale, Text, View, windowSize } from "nsh";
import type { JSX } from "nsh/types";
import {
  type Children,
  DesignText,
  palette,
  type TextRole,
  type Tone,
  textStyle,
  toneColor,
} from "./primitives";

/** Use the native host’s surfaces for independent objects and overlays. */
export function Surface(
  props: Children & {
    kind?: "content" | "control" | "floating" | "date" | "flat";
    padding?: number;
    gap?: number;
    radius?: number;
  },
) {
  const p = palette();
  return (
    <DesignSurface
      kind={props.kind ?? "content"}
      padding={props.padding ?? p().cardInset}
      gap={props.gap ?? 12}
      radius={props.radius ?? p().cardRadius}
      content={props.children}
    />
  );
}

/** One surface for a reading and the controls that explain it. */
export function FocusBand(props: Children & { gap?: number; testID?: string }) {
  const p = palette();
  return (
    <View
      testID={props.testID}
      style={{
        marginHorizontal: -8,
        paddingHorizontal: 12,
        paddingVertical: 16,
        gap: props.gap ?? 10,
        borderRadius: p().cardRadius,
        backgroundColor: p().group,
      }}
    >
      {props.children}
    </View>
  );
}

/** A default composition, not a constraint: extensions can render arbitrary NSH views. */
export function Screen(
  props: Children & {
    title: string;
    context?: JSX.Element;
    actions?: JSX.Element;
    testID?: string;
    pinTitle?: boolean;
    notices?: "today" | "none";
  },
) {
  const p = palette();
  return (
    <View testID={props.testID} style={{ paddingHorizontal: p().gutter, paddingTop: 4 }}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          minHeight: p().touch,
          gap: 8,
          position: props.pinTitle ? "sticky" : "relative",
          top: 0,
          zIndex: 2,
          backgroundColor: p().accentSoft,
          marginHorizontal: -p().gutter,
          paddingHorizontal: p().gutter,
        }}
      >
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "baseline",
            flexWrap: "wrap",
            columnGap: 12,
          }}
        >
          <DesignTitle title={props.title} pinned={!!props.pinTitle} />
          {props.context}
        </View>
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            gap: 2,
            borderRadius: 999,
            backgroundColor: p().group,
          }}
        >
          {props.actions}
        </View>
      </View>
      {props.notices !== "none" && <DesignNotices today={props.notices === "today"} />}
      <View style={{ gap: 20, paddingTop: 10 }}>{props.children}</View>
    </View>
  );
}

export function Note(props: Children & { error?: boolean }) {
  return (
    <DesignText variant="subhead" tone={props.error ? "danger" : "muted"}>
      {props.children}
    </DesignText>
  );
}

/** Quiet supporting copy: methodology notes, footnotes and secondary metadata. */
export function Footnote(props: Children & { testID?: string }) {
  return (
    <DesignText variant="caption" tone="muted" testID={props.testID}>
      {props.children}
    </DesignText>
  );
}

/** Page-level vertical rhythm: generous separation between distinct chapters. */
export function PageStack(props: Children & { testID?: string }) {
  return (
    <View testID={props.testID} style={{ gap: 20 }}>
      {props.children}
    </View>
  );
}

/** Context header for pushed detail routes without a top tab bar. */
export function ContextHeader(props: {
  title: string;
  meta?: string;
  note?: string;
  trailing?: JSX.Element;
}) {
  return (
    <View style={{ gap: 4 }}>
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
        }}
      >
        <View style={{ flex: 1, minWidth: 0 }}>
          <DesignText variant="title">{props.title}</DesignText>
        </View>
        {props.trailing}
      </View>
      {props.meta && <Footnote>{props.meta}</Footnote>}
      {props.note && <Footnote>{props.note}</Footnote>}
    </View>
  );
}

export function SettingsGroup(props: Children & { title?: string }) {
  return (
    <View style={{ gap: 8 }}>
      {props.title && (
        <DesignText variant="label" tone="muted">
          {props.title}
        </DesignText>
      )}
      <FocusBand gap={2}>{props.children}</FocusBand>
    </View>
  );
}

export function Section(props: Children & { title?: string; glass?: boolean }) {
  const content = () => (
    <>
      {props.title && <DesignText variant="headline">{props.title}</DesignText>}
      {props.children}
    </>
  );
  return props.glass ? (
    <Surface>{content()}</Surface>
  ) : (
    <View style={{ gap: 10 }}>{content()}</View>
  );
}

/** Exact strings stay exact: values, decimal fractions and units are styled, never parsed as floats. */
export function Metric(props: {
  label?: string;
  value: string;
  unit?: string;
  caption?: string;
  scale?: "display" | "report" | "lead" | "tile" | "compact";
  labelAfter?: boolean;
  tone?: Tone;
  testID?: string;
  accessibilityLabel?: string;
}) {
  const p = palette();
  // Only style isolated values. Prose, ranges and dates stay untouched.
  const parts = computed(() =>
    /^([+−-]?(?:¥|US\$|HK\$|[A-Z]{3} )?[+−-]?)([0-9,]+)(\.\d+)?( ?(?:kcal|kg|g|%))?$/.exec(
      props.value,
    ),
  );
  const role = computed((): TextRole => {
    const scale = props.scale;
    if (scale === "compact") {
      return "body";
    }
    if (scale === "tile" || !scale) {
      return "figure";
    }
    const width = (windowSize().width - p().gutter * 2) / fontScale();
    const ems = props.value.length * 0.56;
    return ems * Number(textStyle(scale).fontSize) <= width
      ? scale
      : ems * Number(textStyle("lead").fontSize) <= width
        ? "lead"
        : "figure";
  });
  const small = () => role() === "body";
  const duration = computed(() => /^(\d+)(\s*(?:时|h)\s*)(\d+)(\s*(?:分|m))$/.exec(props.value));
  const unitStyle = () => ({
    fontSize: textStyle("caption").fontSize,
    fontWeight: textStyle("caption").fontWeight,
    lineHeight: textStyle(role()).lineHeight,
    letterSpacing: 0,
    color: p().muted,
  });
  const label = () =>
    props.label && (
      <DesignText variant="caption" tone="muted">
        {props.label}
      </DesignText>
    );
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      style={{ flex: 1, minWidth: 0, gap: 3 }}
    >
      {!props.labelAfter && label()}
      <Text
        style={{
          ...textStyle(role()),
          fontVariant: ["tabular-nums"],
          color: toneColor(p(), props.tone ?? "ink"),
        }}
      >
        {parts()?.[1] && (
          <Text style={{ fontSize: small() ? "1em" : "0.66em" }}>{parts()?.[1]}</Text>
        )}
        {duration() ? (
          <>
            {duration()?.[1]}
            <Text style={unitStyle()}>{duration()?.[2]}</Text>
            {duration()?.[3]}
            <Text style={unitStyle()}>{duration()?.[4]}</Text>
          </>
        ) : (
          (parts()?.[2] ?? props.value)
        )}
        {parts()?.[3] && (
          <Text
            style={{ color: small() ? undefined : p().body, fontSize: small() ? "1em" : "0.74em" }}
          >
            {parts()?.[3]}
          </Text>
        )}
        {(props.unit || parts()?.[4]) && (
          <Text style={unitStyle()}>{props.unit ? ` ${props.unit}` : parts()?.[4]}</Text>
        )}
      </Text>
      {props.labelAfter && label()}
      {props.caption && (
        <DesignText variant="caption" tone="muted">
          {props.caption}
        </DesignText>
      )}
    </View>
  );
}

export function Figure(props: { label: string; value: string; caption?: string; large?: boolean }) {
  return (
    <Metric
      label={props.label}
      value={props.value}
      caption={props.caption}
      scale={props.large ? "display" : "tile"}
    />
  );
}

export function Row(props: Children) {
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 10, alignItems: "center" }}>
      {props.children}
    </View>
  );
}

export function Hairline() {
  const p = palette();
  return <View style={{ height: 0.5, backgroundColor: p().line }} />;
}
