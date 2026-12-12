import { signedNativeAmount } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionPair,
  ActionRow,
  Caption,
  Contributions,
  Facts,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, View } from "nsh";
import type { AssetPages } from "./continuous";
import { HistoryDisclosure } from "./detail";
import { tr } from "./i18n";

type Detail = NaviExtension.AccountDetailResult;
type Account = NaviExtension.PortfolioAccount;
export const ACCOUNT_PAGE_SIZE = 8;
const PURPOSES: Record<NaviExtension.AccountPurpose, string> = {
  cash: tr("现金"),
  bank: tr("银行账户"),
  wallet: tr("电子钱包"),
  brokerage: tr("证券资金"),
  credit: tr("消费信用"),
  loan: tr("借款"),
};
const STATUS: Record<NaviExtension.AccountCheckRow["status"], string> = {
  matched: tr("核对时相符"),
  adjusted: tr("已生成核对凭证"),
  unavailable: tr("原核对凭证不可用"),
};

function AccountSummary(props: { data: Detail }): JSX.Element {
  return () => {
    const { account, change_30d_minor: change } = props.data;
    const { purpose } = account;
    const currency = account.currency;
    const kind = account.kind === "asset" ? tr("资产账户") : tr("负债账户");
    return (
      <Stack gap={8}>
        <Caption
          text={`${purpose === null ? kind : PURPOSES[purpose]} · ${currency}${account.archived ? tr(" · 已归档") : ""}`}
        />
        <MoneyMetric
          scale="display"
          minor={account.balance_minor}
          currency={currency}
          label={account.kind === "liability" ? tr("负债余额") : tr("当前余额")}
          testID="asset-account-balance"
        />
        {account.balance_minor === null ? (
          <Caption text={tr("未设置起始余额")} />
        ) : (
          <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "baseline", gap: 6 }}>
            <Caption text={tr("较 30 天前")} />
            <DesignText
              variant="callout"
              tone={
                change !== null && BigInt(change) > 0n
                  ? "gain"
                  : change !== null && BigInt(change) < 0n
                    ? "loss"
                    : "muted"
              }
            >
              {change === null ? "—" : displayAmount(change, currency, true)}
            </DesignText>
            <Caption
              text={
                account.checked_day === null
                  ? tr("尚未核对")
                  : tr("%{checked_day} 核对", { checked_day: account.checked_day })
              }
            />
          </View>
        )}
      </Stack>
    );
  };
}
function AccountActions(props: { data: Detail }) {
  const account = () => props.data.account;
  return (
    <If when={!account().archived}>
      <ActionPair
        primary={{
          icon: "check",
          label: account().balance_minor === null ? tr("设置起始余额") : tr("核对余额"),
          action: "account-check-balance",
        }}
        secondary={{
          icon: "pencil",
          label: account().kind === "liability" ? tr("还款") : tr("记一笔"),
          action: "account-record",
        }}
      />
    </If>
  );
}
function AccountFacts(props: {
  data: Detail;
  checksOpen: Signal<boolean>;
  checks: AssetPages<NaviExtension.AccountCheckRow>;
}) {
  return () => {
    const { opening, account } = props.data;
    const latest = props.data.checks.offset === 0 ? props.data.checks.items[0] : undefined;
    return (
      <Section title={tr("信息")}>
        <Stack gap={0}>
          <Facts
            items={[
              {
                title: tr("起始余额"),
                sub: opening === null ? tr("尚无独立起始余额记录") : opening.day,
                value: opening === null ? "—" : formatNativeAmount(opening.minor, account.currency),
              },
              { title: tr("余额来源"), value: tr("账本记录 · %{day}", { day: props.data.day }) },
            ]}
          />
          <Hairline />
          <HistoryDisclosure
            title={tr("余额核对历史")}
            subtitle={tr("%{v}%{v1} · %{total} 次核对", {
              v: account.checked_day ?? tr("尚未核对"),
              v1: latest?.status === "matched" ? tr(" · 相符") : "",
              total: props.data.checks.total,
            })}
            id="account-checks-toggle"
            expanded={props.checksOpen()}
            toggle={() => props.checksOpen.set(!props.checksOpen())}
          />
          <If when={props.checksOpen()}>
            <Hairline />
            <ContinuousList
              items={props.checks.items()}
              keyExtractor={(row) => row.id}
              resource={props.checks}
              autoLoad={false}
              testID="account-checks"
              empty={<Caption text={tr("尚未保存余额核对。")} />}
            >
              {(row, index) => (
                <Stack gap={0}>
                  {index() > 0 && <Hairline />}
                  <CheckRow row={row()} account={props.data.account} index={index()} />
                </Stack>
              )}
            </ContinuousList>
          </If>
          {!account.archived && props.data.can_backfill && (
            <>
              <Hairline />
              <ActionRow label={tr("补录起始余额")} action="account-backfill-opening" />
            </>
          )}
        </Stack>
      </Section>
    );
  };
}

const CHART_MAX_MINOR = 100_000_000_000_000n;
function chartAmount(minor: string): number | null {
  const value = BigInt(minor);
  return value >= -CHART_MAX_MINOR && value <= CHART_MAX_MINOR ? Number(value) / 100 : null;
}
function Trend(props: { data: Detail }): JSX.Element {
  const trend = computed(() => props.data.trend, {
    equals: (old, next) => JSON.stringify(old) === JSON.stringify(next),
  });
  const observed = computed(() => trend().filter((point) => point.minor !== null));
  const unsafe = computed(() =>
    observed().some((point) => point.minor !== null && chartAmount(point.minor) === null),
  );
  const points = computed(() =>
    !unsafe() && observed().length
      ? trend().map((point) => ({
          day: point.day,
          value: point.minor === null ? null : chartAmount(point.minor),
          amount:
            point.minor === null
              ? null
              : formatNativeAmount(point.minor, props.data.account.currency),
        }))
      : [],
  );
  return (
    <Stack gap={6}>
      {points().length > 0 && (
        <InteractiveTrend label={tr("近 30 天余额")} points={points()} compact />
      )}
      {observed().length === 0 && <Caption text={tr("这段期间没有余额观测。")} />}
      <If when={unsafe()}>
        <Caption text={tr("金额超出图形精确范围，以下保留每日完整金额。")} />
        {[trend().slice(0, 16), trend().slice(16)].map((points) => (
          <Facts
            items={points.map((point) => ({
              title: point.day,
              value:
                point.minor === null
                  ? "—"
                  : formatNativeAmount(point.minor, props.data.account.currency),
            }))}
          />
        ))}
      </If>
      {observed().length > 0 && observed().length < trend().length && (
        <Caption text={tr("首个账本或核对记录之前的日期留空，不填零。")} />
      )}
    </Stack>
  );
}

function TransactionRow(props: {
  row: NaviExtension.AccountTransactionRow;
  account: Account;
  index: number;
}): JSX.Element {
  return () => {
    const { row, account, index } = props;
    const label = row.title.replace(/[\r\n\t]/g, " ").trim() || tr("查看交易");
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
        label={tr("核对 · %{day}", { day: row.day })}
        subtitle={tr("实测余额 %{actual} · %{subtitle}", { actual, subtitle })}
        value={signedNativeAmount(correction.minor, account.currency)}
        action={`account-check-correction-${index}`}
        payload={{ id: correction.id, day: correction.day }}
      />
    ) : (
      <Facts items={[{ title: row.day, sub: subtitle, value: actual }]} />
    );
  };
}
export function AccountPage(props: {
  data: Detail;
  checksOpen: Signal<boolean>;
  transactions: AssetPages<NaviExtension.AccountTransactionRow>;
  checks: AssetPages<NaviExtension.AccountCheckRow>;
}): JSX.Element {
  const data = () => props.data;
  // An unused account has no ledger date or curve. An explicit zero has both.
  const hasBalance = () => data().account.balance_minor !== null;
  return (
    <Stack testID="native-assets-account" gap={20}>
      <Stack gap={12}>
        <AccountSummary data={data()} />
        <AccountActions data={data()} />
        {hasBalance() && <Trend data={data()} />}
      </Stack>
      {hasBalance() && (
        <>
          <Hairline />
          <AccountFacts data={data()} checksOpen={props.checksOpen} checks={props.checks} />
        </>
      )}
      <Contributions />
      <Hairline />
      <Section title={tr("账户交易记录")}>
        {data().transactions.total > 0 && (
          <Caption text={tr("共 %{total} 笔交易", { total: data().transactions.total })} />
        )}
        <ContinuousList
          items={props.transactions.items()}
          keyExtractor={(row) => row.id}
          resource={props.transactions}
          testID="account-transactions"
          empty={<Caption text={tr("尚无交易。")} />}
        >
          {(row, index) => (
            <Stack gap={0}>
              {index() > 0 && <Hairline />}
              <TransactionRow row={row()} account={data().account} index={index()} />
            </Stack>
          )}
        </ContinuousList>
      </Section>
    </Stack>
  );
}
