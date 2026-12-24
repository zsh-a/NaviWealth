import { ActionRow, AssetActions, Stack } from "naviwealth-sdk/assets/ui";
import { Sparkline } from "naviwealth-sdk/charts/trend";
import { civilDate } from "naviwealth-sdk/format";
import { chartMillionths, displayPrice, formatMillionths, priceChange } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  DesignText,
  Hairline,
  palette,
  type SwipeAction,
  SwipeActions,
  textStyle,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, signal, Text, View } from "nsh";

import { tr } from "./i18n";
import { useMovement } from "./movement";

type Holding = NaviExtension.PortfolioHolding;

/** The shape of the last month. It names no figure, so it carries no axis. */
export function Shape(props: { row: Holding }) {
  const points = computed(() =>
    (props.row.recent ?? []).map(({ day, price_scaled }) => ({
      day,
      value: chartMillionths(price_scaled),
      amount: null,
    })),
  );
  return (
    <View style={{ width: 48, height: 32 }} accessibilityElementsHidden>
      <If when={points().length > 1 && points().every((point) => point.value !== null)}>
        <Sparkline label="" height={32} compact sparse connect_observed points={points()} />
      </If>
    </View>
  );
}

/** Today's move on a soft chip; an older quote names its day instead. */
export function Move(props: { row: Holding; today: string }) {
  const movement = useMovement();
  const p = palette();
  return () => {
    const { row, today } = props;
    const current = row.quote_day === today;
    const move =
      row.previous_close && row.price_scaled !== null
        ? priceChange(row.previous_close.price_scaled, row.price_scaled)
        : null;
    const tone =
      current && move
        ? movement(move.tone === "gain" ? 1n : move.tone === "loss" ? -1n : 0n)
        : "muted";
    const text =
      row.quote_day === null
        ? tr("暂无报价")
        : [
            row.quote_source === "manual" && !move ? tr("手动") : "",
            current ? "" : civilDate(row.quote_day),
            move?.percent ?? "",
          ]
            .filter(Boolean)
            .join(" ") || tr("今日");
    return (
      <View
        style={{
          borderRadius: 8,
          paddingHorizontal: 7,
          paddingVertical: 2,
          backgroundColor: tone === "muted" ? p().well : `${p()[tone].slice(0, 7)}1f`,
        }}
      >
        <DesignText variant="caption" numeric tone={tone}>
          {text}
        </DesignText>
      </View>
    );
  };
}

export function quote(row: Holding): string {
  return row.price_scaled === null ? "—" : displayPrice(row.price_scaled, row.currency);
}

export function title(row: Holding): string {
  return row.binding?.market === "us_stock" ? row.binding.symbol : row.name;
}

export function subtitle(row: Holding, held: boolean, hidden = false): string {
  const binding = row.binding;
  const quantity = () => {
    const v = formatMillionths(row.quantity_scaled, true);
    return binding?.market === "us_stock" || binding?.market === "hk_stock"
      ? tr("%{v} 股", { v })
      : tr("%{v} 份", { v });
  };
  return [
    binding?.symbol !== title(row) ? binding?.symbol : "",
    held && row.basis === "cost" ? tr("成本估值") : "",
    row.currency !== "CNY" && !row.fx_day && held ? tr("缺少汇率") : "",
    held && !hidden ? quantity() : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

export function SecurityName(props: { row: Holding; held: boolean; hidden?: boolean }) {
  const p = palette();
  return (
    <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
      <View sharedBounds={`asset:holding:${props.row.id}`}>
        <Text style={{ ...textStyle("callout"), color: p().ink, numberOfLines: 2 }}>
          {title(props.row)}
        </Text>
      </View>
      <If when={subtitle(props.row, props.held, props.hidden)}>
        {(text) => (
          <DesignText variant="caption" tone="muted">
            {text()}
          </DesignText>
        )}
      </If>
    </View>
  );
}

export const rowStyle = {
  flexDirection: "row",
  alignItems: "center",
  gap: 12,
  minHeight: 60,
  paddingVertical: 8,
} as const;

function WatchRow(props: {
  row: Holding;
  index: number;
  today: string;
  open: boolean;
  onChange: (open: boolean) => void;
  act: (target: "top" | "remove") => void;
}): JSX.Element {
  const action = AssetActions();
  const price = () => quote(props.row);
  const actions = (): SwipeAction[] => [
    ...(props.index > 0
      ? [
          {
            id: "watch-top",
            label: tr("置顶"),
            icon: "send" as const,
            run: () => props.act("top"),
          },
        ]
      : []),
    {
      id: "watch-remove",
      label: tr("移除自选"),
      icon: "trash",
      danger: true,
      run: () => props.act("remove"),
    },
  ];
  return (
    <SwipeActions
      id={`extension-action-watched-${props.index}`}
      label={[title(props.row), subtitle(props.row, false), price()].filter(Boolean).join(" · ")}
      hint={tr("左滑或长按显示操作")}
      actions={actions()}
      open={props.open}
      onChange={props.onChange}
      onPress={() => action({ type: "open-holding", id: props.row.id })}
    >
      {(offset) => (
        <View style={{ ...rowStyle, transform: [{ translateX: offset }] }}>
          <SecurityName row={props.row} held={false} />
          <If when={fontScale() <= 1.15 && (props.row.recent?.length ?? 0) > 1}>
            <Shape row={props.row} />
          </If>
          <View style={{ alignItems: "flex-end", gap: 3, minWidth: 84, maxWidth: "54%" }}>
            <DesignText variant="callout" numeric>
              {price()}
            </DesignText>
            <Move row={props.row} today={props.today} />
          </View>
        </View>
      )}
    </SwipeActions>
  );
}

/** Listings followed without a position. */
export function Watchlist(props: { data: NaviExtension.PortfolioSummary }): JSX.Element {
  const action = AssetActions();
  const rows = () => props.data.watchlist ?? [];
  const open = signal<string | null>(null);
  return (
    <Stack gap={6}>
      <If when={rows().length > 0}>
        <DesignText variant="headline">{tr("自选")}</DesignText>
      </If>
      <Stack gap={0} testID="watched-securities">
        <Each of={rows()} key={(row) => row.id}>
          {(row, index) => (
            <Stack gap={0}>
              <WatchRow
                row={row()}
                index={index()}
                today={props.data.day}
                open={open() === row().id}
                onChange={(value) => open.set(value ? row().id : null)}
                act={(target) => {
                  open.set(null);
                  action({ type: "watch-action", id: row().id, target });
                }}
              />
              <Hairline />
            </Stack>
          )}
        </Each>
        <ActionRow
          id="watchlist"
          label={tr("添加自选")}
          icon="plus"
          run={{ type: "open-asset-tool", tool: "watchlist" }}
        />
      </Stack>
    </Stack>
  );
}
