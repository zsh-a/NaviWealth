import { computed } from "nsh";

/** Numeric values are chart coordinates only; the caller owns each exact label. */
export type ChartPoint = {
  day: string;
  value: number | null;
  amount: string | null;
  comparison?: number;
  marker?: "saved" | "latest" | "event";
};
export type TrendProps = {
  label: string;
  /** A static chart's height; compact charts default to 72 and others to 112. */
  height?: number;
  points: ChartPoint[];
  compact?: boolean;
  sparse?: boolean;
  health?: boolean;
  /** Daily observations need at least three measurements before drawing a curve. */
  observations?: boolean;
  connect_observed?: boolean;
  reference?: { value: number; label: string; amount?: string };
};
export type Row = ChartPoint & { x: number };
export type Observed = Row & { value: number };

function plotModel(
  points: ChartPoint[],
  sparse: boolean,
  connectObserved: boolean,
  observations: boolean,
  reference?: number,
) {
  const rows: Row[] = points.map((point, index) => ({
    ...point,
    x: sparse ? Date.parse(point.day) / 86_400_000 : index,
  }));
  const observed = rows.filter((row): row is Observed => row.value !== null);
  const isolated = observations && observed.length < 3;
  const segments: Observed[][] = [];
  let run: Observed[] = [];
  for (const row of rows) {
    if (row.value !== null) {
      if (isolated) {
        segments.push([row as Observed]);
      } else {
        run.push(row as Observed);
      }
    } else if (!connectObserved && run.length) {
      segments.push(run);
      run = [];
    }
  }
  if (run.length) {
    segments.push(run);
  }
  const first = rows[0]?.x ?? 0;
  const last = rows.at(-1)?.x ?? first;
  const xPad = Math.max(0.15, (last - first) * 0.025);
  const xDomain: [number, number] =
    first === last ? [first - 1, last + 1] : [first - xPad, last + xPad];
  const low = observed.reduce<Observed | undefined>(
    (best, row) => (!best || row.value < best.value ? row : best),
    undefined,
  );
  const high = observed.reduce<Observed | undefined>(
    (best, row) => (!best || row.value > best.value ? row : best),
    undefined,
  );
  const overlay: Observed[] = [];
  const lines: Observed[][] = [];
  for (const [i, row] of rows.entries()) {
    if (row.comparison === undefined) {
      continue;
    }
    const point = { ...row, value: row.comparison };
    const previous = rows[i - 1];
    if (previous?.comparison === undefined) {
      lines.push([]);
    }
    lines[lines.length - 1].push(point);
    overlay.push(point);
  }
  const min = Math.min(
    low?.value ?? 0,
    reference ?? low?.value ?? 0,
    ...overlay.map((r) => r.value),
  );
  const max = Math.max(
    high?.value ?? 0,
    reference ?? high?.value ?? 0,
    ...overlay.map((r) => r.value),
  );
  const yPad =
    max === min ? Math.max(Math.abs(min) * 0.01, 0.001) : (max - min) * (isolated ? 0.48 : 0.1);
  const yDomain: [number, number] = [min - yPad, max + yPad];
  return { rows, lines, observed, segments, xDomain, yDomain, low, high };
}
/** Pagination can return a fresh array of the same exact series. Do not
 * invalidate native geometry or rebuild the mark children in that case. */
export function usePlotModel(props: TrendProps) {
  const points = computed(() => props.points, {
    equals: (previous, next) =>
      previous === next ||
      (previous.length === next.length &&
        previous.every((point, index) => {
          const other = next[index];
          return (
            point.day === other.day &&
            point.value === other.value &&
            point.amount === other.amount &&
            point.marker === other.marker &&
            point.comparison === other.comparison
          );
        })),
  });
  const reference = computed(() => props.reference?.value);
  return computed(() =>
    plotModel(
      points(),
      !!props.sparse,
      !!props.connect_observed,
      !!props.observations,
      reference(),
    ),
  );
}
export type Model = ReturnType<typeof plotModel>;
// Dense indices and sparse civil dates share the same ascending x axis.
// Choose the earlier observation on a tie, including at a missing value.
export function nearestRow(
  rows: readonly { x: number }[],
  xDomain: [number, number],
  fraction: number,
) {
  const x = xDomain[0] + fraction * (xDomain[1] - xDomain[0]);
  let low = 0;
  let high = rows.length - 1;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (rows[mid].x < x) {
      low = mid + 1;
    } else {
      high = mid;
    }
  }
  return low > 0 && x - rows[low - 1].x <= rows[low].x - x ? low - 1 : low;
}
