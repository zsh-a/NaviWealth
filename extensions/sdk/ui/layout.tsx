import { Design, DesignNotices, DesignSurface, DesignTitle } from "naviwealth/native";
import { computed, fontScale, platform, signal, Text, View, windowSize } from "nsh";
import type { JSX } from "nsh/types";
import type { PageTab } from "../contracts/scope";
import type { GlassRole, Palette } from "../palette";
import { duration } from "./motion";
import {
  type Children,
  DesignText,
  palette,
  type TextRole,
  type Tone,
  textStyle,
  toneColor,
} from "./primitives";

/** The material belongs on the sticky view, not a child that scrolls under it. */
export function glassStyle(p: Palette, role: GlassRole) {
  if (platform.os === "android" && Number(platform.version) < 31) {
    if (role === "header" || role === "pinned" || role === "date") {
      return { backgroundColor: p.canvas };
    }
  }
  // Independently installed Store panels also run on the first API 4 hosts.
  return p.glass?.[role] ?? { backgroundColor: p.group };
}

/** True once content passes under the tab's pinned header. Older hosts have
 * no such signal, so their header keeps one finish throughout. */
export function useReading(tab?: PageTab) {
  if (!tab || typeof Design.reading !== "function") {
    return () => false;
  }
  const current = computed(async () => Design.reading(tab));
  return () => current()?.() ?? false;
}

/** Fades rows out below a pinned header. Its parent must be the sticky view. */
export function PinnedEdge(props: { visible: boolean }) {
  const p = palette();
  return (
    <View
      accessibilityElementsHidden
      style={{
        ...p().glass?.pinnedEdge,
        pointerEvents: "none",
        position: "absolute",
        top: "100%",
        left: 0,
        right: 0,
        height: 12,
        opacity: props.visible ? 1 : 0,
        transitionProperty: "opacity",
        transitionDuration: duration("control"),
      }}
    />
  );
}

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

export function Stack(props: Children & { testID?: string; gap?: number }) {
  return (
    <View testID={props.testID} style={{ gap: props.gap ?? 10 }}>
      {props.children}
    </View>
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
        ...glassStyle(p(), "focus"),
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
    /** A control with its own track, beside the toolbar rather than in it. */
    control?: JSX.Element;
    actions?: JSX.Element;
    testID?: string;
    pinTitle?: boolean;
    /** The main tab whose scroll position drives the pinned header. */
    tab?: PageTab;
    /** The header's height, for a control pinned directly below it. */
    onHeaderHeight?: (height: number) => void;
    notices?: "none";
  },
) {
  const p = palette();
  const reading = useReading(props.pinTitle ? props.tab : undefined);
  return (
    <View testID={props.testID} style={{ paddingHorizontal: p().gutter, paddingTop: 4 }}>
      <View
        onLayout={(e) => props.onHeaderHeight?.(e.bounds.size.height)}
        style={{
          flexDirection: "row",
          alignItems: "center",
          minHeight: p().touch,
          gap: 8,
          position: props.pinTitle ? "sticky" : "relative",
          top: 0,
          zIndex: 2,
          ...glassStyle(p(), reading() ? "pinned" : "header"),
          transitionProperty: "background-color",
          transitionDuration: duration("control"),
          marginHorizontal: -p().gutter,
          paddingHorizontal: p().gutter,
        }}
      >
        {props.pinTitle && <PinnedEdge visible={reading()} />}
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
        {props.control}
        {props.actions && (
          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 2,
              borderRadius: 999,
              ...glassStyle(p(), "toolbar"),
            }}
          >
            {props.actions}
          </View>
        )}
      </View>
      {props.notices !== "none" && <DesignNotices today={false} />}
      <View style={{ gap: 24, paddingTop: 12 }}>{props.children}</View>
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
    <View testID={props.testID} style={{ gap: 24 }}>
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
  const p = palette();
  return (
    <View style={{ gap: 8 }}>
      {props.title && (
        <DesignText variant="label" tone="muted">
          {props.title}
        </DesignText>
      )}
      <View
        style={{
          ...glassStyle(p(), "content"),
          marginHorizontal: -8,
          paddingHorizontal: 12,
          paddingVertical: 4,
          borderRadius: 16,
          gap: 2,
        }}
      >
        {props.children}
      </View>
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
  const measured = signal(0);
  const role = computed((): TextRole => {
    const scale = props.scale;
    if (scale === "compact") {
      return "body";
    }
    const preferred = !scale || scale === "tile" ? "figure" : scale;
    const match = parts();
    if (!match) {
      return preferred;
    }
    // The enclosing tile may use only half the screen. Size the same runs
    // that Text draws below, including the smaller sign, currency and cents.
    const width = (measured() || windowSize().width - p().gutter * 2) / fontScale();
    const ems =
      match[1].length * 0.42 +
      match[2].replace(/,/g, "").length * 0.61 +
      (match[2].split(",").length - 1) * 0.32 +
      (match[3]?.length ?? 0) * 0.44;
    const unitWidth = (props.unit || match[4] || "").length * 8;
    const roles: TextRole[] = ["display", "report", "lead", "figure", "headline", "amount"];
    return (
      roles
        .slice(roles.indexOf(preferred))
        .find((r) => ems * Number(textStyle(r).fontSize) + unitWidth <= width) ?? "body"
    );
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
      onLayout={(e) => measured.set(e.bounds.size.width)}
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
          <Text style={{ fontSize: small() ? "1em" : "0.60em" }}>{parts()?.[1]}</Text>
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
          <Text style={{ fontSize: small() ? "1em" : "0.70em" }}>{parts()?.[3]}</Text>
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
