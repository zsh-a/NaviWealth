import { Scale } from "naviwealth/native";

export interface Palette {
  canvas: string;
  surface: string;
  surface2: string;
  ink: string;
  muted: string;
  faint: string;
  line: string;
  lineStrong: string;
  well: string;
  danger: string;
  dangerSoft: string;
  caution: string;
  cautionSoft: string;
  accentSoft: string;
  accentInk: string;
  action: string;
  actionPressed: string;
  onAction: string;
  positive: string;
  scrim: string;
  glassTop: string;
  glassBottom: string;
  glassRim: string;
  timelineTop: string;
  timelineBottom: string;
  sheetRadius: number;
}

const paletteKeys = {
  canvas: true,
  surface: true,
  surface2: true,
  ink: true,
  muted: true,
  faint: true,
  line: true,
  lineStrong: true,
  well: true,
  danger: true,
  dangerSoft: true,
  caution: true,
  cautionSoft: true,
  accentSoft: true,
  accentInk: true,
  action: true,
  actionPressed: true,
  onAction: true,
  positive: true,
  scrim: true,
  glassTop: true,
  glassBottom: true,
  glassRim: true,
  timelineTop: true,
  timelineBottom: true,
} satisfies Record<Exclude<keyof Palette, "sheetRadius">, true>;

function isPalette(value: unknown): value is Palette {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return false;
  }
  const fields = value as Record<string, unknown>;
  return (
    typeof fields.sheetRadius === "number" &&
    Number.isFinite(fields.sheetRadius) &&
    Object.keys(paletteKeys).every((key) => typeof fields[key] === "string")
  );
}

export function readPalette(dark: boolean): Palette {
  const value = Scale.palette(dark);
  if (!isPalette(value)) {
    throw new Error("invalid_scale_palette");
  }
  return value;
}
