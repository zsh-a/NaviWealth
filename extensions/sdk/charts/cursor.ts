import { computed } from "nsh";
import { dragHaptic } from "../ui/haptics";

/** Only the owner stores a day. Resolve it again after pagination; an explicit
 * reading of the last sample is distinct from following the live quote. */
export function useChartCursor<T extends { day: string }>(options: {
  rows: () => readonly T[];
  day: () => string | null | undefined;
  change: (day: string | null) => void;
  latestIndex?: () => number;
}) {
  const { rows, day, change } = options;
  const byDay = computed(() => new Map(rows().map((row, i) => [row.day, i])));
  const latest = computed(options.latestIndex ?? (() => rows().length - 1));
  const inspectedIndex = computed(() => byDay().get(day() ?? ""));
  const index = computed(() => inspectedIndex() ?? latest());
  const inspected = computed(() => rows()[inspectedIndex() ?? -1]);
  const point = computed(() => rows()[index()]);
  const tick = dragHaptic();
  function select(i: number) {
    const row = rows()[i];
    if (!row || row.day === day()) {
      return;
    }
    if (i !== index()) {
      tick();
    }
    change(row.day);
  }
  function step(delta: number) {
    select(index() + delta);
  }
  function reset() {
    change(null);
  }
  return {
    byDay,
    index,
    inspected,
    point,
    select,
    step,
    reset,
    historical: () => index() !== latest(),
  };
}
