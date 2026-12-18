import { Design, DesignGlyph } from "naviwealth/native";
import { colorScheme, effect, signal, Text } from "nsh";
import type { JSX, TextStyle } from "nsh/types";
import { readPalette } from "../palette";

// Native Rust and TSX resolve the same design roles; feature packages own layout.
const activeTheme = signal("");
let themeSubscribed = false;
function ensureThemeSubscription() {
  if (themeSubscribed) {
    return;
  }
  themeSubscribed = true;
  if (typeof Design.theme === "function") {
    void Design.theme().then((choice) => {
      effect(() => {
        const next = choice();
        if (next) {
          activeTheme.set(next);
        }
      });
    });
  }
}
const palettes = new Map<string, ReturnType<typeof readPalette>>();
export function palette() {
  ensureThemeSubscription();
  return () => {
    const theme = activeTheme();
    const dark = colorScheme() === "dark";
    const key = theme ? `${theme}:${dark}` : "";
    let value = key ? palettes.get(key) : undefined;
    if (!value) {
      value = readPalette(dark);
      const resolved =
        typeof value.theme === "string" && value.theme ? `${value.theme}:${dark}` : key;
      if (resolved) {
        palettes.set(resolved, value);
      }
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
  | "bank";
export type Children = { children?: JSX.Element };
export type Variant = "primary" | "tonal" | "glass" | "ghost" | "quiet";
export type ActionSize = "regular" | "compact";
let typeStyles: Record<TextRole, TextStyle> | undefined;
export function textStyle(role: TextRole): TextStyle {
  typeStyles ??= Design.typography() as Record<TextRole, TextStyle>;
  return typeStyles[role];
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
