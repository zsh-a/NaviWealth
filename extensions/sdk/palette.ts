import { Design } from "naviwealth/native";
import type { ViewStyle } from "nsh/types";

export type GlassRole =
  | "focus"
  | "content"
  | "pending"
  | "header"
  | "pinned"
  | "pinnedEdge"
  | "date"
  | "toolbar";

export interface Palette {
  theme?: string;
  paletteKey?: string;
  canvas: string;
  surface: string;
  surface2: string;
  ink: string;
  body: string;
  muted: string;
  faint: string;
  line: string;
  lineStrong: string;
  well: string;
  danger: string;
  dangerSoft: string;
  caution: string;
  cautionSoft: string;
  accent: string;
  accentSoft: string;
  accentInk: string;
  action: string;
  actionPressed: string;
  onAction: string;
  positive: string;
  /** A rise in price, value or P&L (red, mainland convention). */
  gain: string;
  /** A fall in price, value or P&L (green). */
  loss: string;
  moneyMark: string;
  mealMark: string;
  bodyMark: string;
  eventMark: string;
  scrim: string;
  group: string;
  glass?: Partial<Record<GlassRole, ViewStyle>>;
  lens: string;
  positiveSoft: string;
  track: string;
  allocation: readonly string[];
  sheetRadius: number;
  cardRadius: number;
  gutter: number;
  cardInset: number;
  touch: number;
}

const paletteKeys = {
  canvas: true,
  surface: true,
  surface2: true,
  ink: true,
  body: true,
  muted: true,
  faint: true,
  line: true,
  lineStrong: true,
  well: true,
  danger: true,
  dangerSoft: true,
  caution: true,
  cautionSoft: true,
  accent: true,
  accentSoft: true,
  accentInk: true,
  action: true,
  actionPressed: true,
  onAction: true,
  positive: true,
  gain: true,
  loss: true,
  moneyMark: true,
  mealMark: true,
  bodyMark: true,
  eventMark: true,
  scrim: true,
  group: true,
  lens: true,
  positiveSoft: true,
  track: true,
} satisfies Record<
  Exclude<
    keyof Palette,
    | "glass"
    | "theme"
    | "paletteKey"
    | "sheetRadius"
    | "cardRadius"
    | "gutter"
    | "cardInset"
    | "touch"
    | "allocation"
  >,
  true
>;

function isPalette(value: unknown): value is Palette {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return false;
  }
  const fields = value as Record<string, unknown>;
  return (
    ["sheetRadius", "cardRadius", "gutter", "cardInset", "touch"].every(
      (key) => typeof fields[key] === "number" && Number.isFinite(fields[key]),
    ) &&
    Array.isArray(fields.allocation) &&
    fields.allocation.length === 6 &&
    fields.allocation.every((item) => typeof item === "string") &&
    Object.keys(paletteKeys).every((key) => typeof fields[key] === "string")
  );
}

export function readPalette(dark: boolean): Palette {
  const value = Design.palette(dark);
  if (!isPalette(value)) {
    throw new Error("invalid_design_palette");
  }
  return value;
}
