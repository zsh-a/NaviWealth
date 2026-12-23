import { formatMillionths } from "naviwealth-sdk/assets/money";
import { nearestRow } from "naviwealth-sdk/assets/trend";
import { Caption } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, dragHaptic, palette, seriesSelection } from "naviwealth-sdk/ui";
import {
  Canvas,
  cleanup,
  computed,
  fontScale,
  type GestureResponderEvent,
  reduceMotion,
  signal,
  View,
} from "nsh";
import { tr } from "./i18n";
import {
  axisWidth,
  BARS,
  draw,
  frame,
  MAX_BARS,
  MIN_BARS,
  PRICE_HEIGHT,
  type PriceMark,
  priceRows,
  VOLUME_HEIGHT,
} from "./price-canvas";

const EDGE = 20;
const scale = () => Math.min(1.3, fontScale());
export const plotHeight = () => PRICE_HEIGHT + 14 + VOLUME_HEIGHT + 24 * scale();
const clamp = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));

/** Candles move with the finger: drag to pan, pinch to zoom, hold to read.
 * A line shows its whole range, so a drag reads it directly. */
export function PricePlot(props: {
  data: NaviExtension.ValuationSeriesResult;
  /** The day being read; none while the newest price leads. */
  selected: string | null;
  marks: readonly PriceMark[];
  cost: string | null;
  /** The newest price, which can be ahead of the newest bar. */
  price: string | null;
  pending: boolean;
  pick: (day: string | null) => void;
  /** Load the bars around a day, as the window nears the end of these. */
  load: (day: string | null) => void;
}) {
  const colors = palette();
  const tick = dragHaptic();
  const width = signal(0);
  const candles = () => props.data.mode !== "line";
  const rows = computed(() => priceRows(props.data.points, candles()));
  const count = () => rows()?.length ?? 0;
  const byDay = computed(() => new Map(rows()?.map((row) => [row.sample.day, row.index])));
  // The window is held to a day, so newly loaded bars never shift it.
  const key = () => `${props.data.mode}:${props.data.period}`;
  const anchor = seriesSelection<{ day: string; offset: number } | null>(key, null);
  const bars = seriesSelection(key, BARS);
  const gutter = computed(() => axisWidth(rows() ?? [], scale()));
  const plot = () => Math.max(1, width() - gutter());
  const slots = () => clamp(bars(), MIN_BARS, Math.max(MIN_BARS, count()));
  const right = () => {
    const held = anchor();
    const index = held ? byDay().get(held.day) : undefined;
    return held && index !== undefined
      ? clamp(index + held.offset, Math.min(slots(), count()), count())
      : count();
  };
  const input = computed(() => {
    const all = rows();
    return all && width() > 0
      ? {
          rows: all,
          candles: candles(),
          right: right(),
          slots: slots(),
          width: plot(),
          cost: props.cost,
        }
      : null;
  });
  const drawn = computed(() => {
    const value = input();
    return value && frame(value);
  });
  const selected = () => rows()?.[byDay().get(props.selected ?? "") ?? -1] ?? null;
  const moved = () => anchor() !== null || selected() !== null;

  function move(to: number) {
    const all = rows();
    if (!all) {
      return;
    }
    const wide = slots();
    const next = clamp(to, Math.min(wide, all.length), all.length);
    const last = all[all.length - 1].sample;
    if (next >= all.length && !last.next) {
      anchor.set(null);
    } else {
      const index = clamp(Math.floor(next), 0, all.length - 1);
      anchor.set({ day: all[index].sample.day, offset: next - index });
    }
    const earlier = next - wide < EDGE && all[0].sample.previous;
    const later = all.length - next < EDGE && last.next;
    if (!props.pending && (earlier || later)) {
      props.load(all[clamp(Math.round(next - wide / 2), 0, all.length - 1)].sample.day);
    }
  }
  function read(at: number) {
    const all = rows();
    const value = drawn();
    if (!all || !value) {
      return;
    }
    const shown = value.visible.map((row) => ({ x: value.x(row), row }));
    const day = shown[nearestRow(shown, [0, 1], at)].row.sample.day;
    if (day !== props.selected) {
      tick();
      props.pick(day);
    }
  }
  function step(by: number) {
    const all = rows();
    const next = all?.[(selected()?.index ?? count() - 1) + by];
    if (!next) {
      return;
    }
    if (candles() && (next.index >= right() || next.index < right() - slots())) {
      move(by < 0 ? next.index + slots() : next.index + 1);
    }
    props.pick(next.sample.day);
  }
  function latest() {
    stop();
    props.pick(null);
    anchor.set(null);
    bars.set(BARS);
    props.load(null);
  }

  let gesture: "read" | "pan" | "pinch" | null = null;
  let held = false;
  let dragged = false;
  let velocity = 0;
  let sampled = { x: 0, at: 0 };
  let from = { x: 0, right: 0, bars: 0, distance: 1 };
  let gliding = 0;
  function stop() {
    gliding++;
  }
  cleanup(stop);
  function begin(e: GestureResponderEvent) {
    const [a, b] = e.touches;
    if (candles() && a && b) {
      gesture = "pinch";
      from = {
        x: (a.locationX + b.locationX) / 2,
        right: right(),
        bars: slots(),
        distance: Math.max(1, Math.hypot(a.pageX - b.pageX, a.pageY - b.pageY)),
      };
    } else {
      gesture = held || !candles() ? "read" : "pan";
      from = { x: e.locationX, right: right(), bars: slots(), distance: 1 };
      velocity = 0;
      sampled = { x: e.locationX, at: Date.now() };
    }
  }
  function follow(e: GestureResponderEvent) {
    const [a, b] = e.touches;
    const two = candles() && !!a && !!b;
    if (gesture === null || (gesture === "pinch") !== two) {
      // A finger joined or left: carry on from where the window is now.
      begin(e);
      return;
    }
    if (gesture === "read") {
      read(e.locationX);
    } else if (gesture === "pan") {
      move(from.right - ((e.locationX - from.x) * from.bars) / plot());
      const now = Date.now();
      if (now > sampled.at) {
        const speed = ((e.locationX - sampled.x) * 1000) / (now - sampled.at);
        velocity = velocity * 0.4 + speed * 0.6;
        sampled = { x: e.locationX, at: now };
      }
    } else {
      const distance = Math.max(1, Math.hypot(a.pageX - b.pageX, a.pageY - b.pageY));
      const middle = (a.locationX + b.locationX) / 2;
      const next = clamp(
        (from.bars * from.distance) / distance,
        MIN_BARS,
        Math.min(MAX_BARS, Math.max(MIN_BARS, count())),
      );
      // The bar between the fingers stays between them.
      const focus = from.right - (1 - from.x / plot()) * from.bars;
      bars.set(next);
      move(focus + (1 - middle / plot()) * next);
    }
  }
  function glide() {
    // A finger that stopped before lifting leaves the window where it is.
    if (reduceMotion() || Date.now() - sampled.at > 80 || Math.abs(velocity) < 120) {
      return;
    }
    const run = ++gliding;
    let speed = (velocity * slots()) / plot();
    let at = right();
    let previous: number | null = null;
    const next = (now: number) => {
      if (run !== gliding) {
        return;
      }
      const elapsed = previous === null ? 16 : Math.min(64, now - previous);
      previous = now;
      at -= (speed * elapsed) / 1000;
      speed *= Math.exp(-elapsed / 260);
      move(at);
      if (Math.abs(speed) > 1 && at > slots() && at < count()) {
        requestAnimationFrame(next);
      }
    };
    requestAnimationFrame(next);
  }

  return (
    <If when={rows()} else={<Caption text={tr("价格超出绘图精度，请按日期查看原值。")} />}>
      <View
        testID="price-plot"
        style={{ height: plotHeight(), position: "relative" }}
        onLayout={(e) => width.set(e.bounds.size.width)}
      >
        <Canvas
          accessibilityElementsHidden
          style={{ width: "100%", height: "100%" }}
          draw={(cx) => {
            const value = input();
            const shape = drawn();
            if (!value || !shape) {
              return;
            }
            const last = value.rows[value.rows.length - 1];
            draw(cx, {
              ...value,
              drawn: shape,
              colors: colors(),
              scale: scale(),
              total: width(),
              marks: props.marks,
              last: last.sample.next ? null : last,
              price: props.price ?? last.sample.price_scaled,
              selected: selected(),
              months:
                props.data.mode === "month" ||
                shape.visible[shape.visible.length - 1].time - shape.visible[0].time > 330,
              middle: !moved(),
            });
          }}
        />
        <View
          testID="price-inspector"
          focusable
          accessible
          accessibilityLabel={candles() ? tr("K 线") : tr("价格走势")}
          accessibilityValue={{
            text: (() => {
              const row = selected() ?? rows()?.at(-1);
              return row
                ? `${row.sample.day} · ${formatMillionths(row.sample.price_scaled)}`
                : undefined;
            })(),
          }}
          accessibilityActions={[
            { name: "previous-day", label: tr("前一个") },
            { name: "next-day", label: tr("后一个") },
          ]}
          onAccessibilityAction={({ actionName }) => step(actionName === "next-day" ? 1 : -1)}
          onKeyDown={(e) => {
            if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
              step(e.key === "ArrowLeft" ? -1 : 1);
            }
          }}
          style={{ position: "absolute", top: 0, bottom: 0, left: 0, right: 0 }}
          onTouchStart={() => {
            stop();
            if (gesture === null) {
              dragged = false;
            }
          }}
          onPress={(e) => {
            // A finger that moved the chart did not point at a bar.
            if (dragged) {
              return;
            }
            if (selected()) {
              props.pick(null);
            } else {
              read(e.position.x);
            }
          }}
          onLongPress={(e) => {
            if (dragged) {
              return;
            }
            held = true;
            read(e.position.x);
          }}
          onStartShouldSetResponder={(e) => candles() && e.touches.length > 1}
          onMoveShouldSetResponder={(e, g) =>
            (candles() && e.touches.length > 1) ||
            (Math.abs(g.dx) > 4 && (held || Math.abs(g.dx) > Math.abs(g.dy) * 1.5))
          }
          onResponderTerminationRequest={() => false}
          onResponderGrant={(e) => {
            dragged = true;
            begin(e);
            if (gesture === "read") {
              read(e.locationX);
            }
            return true;
          }}
          onResponderMove={follow}
          onResponderRelease={() => {
            if (gesture === "pan") {
              glide();
            }
            gesture = null;
            held = false;
          }}
          onResponderTerminate={() => {
            gesture = null;
            held = false;
          }}
          onTouchEnd={() => {
            if (gesture === null) {
              held = false;
            }
          }}
        />
        <If when={moved()}>
          <View
            style={{
              position: "absolute",
              left: 0,
              width: plot(),
              bottom: 12 * scale() - 24,
              alignItems: "center",
              pointerEvents: "box-none",
            }}
          >
            <Action
              id="price-reset"
              label={tr("回到最新")}
              variant="quiet"
              size="compact"
              run={latest}
            />
          </View>
        </If>
      </View>
    </If>
  );
}
