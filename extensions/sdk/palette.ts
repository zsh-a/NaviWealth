import { Design } from "naviwealth/native";
import type { ViewStyle } from "nsh/types";

const colors = [
  "canvas",
  "surface",
  "surface2",
  "ink",
  "body",
  "muted",
  "faint",
  "line",
  "lineStrong",
  "well",
  "danger",
  "dangerSoft",
  "caution",
  "cautionSoft",
  "accent",
  "accentSoft",
  "accentInk",
  "action",
  "actionPressed",
  "onAction",
  "positive",
  // Mainland market convention: rises are red, falls green.
  "gain",
  "loss",
  "moneyMark",
  "mealMark",
  "bodyMark",
  "eventMark",
  "scrim",
  "group",
  "lens",
  "positiveSoft",
  "track",
] as const;
const sizes = ["sheetRadius", "cardRadius", "gutter", "cardInset", "touch"] as const;
const surfaces = [
  "focus",
  "content",
  "pending",
  "header",
  "pinned",
  "pinnedEdge",
  "date",
  "toolbar",
] as const;

export type Palette = Record<(typeof colors)[number], string> &
  Record<(typeof sizes)[number], number> & {
    paletteKey: string;
    allocation: readonly string[];
    glass: Record<(typeof surfaces)[number], ViewStyle>;
  };

function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function isPalette(value: unknown): value is Palette {
  if (!isObject(value)) {
    return false;
  }
  const { paletteKey, allocation, glass } = value;
  return (
    typeof paletteKey === "string" &&
    paletteKey.length > 0 &&
    colors.every((key) => typeof value[key] === "string") &&
    sizes.every((key) => typeof value[key] === "number" && Number.isFinite(value[key])) &&
    Array.isArray(allocation) &&
    allocation.length === 6 &&
    allocation.every((item) => typeof item === "string") &&
    isObject(glass) &&
    surfaces.every((role) => isObject(glass[role]))
  );
}

export function readPalette(dark: boolean): Palette {
  const value = Design.palette(dark);
  if (!isPalette(value)) {
    throw new Error("invalid_design_palette");
  }
  return value;
}
