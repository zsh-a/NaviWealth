import { AssetActions } from "naviwealth-sdk/assets/ui";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignText,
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
  View,
} from "nsh";
import { Button } from "nsh/base";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import { Move, quote, rowStyle, SecurityName, Shape, subtitle, title } from "./watchlist";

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
            <DesignText variant="label" tone={selected() ? "accent" : "muted"}>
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
type Slide = { offset: AnimatedNode; quotes: boolean };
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
        <View accessibilityElementsHidden={props.quotes} style={{ width: "100%", flexShrink: 0 }}>
          {props.position}
        </View>
        <View
          accessibilityElementsHidden={!props.quotes}
          style={{
            width: "100%",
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
  const label = () =>
    [
      title(props.row),
      subtitle(props.row, true, props.hidden),
      ...(props.hidden
        ? [value()]
        : props.quotes
          ? [tr("最新价"), quote(props.row), props.row.quote_day, tr("总成本"), cost()]
          : [value(), gain()]),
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
      <SecurityName row={props.row} held hidden={props.hidden} />
      <If when={!props.hidden} else={<DesignText variant="callout">{value()}</DesignText>}>
        <Metrics
          offset={props.offset}
          quotes={props.quotes}
          position={
            <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
              <If when={fontScale() <= 1.15 && (props.row.recent?.length ?? 0) > 1}>
                <Shape row={props.row} />
              </If>
              <View style={column}>
                <DesignText variant="callout" numeric>
                  {value()}
                </DesignText>
                <If when={gain()} else={<Move row={props.row} today={props.today} />}>
                  {(text) => (
                    <DesignText
                      variant="caption"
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
  count: number;
  today: string;
  hidden: boolean;
  order: Order;
  changeOrder: (order: Order) => void;
}) {
  const action = AssetActions();
  const p = palette();
  const quotes = signal(false);
  const width = signal(1);
  const x = createAnimatedValue(0);
  const offset = computed(() =>
    x.interpolate({ inputRange: [-width(), 0], outputRange: [-width(), 0] }),
  );
  const enabled = () => !props.hidden && props.count > 0;
  let dragged = false;
  const settle = (next: boolean) => {
    if (next !== quotes()) {
      selectionHaptic();
    }
    quotes.set(next);
    const target = next ? -width() : 0;
    if (reduceMotion()) {
      x.set(target);
    } else {
      void x.timing(target, { duration: 190, easing: "easeOut" });
    }
  };
  effect(() => {
    if (!enabled()) {
      quotes.set(false);
      x.set(0);
    }
  });
  return (
    <View
      onLayout={(event) => {
        const size = (event.bounds.size.width * metricsWidth) / 100;
        if (size > 0 && size !== width()) {
          width.set(size);
          x.set(quotes() ? -size : 0);
        }
      }}
      pan={enabled() ? { x } : undefined}
      panActivation={
        enabled()
          ? { activeOffsetX: 12, failOffsetY: 9, direction: quotes() ? "right" : "left" }
          : undefined
      }
      onTouchStartCapture={() => {
        dragged = false;
      }}
      onPanStart={() => {
        dragged = true;
      }}
      onPanEnd={(event) => {
        const dx = event.translation.x * (quotes() ? 1 : -1);
        const flip = !event.cancelled && dx >= width() * 0.23;
        settle(flip ? !quotes() : quotes());
      }}
    >
      <If when={enabled()}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 6, minHeight: p().touch }}>
          <Button
            testID="holding-metrics-toggle"
            accessibilityLabel={quotes() ? tr("查看持仓盈亏") : tr("查看行情和成本")}
            onPress={() => {
              if (!dragged) {
                settle(!quotes());
              }
            }}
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
            <DesignText variant="label" tone="muted">
              {quotes() ? tr("行情") : tr("持仓")}
            </DesignText>
            <View style={{ flexDirection: "row", gap: 3 }}>
              {[false, true].map((page) => (
                <View
                  style={{
                    height: 4,
                    width: quotes() === page ? 12 : 4,
                    borderRadius: 2,
                    backgroundColor: quotes() === page ? p().accent : p().lineStrong,
                  }}
                />
              ))}
            </View>
          </Button>
          <Metrics
            quotes={quotes()}
            offset={offset()}
            position={
              props.count > 1 ? (
                <HoldingOrder
                  order={props.order}
                  changeOrder={(key) => {
                    if (!dragged) {
                      props.changeOrder(key);
                    }
                  }}
                />
              ) : (
                <View style={{ alignItems: "flex-end" }}>
                  <DesignText variant="label" tone="muted">
                    {tr("市值")}
                  </DesignText>
                </View>
              )
            }
            market={[tr("最新价"), tr("总成本")].map((text) => (
              <View style={column}>
                <DesignText variant="label" tone="muted">
                  {text}
                </DesignText>
              </View>
            ))}
          />
        </View>
      </If>
      <ContinuousList
        items={props.holdings.items()}
        keyExtractor={(item) => item.id}
        resource={props.holdings}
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
              quotes={quotes()}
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
    </View>
  );
}
