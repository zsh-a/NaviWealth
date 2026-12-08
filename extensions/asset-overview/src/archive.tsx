import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionRow, Caption, Pager, Section, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";

type Row = NaviExtension.AssetArchiveRow;

function ArchiveRow(props: { row: Row; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    if (row.type === "account") {
      return (
        <ActionRow
          label={row.name}
          action={`account-${index}`}
          payload={{ id: row.id }}
          subtitle={`${row.purpose} · ${row.currency}`}
          value={
            row.balance_minor === null
              ? "尚无确认余额"
              : formatNativeAmount(row.balance_minor, row.currency)
          }
        />
      );
    }
    return (
      <ActionRow
        label={row.name}
        action={`holding-${index}`}
        payload={{ id: row.id }}
        subtitle={row.currency}
        value={row.closed_at.slice(0, 10)}
      />
    );
  };
}

export function ArchivePage(props: { data: NaviExtension.AssetArchiveResult }): JSX.Element {
  return () => {
    const { data } = props;
    const archived = data.kind === "archived-accounts";
    const title = archived ? "已停用账户" : "清仓持仓";
    const { page } = data;
    return (
      <Section title={title}>
        {page.total === 0 ? (
          <Caption text={archived ? "暂无已停用账户。" : "暂无清仓持仓。"} />
        ) : (
          <Stack gap={0}>
            {page.items.map((row, index) => (
              <Stack gap={0}>
                {index > 0 && <Hairline />}
                <ArchiveRow row={row} index={index} />
              </Stack>
            ))}
          </Stack>
        )}
        <Pager page={page} prefix="archive" noun={archived ? "个账户" : "个持仓"} />
      </Section>
    );
  };
}
