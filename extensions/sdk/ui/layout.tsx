import { DesignNotices, DesignSurface } from "naviwealth/native";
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

/** The shared optical material is rendered by the same native primitive as the host. */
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

/** A default composition, not a constraint: extensions can render arbitrary NSH views. */
export function Screen(
  props: Children & {
    title: string;
    context?: JSX.Element;
    actions?: JSX.Element;
    testID?: string;
    notices?: "today" | "none";
  },
) {
  const p = palette();
  return (
    <View testID={props.testID} style={{ paddingHorizontal: p().gutter, paddingTop: 4 }}>
      <View style={{ flexDirection: "row", alignItems: "center", minHeight: p().touch, gap: 8 }}>
        <View
          style={{
            flex: 1,
            minWidth: 0,
            flexDirection: "row",
            alignItems: "baseline",
            flexWrap: "wrap",
            columnGap: 12,
            rowGap: 2,
          }}
        >
          <DesignText variant="largeTitle" fit>
            {props.title}
          </DesignText>
          {props.context}
        </View>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 2 }}>{props.actions}</View>
      </View>
      {props.notices !== "none" && <DesignNotices today={props.notices === "today"} />}
      <View style={{ gap: 16, paddingTop: 4 }}>{props.children}</View>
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
          <Text style={{ fontSize: small() ? "1em" : "0.76em" }}>{parts()?.[1]}</Text>
        )}
        {parts()?.[2] ?? props.value}
        {parts()?.[3] && (
          <Text
            style={{ color: small() ? undefined : p().body, fontSize: small() ? "1em" : "0.74em" }}
          >
            {parts()?.[3]}
          </Text>
        )}
        {(props.unit || parts()?.[4]) && (
          <Text
            style={{
              fontSize: textStyle("caption").fontSize,
              fontWeight: textStyle("caption").fontWeight,
              lineHeight: textStyle(role()).lineHeight,
              letterSpacing: 0,
              color: p().muted,
            }}
          >
            {props.unit ? ` ${props.unit}` : parts()?.[4]}
          </Text>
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
