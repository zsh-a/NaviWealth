import { chartStroke } from "naviwealth-sdk/charts/panel";
import { chartMillionths, formatMillionths } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { palette } from "naviwealth-sdk/ui";
import type { CanvasRenderingContext2D } from "nsh";
import { tr } from "./i18n";

type Sample = NaviExtension.ValuationSample;
export type PriceMark = NaviExtension.HoldingMark;
type Colors = ReturnType<ReturnType<typeof palette>>;

export const PRICE_HEIGHT = 224;
export const VOLUME_HEIGHT = 40;
const GAP = 14;
/** Bars shown first, and the limits of a pinch. */
export const BARS = 45;
export const MIN_BARS = 15;
export const MAX_BARS = 120;

/** Only coordinates are floats. Every printed price comes from `sample`. */
export type Row = {
  sample: Sample;
  index: number;
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
};

export function priceRows(samples: readonly Sample[], candles: boolean): Row[] | null {
  const rows: Row[] = [];
  for (const [index, sample] of samples.entries()) {
    const bar = candles ? sample.bar : null;
    const close = chartMillionths(sample.price_scaled);
    const open = bar ? chartMillionths(bar.open_scaled) : close;
    const high = bar ? chartMillionths(bar.high_scaled) : close;
    const low = bar ? chartMillionths(bar.low_scaled) : close;
    if (close === null || open === null || high === null || low === null) {
      return null;
    }
    rows.push({
      sample,
      index,
      time: Date.parse(sample.day) / 86_400_000,
      open,
      high,
      low,
      close,
      volume: Number(bar?.volume ?? 0),
    });
  }
  return rows.length ? rows : null;
}

const exact = (row: Row, side: "high" | "low") =>
  formatMillionths(row.sample.bar?.[`${side}_scaled`] ?? row.sample.price_scaled, true);

/** Round steps, so an axis never repeats an observed price. */
function ticks(low: number, high: number) {
  const raw = (high - low) / 3;
  const unit = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5].find((n) => n * unit >= raw) ?? 10) * unit;
  const digits = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  const result: { value: number; label: string }[] = [];
  for (let n = Math.ceil(low / step); n * step <= high; n++) {
    const [whole, fraction] = (n * step).toFixed(digits).split(".");
    result.push({
      value: n * step,
      label: whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + (fraction ? `.${fraction}` : ""),
    });
  }
  return result;
}

export type Frame = {
  rows: Row[];
  candles: boolean;
  /** Right edge and width of the window, counted in bars. */
  right: number;
  slots: number;
  /** Plot width without the price axis. */
  width: number;
  cost: string | null;
};

export function frame(input: Frame) {
  const { rows, candles, right, slots, width } = input;
  const visible = candles
    ? rows.slice(Math.max(0, Math.floor(right - slots)), Math.ceil(right))
    : rows;
  const slot = width / slots;
  const first = rows[0].time;
  const days = rows[rows.length - 1].time - first || 1;
  const x = (row: Row) =>
    candles
      ? width - (right - row.index - 0.5) * slot
      : 6 + ((row.time - first) / days) * (width - 12);
  const high = visible.reduce((a, b) => (b.high > a.high ? b : a));
  const low = visible.reduce((a, b) => (b.low < a.low ? b : a));
  // The cost may widen the scale, never flatten the price into a line.
  const reach = high.high === low.low ? low.low * 0.1 : high.high - low.low;
  const paid = input.cost === null ? null : chartMillionths(input.cost);
  const cost =
    paid !== null && paid >= low.low - reach * 0.5 && paid <= high.high + reach * 0.5 ? paid : null;
  const bottom = Math.min(low.low, cost ?? low.low);
  const top = Math.max(high.high, cost ?? high.high);
  const pad = top === bottom ? Math.max(top * 0.01, 0.000001) : (top - bottom) * 0.12;
  const from = bottom - pad;
  const to = top + pad;
  const volume = candles ? Math.max(...visible.map((row) => row.volume)) : 0;
  const price = volume > 0 ? PRICE_HEIGHT : PRICE_HEIGHT + GAP + VOLUME_HEIGHT;
  const y = (value: number) => ((to - value) / (to - from)) * price;
  return { visible, slot, x, y, high, low, cost, volume, price, ticks: ticks(from, to) };
}
export type Drawn = ReturnType<typeof frame>;

const BADGES: Record<PriceMark["kind"], { label: string; tone: "accent" | "caution" | "body" }> = {
  opening: { label: tr("买"), tone: "accent" },
  buy: { label: tr("买"), tone: "accent" },
  sell: { label: tr("卖"), tone: "caution" },
  dividend: { label: tr("息"), tone: "body" },
  split: { label: tr("拆"), tone: "body" },
  consolidation: { label: tr("合"), tone: "body" },
  bonus: { label: tr("送"), tone: "body" },
};

/** Room for the longest price of the loaded bars, so panning never moves it. */
export function axisWidth(rows: Row[], scale: number): number {
  const longest = rows.reduce((n, row) => Math.max(n, exact(row, "high").length), 0);
  return Math.max(44, longest * 6.2 * scale + 10);
}

export function dateLabel(sample: Sample, months: boolean): string {
  return (months ? sample.day.slice(0, 7) : sample.day.slice(5)).replace(/-/g, "/");
}

const within = (at: number, height: number) => at >= 0 && at <= height;

export function draw(
  cx: CanvasRenderingContext2D,
  input: Frame & {
    drawn: Drawn;
    colors: Colors;
    scale: number;
    total: number;
    marks: readonly PriceMark[];
    /** The newest price, unless later bars are not loaded. */
    last: Row | null;
    price: string;
    selected: Row | null;
    months: boolean;
    /** Leave the middle of the date row to the button that sits there. */
    middle: boolean;
  },
) {
  const { drawn, colors, width, candles, scale, selected } = input;
  const { visible, slot, x, y, price } = drawn;
  const size = 10 * scale;
  const plot = PRICE_HEIGHT + GAP + VOLUME_HEIGHT;
  const line = (x1: number, y1: number, x2: number, y2: number, color: string, dash?: number[]) => {
    cx.strokeStyle = color;
    cx.setLineDash(dash ?? []);
    cx.beginPath();
    cx.moveTo(x1, y1);
    cx.lineTo(x2, y2);
    cx.stroke();
    cx.setLineDash([]);
  };
  const type = (text: string, at: number, top: number, color: string, align: "left" | "right") => {
    cx.fillStyle = color;
    cx.textAlign = align;
    cx.fillText(text, at, top);
  };
  cx.font = `500 ${size}px sans-serif`;
  cx.fontVariantNumeric = "tabular-nums";
  cx.textBaseline = "middle";
  cx.lineWidth = chartStroke.grid;
  const newest = chartMillionths(input.price);
  // Beside its own bar the newest price always shows, at the edge if beyond it.
  const lastY =
    input.last && newest !== null && (visible.includes(input.last) || within(y(newest), price))
      ? Math.max(0, Math.min(price, y(newest)))
      : null;
  const readY = selected ? y(selected.close) : null;
  for (const tick of drawn.ticks) {
    const top = y(tick.value);
    line(0, top, width, top, colors.line);
    const covered = [lastY, readY].some((at) => at !== null && Math.abs(at - top) < size * 1.5);
    if (!covered && top > size && top < price - size / 2) {
      type(tick.label, input.total, top, colors.muted, "right");
    }
  }

  cx.save();
  cx.beginPath();
  cx.rect(0, 0, width, plot);
  cx.clip();
  if (candles) {
    const body = Math.max(1, slot * 0.68);
    for (const row of visible) {
      const at = x(row);
      const ink =
        row.close === row.open ? colors.muted : row.close > row.open ? colors.gain : colors.loss;
      cx.fillStyle = ink;
      const top = y(Math.max(row.open, row.close));
      const bottom = y(Math.min(row.open, row.close));
      // In monochrome, rising candles are hollow and falling candles solid.
      if (colors.gain === colors.loss && row.close > row.open && body > 2 && bottom - top > 2) {
        cx.fillRect(at - 0.5, y(row.high), 1, top - y(row.high));
        cx.fillRect(at - 0.5, bottom, 1, y(row.low) - bottom);
        cx.strokeStyle = ink;
        cx.beginPath();
        cx.rect(at - body / 2, top, body, bottom - top);
        cx.stroke();
      } else {
        cx.fillRect(at - 0.5, y(row.high), 1, Math.max(1, y(row.low) - y(row.high)));
        cx.fillRect(at - body / 2, top, body, Math.max(1, bottom - top));
      }
      if (drawn.volume > 0 && row.volume > 0) {
        const tall = Math.max(1, (row.volume / drawn.volume) * VOLUME_HEIGHT);
        cx.globalAlpha = 0.5;
        cx.fillRect(at - body / 2, plot - tall, body, tall);
        cx.globalAlpha = 1;
      }
    }
  } else {
    const trace = () => {
      cx.beginPath();
      for (const [i, row] of visible.entries()) {
        if (i === 0) {
          cx.moveTo(x(row), y(row.close));
        } else {
          cx.lineTo(x(row), y(row.close));
        }
      }
    };
    const fade = cx.createLinearGradient(0, 0, 0, price);
    fade.addColorStop(0, `${colors.accent.slice(0, 7)}24`);
    fade.addColorStop(1, `${colors.accent.slice(0, 7)}00`);
    trace();
    cx.lineTo(x(visible[visible.length - 1]), price);
    cx.lineTo(x(visible[0]), price);
    cx.closePath();
    cx.fillStyle = fade;
    cx.fill();
    trace();
    cx.strokeStyle = colors.accent;
    cx.lineWidth = chartStroke.line;
    cx.lineJoin = "round";
    cx.stroke();
    cx.lineWidth = chartStroke.grid;
  }

  if (drawn.cost !== null) {
    const top = y(drawn.cost);
    line(0, top, width, top, colors.caution, [5, 3]);
    const label = tr("成本 %{price}", { price: formatMillionths(input.cost ?? "0", true) });
    const wide = cx.measureText(label).width + 4;
    // Below the line when one of the window's extremes is named above it.
    const crowded = ([drawn.high, drawn.low] as const).some((row, i) => {
      const named = y(i === 0 ? row.high : row.low);
      return x(row) < wide && named < top + size * 0.4 && named > top - size * 2.2;
    });
    const at = crowded ? top + size : top - size * 0.8;
    // Bars pass behind the label, not through it.
    cx.fillStyle = colors.canvas;
    cx.globalAlpha = 0.8;
    cx.fillRect(0, at - size * 0.7, wide, size * 1.4);
    cx.globalAlpha = 1;
    type(label, 0, at, colors.caution, "left");
  }
  // The window's own extremes, named on the bar that made them.
  for (const [row, side] of [
    [drawn.high, "high"],
    [drawn.low, "low"],
  ] as const) {
    if (side === "low" && drawn.low.low === drawn.high.high) {
      continue;
    }
    const at = x(row);
    const top = y(row[side]);
    const left = at > width / 2;
    line(at, top, left ? at - 16 : at + 16, top, colors.muted);
    type(exact(row, side), left ? at - 19 : at + 19, top, colors.ink, left ? "right" : "left");
  }
  const badge = 13 * scale;
  const taken = new Set<string>();
  for (const mark of input.marks) {
    // A trade between two observations sits on the first one that follows it.
    const row = visible.find((item) => item.sample.day >= mark.day);
    if (!row || mark.day < (visible[0].sample.bucket?.first ?? visible[0].sample.day)) {
      continue;
    }
    const below = mark.kind === "opening" || mark.kind === "buy";
    if (taken.has(`${row.index}:${below}`)) {
      continue;
    }
    taken.add(`${row.index}:${below}`);
    const { label, tone } = BADGES[mark.kind];
    const top = below
      ? Math.min(price - badge, y(row.low) + 5)
      : Math.max(0, y(row.high) - badge - 5);
    cx.fillStyle =
      tone === "accent" ? colors.accent : tone === "caution" ? colors.caution : colors.bodyMark;
    cx.beginPath();
    cx.roundRect(x(row) - badge / 2, top, badge, badge, 3);
    cx.fill();
    cx.fillStyle = colors.canvas;
    cx.textAlign = "center";
    cx.font = `600 ${9 * scale}px sans-serif`;
    cx.fillText(label, x(row), top + badge / 2);
    cx.font = `500 ${size}px sans-serif`;
  }
  if (selected) {
    cx.lineWidth = chartStroke.cursor;
    line(x(selected), 0, x(selected), plot, colors.ink, [3, 3]);
    line(0, readY ?? 0, width, readY ?? 0, colors.ink, [3, 3]);
    cx.fillStyle = colors.canvas;
    cx.beginPath();
    cx.arc(x(selected), readY ?? 0, 5, 0, Math.PI * 2);
    cx.fill();
    cx.fillStyle = colors.ink;
    cx.beginPath();
    cx.arc(x(selected), readY ?? 0, 3, 0, Math.PI * 2);
    cx.fill();
  }
  cx.restore();

  const tag = (value: string, top: number, solid: boolean) => {
    const tall = size * 1.7;
    const at = Math.max(tall / 2, Math.min(price - tall / 2, top));
    cx.beginPath();
    cx.roundRect(width + 1, at - tall / 2, input.total - width - 1.5, tall, 4);
    cx.fillStyle = solid ? colors.ink : colors.canvas;
    cx.fill();
    if (!solid) {
      cx.strokeStyle = colors.ink;
      cx.lineWidth = 0.8;
      cx.stroke();
      cx.lineWidth = chartStroke.grid;
    }
    type(
      formatMillionths(value, true),
      input.total - 4,
      at,
      solid ? colors.canvas : colors.ink,
      "right",
    );
  };
  if (input.last && lastY !== null) {
    const from = visible.includes(input.last) ? x(input.last) : 0;
    line(from, lastY, width, lastY, colors.muted, [2, 3]);
    if (!selected || Math.abs((readY ?? 0) - lastY) > size * 1.7) {
      tag(input.price, lastY, false);
    }
  }
  if (selected && readY !== null) {
    tag(selected.sample.price_scaled, readY, true);
  }

  const dateY = plot + size * 1.3;
  const half = (input.months ? 24 : 18) * scale;
  let edge = -1;
  for (const [n, fraction] of [0.12, 0.5, 0.88].entries()) {
    if (n === 1 && !input.middle) {
      continue;
    }
    const near = visible.reduce((a, b) =>
      Math.abs(x(a) - fraction * width) <= Math.abs(x(b) - fraction * width) ? a : b,
    );
    const at = Math.max(half, Math.min(width - half, x(near)));
    if (at - half <= edge) {
      continue;
    }
    edge = at + half + 6;
    cx.fillStyle = colors.muted;
    cx.textAlign = "center";
    cx.fillText(dateLabel(near.sample, input.months), at, dateY);
  }
}
