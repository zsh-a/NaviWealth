import { Canvas, type CanvasRenderingContext2D, computed, fontScale, signal, View } from "nsh";
import { Button } from "nsh/base";
import type { NaviExtension } from "../index";
import { displayAmount, formatNativeAmount } from "../money";
import { DesignText, palette } from "../ui";
import { pressed } from "../ui/motion";

type Node = NaviExtension.FlowNode & { color?: number; dimmed?: boolean };
type Link = NaviExtension.FlowLink;
type Position = {
  node: Node;
  x: number;
  y: number;
  height: number;
  labelY: number;
  column: number;
};
type Band = {
  from: Position;
  to: Position;
  start: number;
  end: number;
  height: number;
  link: Link;
};
type Size = { width: number; height: number };
const BAR = 6;
const GAP = 8;
const LABEL_GAP = 6;

function layout(columns: Node[][], links: Link[], size: Size, labelHeight: number) {
  const { width, height } = size;
  const totals = columns.map((rows) => rows.reduce((total, row) => total + row.value, 0));
  const scale = Math.min(
    ...columns.map((rows, i) => (height - 12 - GAP * (rows.length - 1)) / Math.max(1, totals[i])),
  );
  const positions = columns.map((rows, column) => {
    let top = (height - (totals[column] * scale + GAP * (rows.length - 1))) / 2;
    const x = width * 0.34 + ((width * 0.32 - BAR) * column) / Math.max(1, columns.length - 1);
    const result = rows.map((node) => {
      const h = node.value * scale;
      const position = {
        node,
        x,
        y: top,
        height: h,
        labelY: top + h / 2 - labelHeight / 2,
        column,
      };
      top += h + GAP;
      return position;
    });
    // Prevent small neighboring slices from hiding each other's label. Geometry
    // retains exact proportions; only labels travel to their nearest free slot.
    result.forEach((row, index) => {
      row.labelY = Math.max(index ? result[index - 1].labelY + labelHeight : 0, row.labelY);
    });
    for (let i = result.length - 1; i >= 0; i--) {
      result[i].labelY = Math.min(
        i === result.length - 1 ? height - labelHeight : result[i + 1].labelY - labelHeight,
        result[i].labelY,
      );
    }
    return result;
  });
  const nodeByKey = new Map(positions.flat().map((row) => [row.node.key, row]));
  // The interior column has independent incoming/outgoing slots; sharing
  // one offset shifts the outgoing bands beyond their nodes.
  const incoming = new Map<string, number>();
  const outgoing = new Map<string, number>();
  const bands: Band[] = [];
  for (const link of links) {
    const from = nodeByKey.get(link.from),
      to = nodeByKey.get(link.to);
    if (!from || !to) {
      continue;
    }
    const start = outgoing.get(link.from) ?? 0,
      end = incoming.get(link.to) ?? 0;
    const height = link.value * scale;
    bands.push({ from, to, start: from.y + start, end: to.y + end, height, link });
    outgoing.set(link.from, start + height);
    incoming.set(link.to, end + height);
  }
  return { positions: positions.flat(), bands };
}
function bandPath(cx: CanvasRenderingContext2D, band: Band) {
  const x1 = band.from.x + BAR,
    x2 = band.to.x,
    mid = (x1 + x2) / 2;
  cx.beginPath();
  cx.moveTo(x1, band.start);
  cx.bezierCurveTo(mid, band.start, mid, band.end, x2, band.end);
  cx.lineTo(x2, band.end + band.height);
  cx.bezierCurveTo(
    mid,
    band.end + band.height,
    mid,
    band.start + band.height,
    x1,
    band.start + band.height,
  );
  cx.closePath();
}
function shortLabel(label: string) {
  const chars = Array.from(label);
  return chars.length > 12 ? `${chars.slice(0, 11).join("")}…` : label;
}

/** A multi-column positive flow. Draw exact relative ribbon widths and keep
 * accessible, independent node controls; tapping a ribbon selects its target. */
export function FlowChart(props: {
  label: string;
  currency: string;
  columns: Node[][];
  links: Link[];
  onNodePress: (key: string) => void;
  onLinkPress?: (link: Link) => void;
}) {
  const p = palette();
  const width = signal(0);
  const labelHeight = () => Math.max(44, 46 * fontScale());
  // Keep the intermediate node label below the plot instead of covering
  // either incoming or outgoing ribbon tap targets.
  const interior = () => props.columns.slice(1, -1).flat();
  const height = () =>
    Math.max(208, Math.max(...props.columns.map((column) => column.length)) * labelHeight() + 12);
  const model = computed(() =>
    layout(props.columns, props.links, { width: width(), height: height() }, labelHeight()),
  );
  const color = (node: Node) => p().allocation[(node.color ?? 0) % p().allocation.length];
  const value = (node: Node) =>
    formatNativeAmount(Math.round(node.value).toString(), props.currency);
  const visibleValue = (node: Node) =>
    displayAmount(Math.round(node.value).toString(), props.currency);
  return (
    <View style={{ gap: 2 }}>
      <View
        testID="extension-sankey"
        style={{ height: height(), position: "relative" }}
        onLayout={(e) => width.set(e.bounds.size.width)}
      >
        <Canvas
          testID="allocation-flow-canvas"
          accessibilityLabel={props.label}
          style={{ width: "100%", height: "100%" }}
          draw={(cx) => {
            for (const band of model().bands) {
              const dimmed = band.from.node.dimmed || band.to.node.dimmed;
              bandPath(cx, band);
              cx.fillStyle = color(band.to.node);
              cx.globalAlpha = dimmed ? 0.12 : 0.36;
              cx.fill();
            }
            for (const row of model().positions) {
              cx.globalAlpha = row.node.dimmed ? 0.3 : 1;
              cx.fillStyle = color(row.node);
              cx.fillRect(row.x, row.y, BAR, Math.max(1, row.height));
            }
            cx.globalAlpha = 1;
          }}
          onPress={(event) => {
            for (const band of model().bands) {
              const x1 = band.from.x + BAR,
                x2 = band.to.x;
              if (event.position.x < x1 || event.position.x > x2) {
                continue;
              }
              // Solve the monotonic Bézier x curve used to paint the ribbon.
              // Both control points have midpoint x, and y travels smoothly
              // between the source and target. No native hover is required.
              const fraction = (event.position.x - x1) / (x2 - x1);
              let lo = 0,
                hi = 1;
              for (let n = 0; n < 14; n++) {
                const t = (lo + hi) / 2;
                const x = 1.5 * t - 1.5 * t * t + t * t * t;
                if (x < fraction) {
                  lo = t;
                } else {
                  hi = t;
                }
              }
              const t = (lo + hi) / 2;
              const y = band.start + (band.end - band.start) * (3 * t * t - 2 * t * t * t);
              if (event.position.y >= y && event.position.y <= y + band.height) {
                if (props.onLinkPress) {
                  props.onLinkPress(band.link);
                } else {
                  props.onNodePress(band.to.node.key);
                }
                break;
              }
            }
          }}
        />
        {model()
          .positions.filter((row) => row.column === 0 || row.column === props.columns.length - 1)
          .map((row) => (
            <Button
              testID={`allocation-node-${row.node.key}`}
              accessibilityLabel={`${row.node.label} · ${value(row.node)}`}
              onPress={() => props.onNodePress(row.node.key)}
              activeStyle={pressed("row")}
              style={{
                position: "absolute",
                top: row.labelY,
                height: labelHeight(),
                left: row.column === 0 ? 0 : row.x,
                width: row.column === 0 ? row.x + BAR : width() - row.x,
                justifyContent: "center",
                alignItems: row.column === 0 ? "flex-end" : "flex-start",
                paddingRight: row.column === 0 ? BAR + LABEL_GAP : 0,
                paddingLeft: row.column === props.columns.length - 1 ? BAR + LABEL_GAP : 0,
                backgroundColor: "transparent",
                gap: 1,
              }}
            >
              <DesignText variant="caption" tone={row.node.dimmed ? "muted" : "ink"}>
                {shortLabel(row.node.label)}
              </DesignText>
              <DesignText variant="caption" tone="muted">
                {visibleValue(row.node)}
              </DesignText>
            </Button>
          ))}
      </View>
      {interior().length > 0 && (
        <View style={{ flexDirection: "row", flexWrap: "wrap", justifyContent: "center", gap: 8 }}>
          {interior().map((node) => (
            <Button
              testID={`allocation-node-${node.key}`}
              accessibilityLabel={`${node.label} · ${value(node)}`}
              onPress={() => props.onNodePress(node.key)}
              style={{ minHeight: 44, alignItems: "center", justifyContent: "center", gap: 1 }}
            >
              <DesignText variant="caption" tone={node.dimmed ? "muted" : "ink"}>
                {node.label}
              </DesignText>
              <DesignText variant="caption" tone="muted">
                {visibleValue(node)}
              </DesignText>
            </Button>
          ))}
        </View>
      )}
    </View>
  );
}
