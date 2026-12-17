import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionRow, assetDate, Caption, Section, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";

import type { AssetPages } from "./continuous";
import { tr } from "./i18n";

type Row = NaviExtension.AssetArchiveRow;

function ArchiveRow(props: { row: Row; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    if (row.type === "account") {
      return (
        <ActionRow
          label={row.name}
          id={`account-${index}`}
          run={{ type: "open-account", id: row.id }}
          subtitle={`${row.purpose} · ${row.currency}`}
          value={
            row.balance_minor === null
              ? tr("尚无确认余额")
              : formatNativeAmount(row.balance_minor, row.currency)
          }
        />
      );
    }
    return (
      <ActionRow
        label={row.name}
        id={`holding-${index}`}
        run={{ type: "open-holding", id: row.id }}
        subtitle={row.currency}
        value={assetDate(row.closed_at.slice(0, 10))}
      />
    );
  };
}

export function ArchivePage(props: {
  data: NaviExtension.AssetArchiveResult;
  list: AssetPages<Row>;
}): JSX.Element {
  const archived = () => props.data.kind === "archived-accounts";
  return (
    <Section>
      <ContinuousList
        items={props.list.items()}
        keyExtractor={(row) => `${row.type}:${row.id}`}
        resource={props.list}
        testID="archive"
        empty={<Caption text={archived() ? tr("暂无已归档账户。") : tr("暂无已清仓持仓。")} />}
      >
        {(row, index) => (
          <Stack gap={0}>
            {index() > 0 && <Hairline />}
            <ArchiveRow row={row()} index={index()} />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}
