import { Caption } from "naviwealth-sdk/assets/ui";
import { ChartSurface } from "naviwealth-sdk/charts/panel";
import { formatMillionths } from "naviwealth-sdk/money";
import { Action, palette } from "naviwealth-sdk/ui";
import { Canvas, View } from "nsh";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import { draw, PRICE_HEIGHT, type PriceMark, VOLUME_HEIGHT } from "./price-canvas";
import { type PriceWindowProps, scale, usePriceViewport } from "./price-viewport";

export const plotHeight = () => PRICE_HEIGHT + 14 + VOLUME_HEIGHT + 24 * scale();

export function PricePlot(
  props: PriceWindowProps & {
    marks: readonly PriceMark[];
    /** The newest price, which can be ahead of the newest bar. */
    price: string | null;
  },
) {
  const colors = palette();
  const movement = useMovement();
  const viewport = usePriceViewport(props);
  const { rows, width, input, drawn, selected, moved, candles, step, latest, plot } = viewport;
  return (
    <If when={rows()} else={<Caption text={tr("价格超出绘图精度，请按日期查看原值。")} />}>
      <ChartSurface testID="price-plot" height={plotHeight()} onWidth={width.set}>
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
              colors: { ...colors(), gain: colors()[movement(1n)], loss: colors()[movement(-1n)] },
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
          onTouchStart={viewport.onTouchStart}
          onPress={viewport.onPress}
          onLongPress={viewport.onLongPress}
          onStartShouldSetResponder={viewport.onStartShouldSetResponder}
          onMoveShouldSetResponder={viewport.onMoveShouldSetResponder}
          onResponderTerminationRequest={viewport.onResponderTerminationRequest}
          onResponderGrant={viewport.onResponderGrant}
          onResponderMove={viewport.onResponderMove}
          onResponderRelease={viewport.onResponderRelease}
          onResponderTerminate={viewport.onResponderTerminate}
          onTouchEnd={viewport.onTouchEnd}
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
              variant="inline"
              size="compact"
              run={latest}
            />
          </View>
        </If>
      </ChartSurface>
    </If>
  );
}
