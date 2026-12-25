import { AssetActions } from "naviwealth-sdk/assets/ui";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignText,
  glassStyle,
  Hairline,
  palette,
  pressed,
  selectionHaptic,
} from "naviwealth-sdk/ui";
import {
  type AnimatedNode,
  computed,
  createAnimatedValue,
  effect,
  fontScale,
  type JSX,
  reduceMotion,
  signal,
  untracked,
  View,
  windowSize,
} from "nsh";
import { Button } from "nsh/base";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import {
  Move,
  quote,
  rowStyle,
  SecurityName,
  Shape,
  securityDescription,
  title,
} from "./watchlist";

type Holding = NaviExtension.PortfolioHolding;
export type Order = NonNullable<Extract<NaviExtension.Query, { type: "portfolio" }>["order"]>;

function HoldingOrder(props: { order: Order; changeOrder: (order: Order) => void }) {
  const p = palette();
  const metrics = [
    { key: "value", label: tr("市值") },
    { key: "gain", label: tr("浮盈") },
    { key: "return", label: tr("盈亏率") },
  ] as const;
  return (
    <View
      testID="extension-control-holding-order"
      style={{ flexDirection: "row", alignItems: "center" }}
    >
      {metrics.map(({ key, label }) => {
        const ascending = `${key}-asc` as const;
        const selected = () => props.order === key || props.order === ascending;
        const direction = () => (props.order === ascending ? tr("升序") : tr("降序"));
        return (
          <Button
            testID={`extension-control-holding-order-${key}`}
            accessibilityLabel={`${tr("持仓排序")}: ${label}${selected() ? ` · ${direction()}` : ""}`}
            accessibilityState={{ selected: selected() }}
            onPress={() => props.changeOrder(props.order === key ? ascending : key)}
            activeStyle={pressed("row")}
            style={{
              minHeight: p().touch,
              flex: 1,
              alignItems: "flex-end",
              justifyContent: "center",
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="subhead" tone={selected() ? "accent" : "muted"}>
              {label}
              {selected() ? (props.order === ascending ? " ↑" : " ↓") : ""}
            </DesignText>
          </Button>
        );
      })}
    </View>
  );
}

// A single native translation keeps the header and every loaded page aligned.
type Slide = { offset: AnimatedNode };
const metricsWidth = 64;
const column = { flex: 1, minWidth: 0, alignItems: "flex-end", gap: 3 } as const;

function Metrics(props: Slide & { position: JSX.Element; market: JSX.Element }) {
  return (
    <View style={{ width: `${metricsWidth}%`, overflow: "hidden" }}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          transform: [{ translateX: props.offset }],
        }}
      >
        <View style={{ width: "100%", flexShrink: 0, paddingLeft: 6 }}>{props.position}</View>
        <View
          style={{
            width: "100%",
            paddingLeft: 12,
            flexShrink: 0,
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
          }}
        >
          {props.market}
        </View>
      </View>
    </View>
  );
}

function HoldingRow(
  props: Slide & { row: Holding; index: number; today: string; hidden: boolean; open: () => void },
) {
  const movement = useMovement();
  const value = () =>
    props.hidden ? "••••" : displayAmount(props.row.value_minor, props.row.currency);
  const cost = () => displayAmount(props.row.cost_minor, props.row.currency);
  const gain = () => {
    const row = props.row;
    if (row.unrealized_minor === null) {
      return null;
    }
    return [
      displayAmount(row.unrealized_minor, row.currency, true),
      row.unrealized_tenths === null ? null : percentTenths(row.unrealized_tenths),
    ]
      .filter(Boolean)
      .join(" · ");
  };
  // Give wide numbers the sparkline's space before reducing legibility.
  const crowded = () => {
    const characters = Math.max(value().length, gain()?.length ?? 0);
    return characters * 8 * fontScale() + 68 > ((windowSize().width - 40) * metricsWidth) / 100;
  };
  const label = () =>
    [
      title(props.row),
      securityDescription(props.row, true, props.hidden),
      ...(props.hidden
        ? [value()]
        : [
            value(),
            gain(),
            tr("最新价"),
            quote(props.row),
            props.row.quote_day,
            tr("总成本"),
            cost(),
          ]),
    ]
      .filter(Boolean)
      .join(" · ");
  return (
    <Button
      testID={`extension-action-holding-${props.index}`}
      accessibilityLabel={label()}
      onPress={props.open}
      activeStyle={pressed("row")}
      style={{ ...rowStyle, gap: 6, backgroundColor: "transparent" }}
    >
      <SecurityName row={props.row} held />
      <If when={!props.hidden} else={<DesignText variant="callout">{value()}</DesignText>}>
        <Metrics
          offset={props.offset}
          position={
            <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
              <If when={!crowded() && fontScale() <= 1.15 && (props.row.recent?.length ?? 0) > 1}>
                <Shape row={props.row} />
              </If>
              <View style={column}>
                <DesignText variant="body" numeric>
                  {value()}
                </DesignText>
                <If when={gain()} else={<Move row={props.row} today={props.today} />}>
                  {(text) => (
                    <DesignText
                      variant="subhead"
                      numeric
                      tone={movement(props.row.unrealized_minor)}
                    >
                      {text()}
                    </DesignText>
                  )}
                </If>
              </View>
            </View>
          }
          market={
            <>
              <View style={column}>
                <DesignText variant="callout" numeric>
                  {quote(props.row)}
                </DesignText>
                <Move row={props.row} today={props.today} />
              </View>
              <View style={column}>
                <DesignText variant="callout" numeric>
                  {cost()}
                </DesignText>
              </View>
            </>
          }
        />
      </If>
    </Button>
  );
}

export function Holdings(props: {
  holdings: AssetPages<Holding>;
  summary: boolean;
  stickyTop: number;
  position: number;
  move: (position: number) => void;
  count: number;
  today: string;
  hidden: boolean;
  order: Order;
  changeOrder: (order: Order) => void;
}) {
  const action = AssetActions();
  const p = palette();
  // React only to the resting position. The native graph drives every frame.
  const progress = () => props.position;
  const width = signal(1);
  const x = createAnimatedValue(0);
  const offset = computed(() =>
    x.interpolate({ inputRange: [-width(), 0], outputRange: [-width(), 0] }),
  );
  const enabled = () => !props.hidden && props.count > 0;
  let dragged = false;
  // Fade the edge in only while values pass under the pinned name column.
  const edge = computed(() =>
    x.interpolate({
      inputRange: [-width(), -width() * 0.9, -width() * 0.1, 0],
      outputRange: [0, 1, 1, 0],
    }),
  );
  const indicator = computed(() =>
    x.interpolate({ inputRange: [-width(), 0], outputRange: [16, 0] }),
  );
  const jump = () => {
    if (dragged) {
      return;
    }
    selectionHaptic();
    const next = progress() < 0.5 ? 1 : 0;
    props.move(next);
    const target = -next * width();
    if (reduceMotion()) {
      x.set(target);
    } else {
      void x.timing(target, { duration: 190, easing: "easeOut" });
    }
  };

  async function release(position: number, velocity: number) {
    const span = width();
    const bounded = Math.max(-span, Math.min(0, position));
    if (bounded !== position || reduceMotion() || Math.abs(velocity) < 80) {
      props.move(-bounded / span);
      x.set(bounded);
      return;
    }
    const result = await x.decay({ velocity, clamp: [-span, 0], deceleration: 0.994 });
    if (result.finished) {
      const end = await x.getValue();
      if (enabled() && width() === span) {
        props.move(Math.max(0, Math.min(1, -end / span)));
      }
    }
  }
  effect(() => {
    if (enabled()) {
      x.set(-untracked(progress) * width());
    } else {
      x.set(0);
    }
  });
  return (
    <View
      onLayout={(event) => {
        const size = (event.bounds.size.width * metricsWidth) / 100;
        if (size > 0 && size !== width()) {
          width.set(size);
          x.set(-progress() * size);
        }
      }}
      pan={enabled() ? { x } : undefined}
      panActivation={enabled() ? { activeOffsetX: 10, failOffsetY: 9 } : undefined}
      onTouchStartCapture={() => {
        dragged = false;
      }}
      onPanStart={() => {
        dragged = true;
      }}
      onPanEnd={(event) => {
        const position = event.value?.x ?? -progress() * width() + event.translation.x;
        void release(position, event.cancelled ? 0 : event.velocity.x);
      }}
    >
      <If when={enabled() && !(props.summary && props.count === 1)}>
        <View
          style={{
            position: "sticky",
            top: props.stickyTop,
            zIndex: 2,
            ...glassStyle(p(), "pinned"),
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            minHeight: p().touch,
          }}
        >
          <Button
            testID="holding-metrics-toggle"
            accessibilityLabel={progress() >= 0.5 ? tr("查看持仓盈亏") : tr("查看行情和成本")}
            accessibilityValue={{ text: `${Math.round(progress() * 100)}%` }}
            onPress={jump}
            activeStyle={pressed("row")}
            style={{
              flex: 1,
              minHeight: p().touch,
              flexDirection: "row",
              alignItems: "center",
              gap: 6,
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="subhead" tone="muted">
              {tr("标的")}
            </DesignText>
            <View
              style={{ width: 32, height: 3, borderRadius: 2, backgroundColor: p().lineStrong }}
            >
              <View
                style={{
                  width: 16,
                  height: 3,
                  borderRadius: 2,
                  backgroundColor: p().accent,
                  transform: [{ translateX: indicator() }],
                }}
              />
            </View>
          </Button>
          <Metrics
            offset={offset()}
            position={
              props.count > 1 ? (
                <HoldingOrder
                  order={props.order}
                  changeOrder={(key) => {
                    if (!dragged) {
                      selectionHaptic();
                      props.changeOrder(key);
                    }
                  }}
                />
              ) : (
                <View style={{ alignItems: "flex-end" }}>
                  <DesignText variant="subhead" tone="muted">
                    {tr("市值")}
                  </DesignText>
                </View>
              )
            }
            market={[tr("最新价"), tr("总成本")].map((text) => (
              <View style={column}>
                <DesignText variant="subhead" tone="muted">
                  {text}
                </DesignText>
              </View>
            ))}
          />
        </View>
      </If>
      <ContinuousList
        items={props.summary ? props.holdings.items().slice(0, 3) : props.holdings.items()}
        keyExtractor={(item) => item.id}
        resource={props.summary ? undefined : props.holdings}
        autoLoad={false}
        testID="holdings"
      >
        {(item, index) => (
          <View>
            {index() > 0 && <Hairline />}
            <HoldingRow
              row={item()}
              index={index()}
              today={props.today}
              hidden={props.hidden}
              offset={offset()}
              open={() => {
                if (!dragged) {
                  action({ type: "open-holding", id: item().id });
                }
              }}
            />
          </View>
        )}
      </ContinuousList>
      <If when={enabled()}>
        <View
          accessibilityElementsHidden
          style={{
            position: "absolute",
            top: 0,
            bottom: 0,
            right: `${metricsWidth}%`,
            width: 1,
            backgroundColor: p().lineStrong,
            opacity: edge(),
            pointerEvents: "none",
          }}
        />
      </If>
    </View>
  );
}
