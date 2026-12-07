import type { JSX } from "nsh";
import { ActionButton, ActionRow, Caption, Facts, Section, Stack } from "./ui";
import { formatNativeAmount } from "./money";

type Kind = NaviExtension.AssetArchiveKind;
type Row = NaviExtension.AssetArchiveRow;
const PAGE_SIZE = 8;

function ArchiveRow(props: { row: Row; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    if (row.type === "account") {
      return (
        <Stack>
          <ActionRow label={row.name} action={`account-${index}`} payload={{ id: row.id }} />
          <Facts
            items={[
              {
                title: row.kind === "liability" ? "负债余额" : "资产余额",
                sub: `${row.purpose} · ${row.currency}`,
                value:
                  row.balance_minor === null
                    ? "尚无确认余额"
                    : formatNativeAmount(row.balance_minor, row.currency),
              },
            ]}
          />
        </Stack>
      );
    }
    return (
      <Stack>
        <ActionRow label={row.name} action={`holding-${index}`} payload={{ id: row.id }} />
        <Facts
          items={[{ title: "清仓日期", sub: row.currency, value: row.closed_at.slice(0, 10) }]}
        />
      </Stack>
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
          [
            page.items.map((row, index) => <ArchiveRow row={row} index={index} />),
            <Caption
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${archived ? "账户" : "持仓"}`}
            />,
            page.offset > 0 && (
              <ActionButton
                variant="ghost"
                label="上一页"
                action="archive-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            ),
            page.offset + page.items.length < page.total && (
              <ActionButton
                variant="ghost"
                label="下一页"
                action="archive-next"
                payload={{ offset: page.offset + page.limit }}
              />
            ),
          ]
        )}
      </Section>
    );
  };
}
