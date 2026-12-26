import { ActionRow, AssetActions, Caption, Stack } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline, LineInput, QueryContent, TaskSheet } from "naviwealth-sdk/ui";
import { cleanup, type Signal, signal } from "nsh";
import { tr } from "./i18n";

type Item = NaviExtension.AssetDirectoryRow;
export type DirectoryPanel = "search" | "checks" | null;

const reason: Record<NonNullable<Item["issue"]>, string> = {
  movement: tr("账面变动 · 未核对"),
  unpriced: tr("成本估值"),
  earlier: tr("较早报价"),
  "missing-rate": tr("缺少汇率"),
  "earlier-rate": tr("较早汇率"),
  archived: tr("已归档"),
  closed: tr("已清仓"),
  watch: tr("自选"),
  reserve: tr("资金预留"),
  repayment: tr("30 天内待还"),
  unknown: tr("未设置余额"),
};

function destination(row: Item, currency: NaviExtension.CurrencyCode): NaviExtension.Command {
  if (row.kind === "rate") {
    if (
      row.issue === "missing-rate" &&
      (row.currency === "HKD" || row.currency === "USD") &&
      row.currency !== currency
    ) {
      return { type: "open-missing-portfolio-rate", currency: row.currency };
    }
    return { type: "open-asset-tool", tool: "exchange-rates" };
  }
  return row.kind === "account"
    ? { type: "open-account", id: row.id }
    : { type: "open-holding", id: row.id };
}

function subtitle({ issue, day }: Item) {
  return (
    [issue ? reason[issue] : "", day ? civilDate(day) : ""].filter(Boolean).join(" · ") || undefined
  );
}
function amount({ minor, currency }: Item, hidden: boolean | undefined) {
  return minor === null ? undefined : hidden ? "••••" : displayAmount(minor, currency);
}

export function DirectoryRows(props: {
  scope: NaviExtension.Scope;
  currency: NaviExtension.CurrencyCode;
  filter: NaviExtension.AssetFilter;
  include?: (item: Item) => boolean;
  hidden?: boolean;
  leave?: () => void;
}) {
  const run = AssetActions();
  const data = useInfiniteQuery<NaviExtension.AssetDirectoryResult, Item>(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "asset-directory", currency: props.currency, filter: props.filter, page }),
    () => true,
    8,
    (result) => result.page,
  );
  return (
    <QueryContent
      query={data}
      render={() => (
        <ContinuousList
          items={props.include ? data.items().filter(props.include) : data.items()}
          keyExtractor={(item) => `${item.kind}:${item.id}`}
          resource={data}
          autoLoad={false}
          testID="asset-directory"
          empty={
            <Caption
              text={
                props.filter.type === "commitments"
                  ? tr("近期没有待还款项")
                  : props.filter.type === "checks"
                    ? tr("没有待核对的项目")
                    : tr("没有匹配的资产")
              }
            />
          }
        >
          {(item, i) => (
            <Stack gap={0}>
              <If when={i() > 0}>
                <Hairline />
              </If>
              <ActionRow
                label={item().name}
                id={`directory-${item().kind}-${i()}`}
                subtitle={subtitle(item())}
                value={amount(item(), props.hidden)}
                run={() => {
                  const command = destination(item(), props.currency);
                  props.leave?.();
                  run(command);
                }}
              />
            </Stack>
          )}
        </ContinuousList>
      )}
    />
  );
}

export function DirectorySheet(props: {
  scope: NaviExtension.Scope;
  panel: Signal<DirectoryPanel>;
  currency: NaviExtension.CurrencyCode;
  active: boolean;
  hidden: boolean;
}) {
  const text = signal("");
  const term = signal("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  const search = () => props.panel() === "search";
  const close = () => {
    clearTimeout(timer);
    props.panel.set(null);
    text.set("");
    term.set("");
  };
  return (
    <TaskSheet
      id="asset-directory-sheet"
      mode="detail"
      title={search() ? tr("搜索资产") : tr("估值核对")}
      closeLabel={tr("关闭")}
      close={close}
      open={!!props.panel() && props.active}
    >
      <Stack gap={8}>
        <If when={search()}>
          <LineInput
            testID="asset-search"
            label={tr("搜索资产")}
            placeholder={tr("账户、名称或代码")}
            value={text()}
            maxLength={80}
            onChange={(value) => {
              text.set(value);
              clearTimeout(timer);
              timer = setTimeout(() => term.set(value.trim()), 140);
            }}
          />
        </If>
        <If when={!!props.panel() && props.active && (!search() || text().trim() === term())}>
          <DirectoryRows
            scope={props.scope}
            currency={props.currency}
            hidden={props.hidden}
            filter={search() ? { type: "search", term: term() } : { type: "checks" }}
            leave={close}
          />
        </If>
      </Stack>
    </TaskSheet>
  );
}
