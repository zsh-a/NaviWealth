import type { JSX, Signal } from "nsh";
import { fontScale, View } from "nsh";
import { signedNativeAmount } from "../../native-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Contributions,
  Facts,
  Glass,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignIcon, DesignText, Hairline, Surface } from "../../native-sdk/ui";
import { HistoryDisclosure } from "./detail";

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

function AccountSummary(props: { data: Detail }): JSX.Element {
  return () => {
    const { account, change_30d_minor: change } = props.data;
    const { purpose } = account;
    const currency = account.currency;
    const kind = account.kind === "asset" ? "资产账户" : "负债账户";
    const icon = purpose === "bank" ? "bank" : account.kind === "liability" ? "card" : "wallet";
    return (
      <Stack gap={9}>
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
          label={account.kind === "liability" ? "负债余额" : undefined}
          testID="asset-account-balance"
        />
        {account.balance_minor === null ? <Caption text="未设置起始余额" /> : null}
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
            {change === null ? "—" : displayAmount(change, currency, true)}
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
    </Stack>
  );
}
function AccountFacts(props: { data: Detail; checksOpen: Signal<boolean> }) {
  const { opening, account } = props.data;
  const latest = props.data.checks.offset === 0 ? props.data.checks.items[0] : undefined;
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
            { title: "余额来源", value: `账本记录 · ${props.data.day}` },
          ]}
        />
        <Hairline />
        <HistoryDisclosure
          title="余额核对历史"
          subtitle={`${account.checked_day ?? "尚未核对"}${latest?.status === "matched" ? " · 相符" : ""} · ${props.data.checks.total} 次核对`}
          id="account-checks-toggle"
          expanded={props.checksOpen()}
          toggle={() => props.checksOpen.set(!props.checksOpen())}
        />
        <If when={props.checksOpen()}>
          <Hairline />
          {props.data.checks.total === 0 ? (
            <Caption text="尚未保存余额核对。" />
          ) : (
            props.data.checks.items.map((row, index) => (
              <Stack gap={0}>
                {index > 0 && <Hairline />}
                <CheckRow row={row} account={account} index={index} />
              </Stack>
            ))
          )}
          <Pager page={props.data.checks} kind="checks" />
        </If>
        {!account.archived && props.data.can_backfill && (
          <>
            <Hairline />
            <ActionRow label="补录起始余额" action="account-backfill-opening" />
          </>
        )}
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
      <Stack gap={6}>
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
          <InteractiveTrend
            label="近 30 天余额"
            points={trend.map((point) => ({
              day: point.day,
              value: point.minor === null ? null : chartAmount(point.minor),
              amount:
                point.minor === null ? null : formatNativeAmount(point.minor, account.currency),
            }))}
            compact={true}
          />
        )}
        {observed.length > 0 && observed.length < trend.length && (
          <Caption text="首个账本或核对记录之前的日期留空，不填零。" />
        )}
      </Stack>
    );
  };
}

type PageKind = "transactions" | "checks";
function Pager(props: { page: Page<unknown>; kind: PageKind }): JSX.Element {
  return () => {
    const { page, kind } = props;
    if (page.total <= page.limit) {
      return null;
    }
    const label = kind === "transactions" ? "交易" : "核对";
    return (
      <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 4 }}>
        <View style={{ flex: 1 }}>
          <Caption text={`${page.offset + 1}–${page.offset + page.items.length} / ${page.total}`} />
        </View>
        {page.offset > 0 && (
          <ActionButton
            label={`上一页${label}`}
            action={`account-${kind}-prev`}
            variant="ghost"
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <ActionButton
            label={`下一页${label}`}
            action={`account-${kind}-next`}
            variant="ghost"
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </View>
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
      <ActionRow
        label={label}
        action={`account-transaction-${index}`}
        payload={{ id: row.id, day: row.day }}
        subtitle={`${row.day} ${row.time.slice(0, 5)}`}
        value={signedNativeAmount(row.minor, account.currency)}
      />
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
    const subtitle = `${row.checked_at.replace("T", " ")} · ${STATUS[row.status]}`;
    const actual = formatNativeAmount(row.actual_minor, account.currency);
    return correction ? (
      <ActionRow
        label={`核对 · ${row.day}`}
        subtitle={`实测余额 ${actual} · ${subtitle}`}
        value={signedNativeAmount(correction.minor, account.currency)}
        action={`account-check-correction-${index}`}
        payload={{ id: correction.id, day: correction.day }}
      />
    ) : (
      <Facts items={[{ title: row.day, sub: subtitle, value: actual }]} />
    );
  };
}
export function AccountPage(props: { data: Detail; checksOpen: Signal<boolean> }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack testID="native-assets-account" gap={20}>
        <Stack gap={10}>
          <AccountSummary data={data} />
          <Trend data={data} />
          <AccountActions data={data} />
        </Stack>
        <AccountFacts data={data} checksOpen={props.checksOpen} />
        <Contributions />
        <Section title="账户交易记录">
          <Glass padding={14} gap={0}>
            {data.transactions.total === 0 ? (
              <Caption text="尚无交易。" />
            ) : (
              data.transactions.items.map((row, index) => (
                <Stack gap={0}>
                  {index > 0 && <Hairline />}
                  <TransactionRow row={row} account={data.account} index={index} />
                </Stack>
              ))
            )}
            <Pager page={data.transactions} kind="transactions" />
          </Glass>
        </Section>
      </Stack>
    );
  };
}
