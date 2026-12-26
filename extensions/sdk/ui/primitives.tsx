import { Design, DesignGlyph } from "naviwealth/native";
import { type Accessor, colorScheme, signal, Text } from "nsh";
import type { JSX, TextStyle } from "nsh/types";
import { type Palette, readPalette } from "../palette";

// Subscribe once per module. The host key changes with both theme and effects.
const key = signal<Accessor<string> | null>(null);
const palettes = new Map<string, Palette>();
let subscribed = false;

export function palette() {
  if (!subscribed) {
    subscribed = true;
    void Design.paletteKey().then(key.set);
  }
  return () => {
    const id = key()?.();
    const dark = colorScheme() === "dark";
    const cached = id && palettes.get(`${id}:${dark}`);
    if (cached) {
      return cached;
    }
    const value = readPalette(dark);
    palettes.set(`${value.paletteKey}:${dark}`, value);
    return value;
  };
}

export type TextRole =
  | "display"
  | "report"
  | "lead"
  | "largeTitle"
  | "title"
  | "figure"
  | "headline"
  | "amount"
  | "body"
  | "callout"
  | "subhead"
  | "label"
  | "caption";
export type Tone =
  | "ink"
  | "muted"
  | "body"
  | "accent"
  | "positive"
  | "danger"
  | "gain"
  | "loss"
  | "caution"
  | "faint"
  | "onAction"
  | "canvas";
export type IconName =
  | "calendar"
  | "eye"
  | "eye-off"
  | "plus"
  | "search"
  | "import"
  | "settings"
  | "chevron"
  | "back"
  | "wallet"
  | "card"
  | "meal"
  | "scale"
  | "chart"
  | "bell"
  | "clock"
  | "sparkle"
  | "send"
  | "filter"
  | "info"
  | "close"
  | "more"
  | "photo"
  | "check"
  | "pencil"
  | "trash"
  | "bank";
export type Children = { children?: JSX.Element };
export type Variant = "primary" | "tonal" | "glass" | "ghost" | "quiet";
export type ActionSize = "regular" | "compact";
let typeStyles: Record<TextRole, TextStyle> | undefined;
export function textStyle(role: TextRole): TextStyle {
  typeStyles ??= Design.typography() as Record<TextRole, TextStyle>;
  return typeStyles[role];
}
export function toneColor(p: Palette, tone: Tone) {
  return tone === "accent" ? p.accentInk : p[tone];
}
export function DesignText(
  props: Children & {
    variant?: TextRole;
    tone?: Tone;
    testID?: string;
    accessibilityLabel?: string;
    numeric?: boolean;
    /** Keep one line, shrinking up to a quarter before truncating (CJK titles never orphan a glyph). */
    fit?: boolean;
  },
) {
  const p = palette();
  return (
    <Text
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      adjustsFontSizeToFit={props.fit}
      minimumFontScale={props.fit ? 0.75 : undefined}
      style={{
        ...textStyle(props.variant ?? "body"),
        color: toneColor(p(), props.tone ?? "ink"),
        ...(props.numeric ? { fontVariant: ["tabular-nums"] as ["tabular-nums"] } : {}),
        ...(props.fit ? { numberOfLines: 1, maxWidth: "100%" as const } : {}),
      }}
    >
      {props.children}
    </Text>
  );
}

export function DesignIcon(props: { icon: IconName; size?: number; tone?: Tone }) {
  return <DesignGlyph name={props.icon} size={props.size ?? 20} tone={props.tone ?? "ink"} />;
}
