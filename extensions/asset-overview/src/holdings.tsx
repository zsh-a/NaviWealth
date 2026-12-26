import { AssetActions } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import {
  displayAmount,
  displayPrice,
  formatMillionths,
  percentTenths,
  priceChange,
} from "naviwealth-sdk/money";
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
  untracked,
  View,
} from "nsh";
import { Button } from "nsh/base";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import { quote, rowStyle, SecurityName, securityDescription, title } from "./watchlist";

type Holding = NaviExtension.PortfolioHolding;
export type Order = NonNullable<Extract<NaviExtension.Query, { type: "portfolio" }>["order"]>;

type Field = Order["field"];
const labels = {
  value: tr("市值"),
  gain: tr("浮盈"),
  return: tr("盈亏率"),
  daily: tr("今日盈亏"),
  price: tr("最新价"),
  quantity: tr("数量"),
  "unit-cost": tr("单位成本"),
  cost: tr("总成本"),
  weight: tr("持仓占比"),
  dividends: tr("累计分红"),
  lifetime: tr("累计盈亏"),
} satisfies Record<Field, string>;

export function readOrder(input: NaviExtension.Json | undefined): Order {
  if (
    input &&
    typeof input === "object" &&
    !Array.isArray(input) &&
    typeof input.field === "string" &&
    Object.hasOwn(labels, input.field)
  ) {
    return { field: input.field as Field, ascending: input.ascending === true };
  }
  return { field: "value", ascending: false };
}

const fields = (Object.keys(labels) as Field[]).filter((key) => key !== "return");
type Cell = { text: string; detail?: string; signed?: string | null };

function cells(row: Holding, today: string): Cell[] {
  const m = row.metrics;
  const native = row.currency;
  const unit = m?.currency ?? native;
  const amount = (minor: string | null | undefined) =>
    minor == null ? "—" : displayAmount(minor, unit, true);
  const price = row.price_scaled;
  const change =
    price && row.previous_close ? priceChange(row.previous_close.price_scaled, price) : null;
  const text: Record<Exclude<Field, "return">, Cell> = {
    value: {
      text:
        m?.value_minor == null
          ? displayAmount(row.value_minor, native)
          : displayAmount(m.value_minor, unit),
    },
    gain: {
      text:
        m?.gain_minor == null && row.unrealized_minor !== null
          ? displayAmount(row.unrealized_minor, native, true)
          : amount(m?.gain_minor),
      detail: row.unrealized_tenths !== null ? percentTenths(row.unrealized_tenths) : undefined,
      signed: row.unrealized_minor,
    },
    daily: { text: amount(m?.daily_minor), signed: m?.daily_minor },
    price: {
      text: m?.adjusted_price_scaled ? displayPrice(m.adjusted_price_scaled, native) : quote(row),
      detail: m?.adjusted_price_scaled
        ? tr("份额折算")
        : row.quote_day !== null && row.quote_day !== today
          ? civilDate(row.quote_day)
          : row.quote_source === "manual"
            ? tr("手动")
            : change?.percent,
    },
    quantity: { text: formatMillionths(row.quantity_scaled, true) },
    "unit-cost": { text: m?.average_scaled ? displayPrice(m.average_scaled, native) : "—" },
    cost: { text: displayAmount(row.cost_minor, native) },
    weight: {
      text:
        m?.weight_tenths == null ? "—" : percentTenths(String(m.weight_tenths)).replace("+", ""),
    },
    dividends: { text: m ? displayAmount(m.dividends_minor, native) : "—" },
    lifetime: { text: amount(m?.lifetime_minor), signed: m?.lifetime_minor },
  };
  return fields.map((field) => text[field]);
}

type Grid = {
  viewport: number;
  offset: AnimatedNode;
  columns: { field: Field; width: number; opacity: AnimatedNode }[];
};

/** Header and body use the very same columns and native animation graph.
 * Fade out a cut-off figure before its sign disappears behind the name. */
function Strip(props: { grid: Grid; render: (key: Field, index: number) => JSX.Element }) {
  return (
    <View style={{ width: props.grid.viewport, overflow: "hidden" }}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          transform: [{ translateX: props.grid.offset }],
        }}
      >
        <Each of={props.grid.columns} key={(col) => col.field}>
          {(column, i) => (
            <View
              style={{
                width: column().width,
                flexShrink: 0,
                alignItems: "flex-end",
                opacity: column().opacity,
                paddingLeft: 8,
                gap: 1,
              }}
            >
              {props.render(column().field, i())}
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

function Heading(props: { field: Field; order: Order; sort?: (order: Order) => void }) {
  const render = (field: Field) => {
    const chosen = () => props.order.field === field;
    const direction = () => (props.order.ascending ? tr("升序") : tr("降序"));
    return (
      <Button
        testID={`extension-control-holding-order-${field}`}
        accessibilityLabel={`${tr("持仓排序")}: ${labels[field]}${chosen() ? ` · ${direction()}` : ""}`}
        accessibilityState={{ selected: chosen() }}
        disabled={!props.sort}
        onPress={() => props.sort?.({ field, ascending: chosen() && !props.order.ascending })}
        activeStyle={pressed("row")}
        style={{
          minHeight: 44,
          flex: 1,
          alignItems: "flex-end",
          justifyContent: "center",
          backgroundColor: "transparent",
        }}
      >
        <DesignText fit variant="subhead" tone={props.sort && chosen() ? "accent" : "muted"}>
          {field === "return" ? "%" : labels[field]}
          {props.sort && chosen() ? (props.order.ascending ? " ↑" : " ↓") : ""}
        </DesignText>
      </Button>
    );
  };
  return (
    <View style={{ width: "100%", flexDirection: "row", alignItems: "center", gap: 2 }}>
      {render(props.field)}
      <If when={props.field === "gain" && !!props.sort}>{render("return")}</If>
    </View>
  );
}

function HoldingRow(props: {
  grid: Grid;
  row: Holding;
  index: number;
  today: string;
  hidden: boolean;
  open: () => void;
}) {
  const movement = useMovement();
  const values = computed(() => (props.hidden ? [] : cells(props.row, props.today)));
  const label = () =>
    [
      title(props.row),
      securityDescription(props.row, true, props.hidden),
      ...(props.hidden
        ? ["••••"]
        : values().flatMap((cell, i) => [labels[fields[i]], cell.text, cell.detail])),
    ]
      .filter(Boolean)
      .join(" · ");
  return (
    <Button
      testID={`extension-action-holding-${props.index}`}
      accessibilityLabel={label()}
      onPress={props.open}
      activeStyle={pressed("row")}
      style={{ ...rowStyle, gap: 0, backgroundColor: "transparent" }}
    >
      <SecurityName row={props.row} held />
      <If when={!props.hidden} else={<DesignText variant="callout">••••</DesignText>}>
        <Strip
          grid={props.grid}
          render={(key, i) => {
            const value = () => values()[i];
            return (
              <>
                <DesignText
                  testID={`holding-${key}-${props.index}`}
                  fit
                  numeric
                  variant="callout"
                  tone={
                    value()?.signed != null
                      ? movement(value().signed ?? null)
                      : value()?.text === "—"
                        ? "muted"
                        : "ink"
                  }
                >
                  {value()?.text}
                </DesignText>
                <If when={value()?.detail}>
                  {(detail) => (
                    <DesignText
                      fit
                      numeric
                      variant="subhead"
                      tone={key === "gain" ? movement(value()?.signed ?? null) : "muted"}
                    >
                      {detail()}
                    </DesignText>
                  )}
                </If>
              </>
            );
          }}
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
  const viewport = signal(1);
  const x = createAnimatedValue(0);
  const visible = computed(() =>
    Math.max(1, Math.min(4, Math.floor(viewport() / (78 * fontScale())))),
  );
  const rows = computed(() =>
    props.summary ? props.holdings.items().slice(0, 3) : props.holdings.items(),
  );
  const widths = computed(() => {
    // Enlarge an entire column together if an exact value would otherwise
    // truncate even after fitting. Never shorten a currency amount.
    const min = viewport() / visible();
    const sizes: number[] = fields.map(() => min);
    if (!props.hidden) {
      for (const row of rows()) {
        cells(row, props.today).forEach((cell, i) => {
          sizes[i] = Math.max(
            sizes[i],
            Math.min(viewport(), (cell.text.length * 7.6 + 10) * fontScale()),
          );
        });
      }
    }
    return sizes;
  });
  const width = computed(() => Math.max(1, widths().reduce((sum, w) => sum + w, 0) - viewport()));
  const grid = computed<Grid>(() => {
    let left = 0;
    const columns = fields.map((field, i) => {
      const w = widths()[i];
      const a = -left,
        b = Math.max(a + 0.01, viewport() - left - w);
      left += w;
      return {
        field,
        width: w,
        opacity: x.interpolate({
          // Keep the next column visible while it enters; fade the
          // departing one sooner so a clipped sign cannot look positive.
          inputRange: [a - w * 0.56, a - w * 0.22, a, b, b + w * 0.58, b + w * 0.98],
          outputRange: [0, 0.44, 1, 1, 0.48, 0],
          extrapolate: "clamp",
        }),
      };
    });
    return {
      viewport: viewport(),
      offset: x.interpolate({
        inputRange: [-width(), 0],
        outputRange: [-width(), 0],
        extrapolate: "clamp",
      }),
      columns,
    };
  });
  const enabled = () => !props.hidden && props.count > 0;
  let dragged = false;
  const edge = computed(() =>
    x.interpolate({
      inputRange: [-16, 0],
      outputRange: [1, 0],
      extrapolate: "clamp",
    }),
  );
  const indicator = computed(() =>
    x.interpolate({
      inputRange: [-width(), 0],
      outputRange: [20, 0],
      extrapolate: "clamp",
    }),
  );
  const away = () => progress() * width() >= viewport() * 0.5;
  const jump = () => {
    if (dragged) {
      return;
    }
    selectionHaptic();
    const next = away()
      ? 0
      : Math.min(
          1,
          widths()
            .slice(0, 3)
            .reduce((total, w) => total + w, 0) / width(),
        );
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
        const full = event.bounds.size.width;
        const size = full - Math.min(132, Math.max(88, full * 0.29));
        if (size > 0 && size !== viewport()) {
          viewport.set(size);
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
      <If when={enabled()}>
        <View
          style={{
            position: "sticky",
            top: props.stickyTop,
            zIndex: 2,
            ...p().glass.pinned,
            flexDirection: "row",
            alignItems: "center",
            gap: 0,
            minHeight: p().touch,
          }}
        >
          <Button
            testID="holding-metrics-toggle"
            accessibilityLabel={away() ? tr("查看持仓盈亏") : tr("查看行情和成本")}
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
                  width: 12,
                  height: 3,
                  borderRadius: 2,
                  backgroundColor: p().accent,
                  transform: [{ translateX: indicator() }],
                }}
              />
            </View>
          </Button>
          <Strip
            grid={grid()}
            render={(field) => (
              <Heading
                field={field}
                order={props.order}
                sort={
                  props.count > 1
                    ? (order) => {
                        if (!dragged) {
                          selectionHaptic();
                          props.changeOrder(order);
                        }
                      }
                    : undefined
                }
              />
            )}
          />
        </View>
      </If>
      <ContinuousList
        items={rows()}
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
              grid={grid()}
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
            right: viewport(),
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
