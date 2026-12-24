import { Design, DesignGlyph } from "naviwealth/native";
import { colorScheme, effect, signal, Text } from "nsh";
import type { JSX, TextStyle } from "nsh/types";
import { readPalette } from "../palette";

// Native Rust and TSX resolve the same design roles; feature packages own layout.
const activePalette = signal("");
let subscribed = false;
function ensurePaletteSubscription() {
  if (subscribed) {
    return;
  }
  subscribed = true;
  // Store extensions can also run on API 4 hosts with a fixed material.
  const changes = typeof Design.paletteKey === "function" ? Design.paletteKey() : Design.theme?.();
  void changes?.then((choice) => {
    effect(() => activePalette.set(choice()));
  });
}

const palettes = new Map<string, ReturnType<typeof readPalette>>();
export function palette() {
  ensurePaletteSubscription();
  return () => {
    const id = activePalette();
    const dark = colorScheme() === "dark";
    const cached = id && palettes.get(`${id}:${dark}`);
    if (cached) {
      return cached;
    }
    const value = readPalette(dark);
    const resolved = value.paletteKey ?? value.theme;
    if (resolved) {
      palettes.set(`${resolved}:${dark}`, value);
    }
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
/** Match the native field height and inset; numeric inputs keep units outside. */
export function fieldStyle(colors: ReturnType<typeof readPalette>, numeric = false) {
  return {
    ...textStyle("body"),
    minHeight: 48,
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: 12,
    backgroundColor: colors.track,
    color: colors.ink,
    placeholderColor: colors.muted,
    caretColor: colors.accentInk,
    ...(numeric ? { textAlign: "right" as const, fontVariant: ["tabular-nums" as const] } : {}),
  };
}
export function toneColor(p: ReturnType<typeof readPalette>, tone: Tone) {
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
