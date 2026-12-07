import type { JSX } from "nsh";
import { fontScale, View } from "nsh";
import { signedNativeAmount } from "../../native-sdk/assets/format";
import { formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Contributions,
  Facts,
  Glass,
  MoneyMetric,
  Section,
  Sparkline,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignIcon, DesignText, Surface } from "../../native-sdk/ui";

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

function AccountSummary(props: { data: Detail }): JSX.Element {
  return () => {
    const { account, purpose, change_30d_minor: change, day } = props.data;
    const currency = account.currency;
    const kind = account.kind === "asset" ? "资产账户" : "负债账户";
    const icon = purpose === "bank" ? "bank" : account.kind === "liability" ? "card" : "wallet";
    return (
      <Stack gap={14}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 12 }}>
          <Surface kind="control" padding={11} radius={14}>
            <DesignIcon icon={icon} size={22} />
          </Surface>
          <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
            <DesignText variant="headline">{account.name}</DesignText>
            <Caption
              text={`${purpose === null ? kind : PURPOSES[purpose]} · ${currency}${account.archived ? " · 已归档" : ""}`}
            />
          </View>
        </View>
        <MoneyMetric
          scale="display"
          minor={account.balance_minor}
          currency={currency}
          label={account.kind === "liability" ? "负债余额" : "账户余额"}
          testID="asset-account-balance"
        />
        {account.balance_minor === null ? (
          <Caption text="未设置起始余额" />
        ) : (
          <Caption text={`账本余额 · ${day}`} />
        )}
        <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "baseline", gap: 6 }}>
          <Caption text="较 30 天前" />
          <DesignText
            variant="callout"
            tone={
              change !== null && BigInt(change) > 0n
                ? "positive"
                : change !== null && BigInt(change) < 0n
                  ? "danger"
                  : "muted"
            }
          >
            {change === null ? "—" : signedNativeAmount(change, currency)}
          </DesignText>
          <Caption
            text={account.checked_day === null ? "尚未核对" : `${account.checked_day} 核对`}
          />
        </View>
      </Stack>
    );
  };
}
function AccountActions(props: { data: Detail }) {
  const account = props.data.account;
  return (
    <Stack gap={8}>
      {!account.archived && (
        <View style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 10 }}>
          <View style={{ flex: 1 }}>
            <ActionButton
              variant="glass"
              icon="check"
              label={account.balance_minor === null ? "设置起始余额" : "核对余额"}
              action="account-check-balance"
            />
          </View>
          <View style={{ flex: 1 }}>
            <ActionButton variant="glass" icon="pencil" label="记一笔" action="account-record" />
          </View>
        </View>
      )}
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
        {!account.archived && props.data.can_backfill && (
          <ActionButton variant="ghost" label="补录起始余额" action="account-backfill-opening" />
        )}
        <ActionButton
          variant="ghost"
          label={account.archived ? "编辑账户与恢复" : "编辑账户"}
          action="account-edit-account"
        />
      </View>
    </Stack>
  );
}
function AccountFacts(props: { data: Detail }) {
  const { opening, account } = props.data;
  return (
    <Section title="信息">
      <Glass padding={14} gap={0}>
        <Facts
          items={[
            {
              title: "起始余额",
              sub: opening === null ? "尚无独立起始余额记录" : opening.day,
              value: opening === null ? "—" : formatNativeAmount(opening.minor, account.currency),
            },
            { title: "余额来源", value: "按账本记录与已确认余额计算，保留原币金额。" },
            { title: "最近核对", value: account.checked_day ?? "尚未核对" },
          ]}
        />
      </Glass>
    </Section>
  );
}

const CHART_MAX_MINOR = 100_000_000_000_000n;
function chartAmount(minor: string): number | null {
  const value = BigInt(minor);
  return value >= -CHART_MAX_MINOR && value <= CHART_MAX_MINOR ? Number(value) / 100 : null;
}
function Trend(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { trend, account } = data;
    const observed = trend.filter((point) => point.minor !== null);
    const unsafe = observed.some(
      (point) => point.minor !== null && chartAmount(point.minor) === null,
    );
    return (
      <Section title="近 30 天余额">
        {observed.length === 0 ? (
          <Caption text="这段期间没有余额观测。" />
        ) : unsafe ? (
          [
            <Caption text="金额超出图形精确范围，以下保留每日完整金额。" />,
            [trend.slice(0, 16), trend.slice(16)].map((points) => (
              <Facts
                items={points.map((point) => ({
                  title: point.day,
                  value:
                    point.minor === null ? "—" : formatNativeAmount(point.minor, account.currency),
                }))}
              />
            )),
          ]
        ) : (
          <Sparkline
            label="近 30 天余额"
            unit={account.currency}
            points={trend.map((point) => ({
              day: point.day,
              value: point.minor === null ? null : chartAmount(point.minor),
            }))}
            inspect={true}
            compact={true}
          />
        )}
        {observed.length > 0 && observed.length < trend.length && (
          <Caption text="首个账本或核对记录之前的日期留空，不填零。" />
        )}
      </Section>
    );
  };
}

type PageKind = "transactions" | "checks";
function Pager(props: { page: Page<unknown>; kind: PageKind }): JSX.Element {
  return () => {
    const { page, kind } = props;
    const noun = kind === "transactions" ? "笔交易" : "次核对";
    const label = kind === "transactions" ? "交易" : "核对";
    return (
      <Stack>
        <Caption
          text={
            page.total === 0
              ? `共 0 ${noun}`
              : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
          }
        />
        {page.offset > 0 && (
          <ActionRow
            label={`上一页${label}`}
            action={`account-${kind}-prev`}
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <ActionRow
            label={`下一页${label}`}
            action={`account-${kind}-next`}
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </Stack>
    );
  };
}
function TransactionRow(props: {
  row: NaviExtension.AccountTransactionRow;
  account: Account;
  index: number;
}): JSX.Element {
  return () => {
    const { row, account, index } = props;
    const label = row.title.replace(/[\r\n\t]/g, " ").trim() || "查看交易";
    return (
      <Stack>
        <ActionRow
          label={label}
          action={`account-transaction-${index}`}
          payload={{ id: row.id, day: row.day }}
          subtitle={`${row.day} ${row.time}`}
          value={signedNativeAmount(row.minor, account.currency)}
        />
        {row.title.trim().length > 0 && label !== row.title && <Caption text={row.title} />}
        {textParts(row.note).map((part) => (
          <Caption text={part} />
        ))}
      </Stack>
    );
  };
}
function CheckRow(props: {
  row: NaviExtension.AccountCheckRow;
  account: Account;
  index: number;
}): JSX.Element {
  return () => {
    const { row, account, index } = props;
    const correction = row.correction;
    return (
      <Stack>
        <Caption text={row.day} />
        <Caption text={`核对时间 ${row.checked_at.replace("T", " ")}`} />
        <Caption text={`实测余额 ${formatNativeAmount(row.actual_minor, account.currency)}`} />
        <Caption text={STATUS[row.status]} />
        {correction !== null && [
          <Caption text={`凭证金额 ${signedNativeAmount(correction.minor, account.currency)}`} />,
          <ActionRow
            label="查看核对凭证"
            action={`account-check-correction-${index}`}
            payload={{ id: correction.id, day: correction.day }}
          />,
        ]}
      </Stack>
    );
  };
}

export function AccountPage(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack testID="native-assets-account">
        <AccountSummary data={data} />
        <Trend data={data} />
        <AccountActions data={data} />
        <AccountFacts data={data} />
        <Contributions />
        <Section title="余额核对历史">
          {data.checks.total === 0 ? (
            <Caption text="尚未保存余额核对。" />
          ) : (
            data.checks.items.map((row, index) => (
              <CheckRow row={row} account={data.account} index={index} />
            ))
          )}
          <Pager page={data.checks} kind="checks" />
        </Section>
        <Section title="账户交易记录">
          {data.transactions.total === 0 ? (
            <Caption text="尚无交易。" />
          ) : (
            data.transactions.items.map((row, index) => (
              <TransactionRow row={row} account={data.account} index={index} />
            ))
          )}
          <Pager page={data.transactions} kind="transactions" />
        </Section>
      </Stack>
    );
  };
}
