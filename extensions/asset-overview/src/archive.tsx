import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionRow, assetDate, Caption, HistoryDisclosure, Stack } from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal } from "nsh";
import { tr } from "./i18n";

type Row = NaviExtension.AssetArchiveRow;

function ArchiveRow(props: { row: Row; index: number; hidden: boolean }): JSX.Element {
  return () => {
    const { row, index } = props;
    if (row.type === "account") {
      return (
        <ActionRow
          label={row.name}
          id={`archived-account-${index}`}
          run={{ type: "open-account", id: row.id }}
          subtitle={`${row.purpose} · ${row.currency}`}
          value={
            row.balance_minor === null
              ? tr("尚无确认余额")
              : props.hidden
                ? "••••"
                : formatNativeAmount(row.balance_minor, row.currency)
          }
        />
      );
    }
    return (
      <ActionRow
        label={row.name}
        id={`closed-holding-${index}`}
        run={{ type: "open-holding", id: row.id }}
        subtitle={row.currency}
        value={assetDate(row.closed_at.slice(0, 10))}
      />
    );
  };
}

/** Archived accounts and closed holdings wait at the end of their own list. */
export function ArchiveTail(props: {
  scope: NaviExtension.Scope;
  active: boolean;
  kind: NaviExtension.AssetArchiveKind;
  count: number;
  hidden: boolean;
}): JSX.Element {
  const open = signal(false);
  const list = useInfiniteQuery<NaviExtension.AssetArchiveResult, Row>(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "asset-archive", kind: props.kind, page }),
    () => props.active && open(),
    8,
    (data) => data.page,
  );
  const accounts = () => props.kind === "archived-accounts";
  return (
    <If when={props.count > 0}>
      <HistoryDisclosure
        id={props.kind}
        title={accounts() ? tr("已归档") : tr("已清仓")}
        value={String(props.count)}
        expanded={open()}
        toggle={() => open.set(!open())}
      >
        <If when={!!list.error()}>
          <Caption text={list.error()} />
        </If>
        <ContinuousList
          items={list.items()}
          keyExtractor={(row) => `${row.type}:${row.id}`}
          resource={list}
          autoLoad={false}
          testID={props.kind}
        >
          {(row, index) => (
            <Stack gap={0}>
              {index() > 0 && <Hairline />}
              <ArchiveRow row={row()} index={index()} hidden={props.hidden} />
            </Stack>
          )}
        </ContinuousList>
      </HistoryDisclosure>
    </If>
  );
}
