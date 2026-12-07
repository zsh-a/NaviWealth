import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { signedNativeAmount } from "./format";

type Detail = NaviExtension.AccountDetailResult;
type Account = NaviExtension.PortfolioAccount;
type Page<T> = NaviExtension.Page<T>;
export const ACCOUNT_PAGE_SIZE = 8;
const PURPOSES: Record<NaviExtension.AccountPurpose, string> = {
  cash: "现金",
  bank: "银行账户",
  wallet: "电子钱包",
  brokerage: "证券资金",
  credit: "消费信用",
  loan: "借款",
};
const STATUS: Record<NaviExtension.AccountCheckRow["status"], string> = {
  matched: "核对时相符",
  adjusted: "已生成核对凭证",
  unavailable: "原核对凭证不可用",
};

function textParts(text: string): string[] {
  const chars = [...text];
  const parts: string[] = [];
  for (let at = 0; at < chars.length; at += 160) {
    parts.push(chars.slice(at, at + 160).join(""));
  }
  return parts;
}

function AccountSummary({ data }: { data: Detail }): JSX.Element {
  const { account, purpose, opening, change_30d_minor: change } = data;
  const currency = account.currency;
  const kind = account.kind === "asset" ? "资产账户" : "负债账户";
  return (
    <section title={account.name}>
      <text
        text={`${purpose === null ? kind : PURPOSES[purpose]} · ${currency}${account.archived ? " · 已归档" : ""}`}
      />
      <figure
        scale="display"
        value={
          account.balance_minor === null ? "—" : formatNativeAmount(account.balance_minor, currency)
        }
        label={account.kind === "liability" ? "负债余额" : "账户余额"}
      />
      {account.balance_minor === null ? (
        <text text="未设置起始余额" />
      ) : (
        <text text={`账本余额 · ${data.day}`} />
      )}
      <list
        items={[
          {
            title: "较 30 天前",
            value: change === null ? "—" : signedNativeAmount(change, currency),
          },
          {
            title: "起始余额",
            sub: opening === null ? "尚无独立起始余额记录" : opening.day,
            value: opening === null ? "—" : formatNativeAmount(opening.minor, currency),
          },
          { title: "最近核对", value: account.checked_day ?? "尚未核对" },
        ]}
      />
      {change === null && <text text="暂无 30 天前对比。" />}
      {!account.archived && [
        <action-button
          variant="primary"
          label={account.balance_minor === null ? "设置起始余额" : "核对余额"}
          action="account-check-balance"
        />,
        data.can_backfill && (
          <action-button variant="ghost" label="补录起始余额" action="account-backfill-opening" />
        ),
        <action-button variant="tonal" label="记一笔" action="account-record" />,
      ]}
      <action-button
        variant="ghost"
        label={account.archived ? "编辑账户与恢复" : "编辑账户"}
        action="account-edit-account"
      />
    </section>
  );
}

const CHART_MAX_MINOR = 100_000_000_000_000n;
function chartAmount(minor: string): number | null {
  const value = BigInt(minor);
  return value >= -CHART_MAX_MINOR && value <= CHART_MAX_MINOR ? Number(value) / 100 : null;
}
function Trend({ data }: { data: Detail }): JSX.Element {
  const { trend, account } = data;
  const observed = trend.filter((point) => point.minor !== null);
  const unsafe = observed.some(
    (point) => point.minor !== null && chartAmount(point.minor) === null,
  );
  return (
    <section title="近 30 天余额">
      {observed.length === 0 ? (
        <text text="这段期间没有余额观测。" />
      ) : unsafe ? (
        [
          <text text="金额超出图形精确范围，以下保留每日完整金额。" />,
          [trend.slice(0, 16), trend.slice(16)].map((points) => (
            <list
              items={points.map((point) => ({
                title: point.day,
                value:
                  point.minor === null ? "—" : formatNativeAmount(point.minor, account.currency),
              }))}
            />
          )),
        ]
      ) : (
        <sparkline
          label="近 30 天余额"
          unit={account.currency}
          points={trend.map((point) => ({
            day: point.day,
            value: point.minor === null ? null : chartAmount(point.minor),
          }))}
          inspect={true}
        />
      )}
      {observed.length > 0 && observed.length < trend.length && (
        <text text="首个账本或核对记录之前的日期留空，不填零。" />
      )}
      <text text="按账本记录与已确认余额计算，保留原币金额。" />
    </section>
  );
}

type PageKind = "transactions" | "checks";
function Pager({ page, kind }: { page: Page<unknown>; kind: PageKind }): JSX.Element {
  const noun = kind === "transactions" ? "笔交易" : "次核对";
  const label = kind === "transactions" ? "交易" : "核对";
  return (
    <stack>
      <text
        text={
          page.total === 0
            ? `共 0 ${noun}`
            : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
        }
      />
      {page.offset > 0 && (
        <action-row
          label={`上一页${label}`}
          action={`account-${kind}-prev`}
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <action-row
          label={`下一页${label}`}
          action={`account-${kind}-next`}
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </stack>
  );
}
function TransactionRow({
  row,
  account,
  index,
}: {
  row: NaviExtension.AccountTransactionRow;
  account: Account;
  index: number;
}): JSX.Element {
  const label = row.title.replace(/[\r\n\t]/g, " ").trim() || "查看交易";
  return (
    <stack>
      <action-row
        label={label}
        action={`account-transaction-${index}`}
        payload={{ id: row.id, day: row.day }}
      />
      {row.title.trim().length > 0 && label !== row.title && <text text={row.title} />}
      <text text={`${row.day} ${row.time}`} />
      <text text={signedNativeAmount(row.minor, account.currency)} />
      {textParts(row.note).map((part) => (
        <text text={part} />
      ))}
    </stack>
  );
}
function CheckRow({
  row,
  account,
  index,
}: {
  row: NaviExtension.AccountCheckRow;
  account: Account;
  index: number;
}): JSX.Element {
  const correction = row.correction;
  return (
    <stack>
      <text text={row.day} />
      <text text={`核对时间 ${row.checked_at.replace("T", " ")}`} />
      <text text={`实测余额 ${formatNativeAmount(row.actual_minor, account.currency)}`} />
      <text text={STATUS[row.status]} />
      {correction !== null && [
        <text text={`凭证金额 ${signedNativeAmount(correction.minor, account.currency)}`} />,
        <action-row
          label="查看核对凭证"
          action={`account-check-correction-${index}`}
          payload={{ id: correction.id, day: correction.day }}
        />,
      ]}
    </stack>
  );
}

export function AccountPage({ data }: { data: Detail }): JSX.Element {
  return (
    <stack>
      <AccountSummary data={data} />
      <Trend data={data} />
      <account-contributions />
      <section title="余额核对历史">
        {data.checks.total === 0 ? (
          <text text="尚未保存余额核对。" />
        ) : (
          data.checks.items.map((row, index) => (
            <CheckRow row={row} account={data.account} index={index} />
          ))
        )}
        <Pager page={data.checks} kind="checks" />
      </section>
      <section title="账户交易记录">
        {data.transactions.total === 0 ? (
          <text text="尚无交易。" />
        ) : (
          data.transactions.items.map((row, index) => (
            <TransactionRow row={row} account={data.account} index={index} />
          ))
        )}
        <Pager page={data.transactions} kind="transactions" />
      </section>
    </stack>
  );
}

export function AccountDenied(): JSX.Element {
  return <text text="请在扩展权限中允许读取账户详情与当前资产，才能查看此账户。" />;
}
