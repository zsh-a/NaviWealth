import { DetailPage } from "naviwealth-sdk/assets/detail";
import { signedNativeAmount } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Contributions,
  assetDate as dated,
  Facts,
  HistoryDisclosure,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline, seriesSelection } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, View } from "nsh";
import type { AssetPages } from "./continuous";
import { TransactionsHeading } from "./detail";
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

function AccountSummary(props: { data: Detail; inspection: Inspection | null }): JSX.Element {
  return () => {
    const { account, trend, change_30d_minor } = props.data;
    const month = (props.data.period ?? "month") === "month";
    const selected = trend.find(
      (row) =>
        row.day === props.inspection?.day && row.day !== trend.at(-1)?.day && row.minor !== null,
    );
    const first = trend.find((row) => row.minor !== null);
    const shown = selected ?? (month ? undefined : trend.at(-1));
    const change =
      shown && shown.minor !== null && first?.minor != null
        ? shown === first
          ? null
          : (BigInt(shown.minor) - BigInt(first.minor)).toString()
        : change_30d_minor;
    const { purpose } = account;
    const currency = account.currency;
    const kind = account.kind === "asset" ? tr("资产账户") : tr("负债账户");
    return (
      <Stack gap={8}>
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            justifyContent: "space-between",
            alignItems: "baseline",
            gap: 4,
          }}
        >
          <Caption
            text={
              selected
                ? dated(selected.day)
                : !account.checked_day && account.balance_minor !== null
                  ? tr("账面变动")
                  : account.kind === "liability"
                    ? tr("负债余额")
                    : tr("当前余额")
            }
          />
          <Caption
            text={`${purpose === null ? kind : PURPOSES[purpose]} · ${currency}${account.archived ? tr(" · 已归档") : ""}`}
          />
        </View>
        {account.balance_minor !== null && (
          <MoneyMetric
            scale="display"
            minor={selected?.minor ?? account.balance_minor}
            currency={currency}
            testID="asset-account-balance"
          />
        )}
        {account.balance_minor === null ? (
          <DesignText variant="title" testID="asset-account-balance">
            {tr("未设置起始余额")}
          </DesignText>
        ) : (
          <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "baseline", gap: 6 }}>
            {!shown && change !== null && <Caption text={tr("较 30 天前")} />}
            {change !== null && (
              <DesignText
                variant="callout"
                numeric
                tone={BigInt(change) > 0n ? "gain" : BigInt(change) < 0n ? "loss" : "muted"}
              >
                {shown && first
                  ? tr("较 %{day}：%{v}", {
                      day: dated(first.day),
                      v: displayAmount(change, currency, true),
                    })
                  : displayAmount(change, currency, true)}
              </DesignText>
            )}
            {selected && change === null && <Caption text={tr("区间起点")} />}
            {!selected && (
              <Caption
                text={
                  account.checked_day
                    ? tr("余额依据 %{day}", { day: dated(account.checked_day) })
                    : tr("未核对，不用于缺口预测")
                }
              />
            )}
          </View>
        )}
      </Stack>
    );
  };
}
function AccountRecords(props: {
  data: Detail;
  checksOpen: Signal<boolean>;
  checks: AssetPages<NaviExtension.AccountCheckRow>;
}) {
  return () => {
    const { opening, account } = props.data;
    const latest = props.data.checks.offset === 0 ? props.data.checks.items[0] : undefined;
    const backfill = !opening && !account.archived && props.data.can_backfill;
    return (
      <If when={backfill || props.data.checks.total > 0}>
        <Stack gap={0}>
          <If when={backfill}>
            <ActionRow
              label={tr("补录起始余额")}
              id="account-backfill-opening"
              run={{
                type: "account-action",
                id: account.id,
                target: { type: "backfill-opening" },
              }}
            />
          </If>
          <If when={props.data.checks.total > 0}>
            {backfill && <Hairline />}
            <HistoryDisclosure
              title={tr("余额核对历史")}
              subtitle={tr("%{v}%{v1} · %{total} 次核对", {
                v: account.checked_day ? dated(account.checked_day) : tr("尚未核对"),
                v1: latest?.status === "matched" ? tr(" · 相符") : "",
                total: props.data.checks.total,
              })}
              id="account-checks-toggle"
              expanded={props.checksOpen()}
              toggle={() => props.checksOpen.set(!props.checksOpen())}
            >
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
            </HistoryDisclosure>
          </If>
        </Stack>
      </If>
    );
  };
}

const CHART_MAX_MINOR = 100_000_000_000_000n;
function chartAmount(minor: string): number | null {
  const value = BigInt(minor);
  return value >= -CHART_MAX_MINOR && value <= CHART_MAX_MINOR ? Number(value) / 100 : null;
}
function Trend(props: { data: Detail; inspection: Signal<Inspection | null> }): JSX.Element {
  // The host guarantees that only days before the account's first
  // observation can be absent. Start the axis on that first dated value.
  const points = computed(
    () =>
      props.data.trend.flatMap(({ day, minor }) =>
        minor === null
          ? []
          : [
              {
                day,
                value: chartAmount(minor),
                exact: minor,
                amount: formatNativeAmount(minor, props.data.account.currency),
              },
            ],
      ),
    { equals: (old, next) => JSON.stringify(old) === JSON.stringify(next) },
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  return (
    <If
      when={safe()}
      else={
        <Stack gap={6}>
          <Caption text={tr("金额超出图形精确范围，以下保留每日完整金额。")} />
          {[points().slice(0, 16), points().slice(16)].map((group) => (
            <Facts
              items={group.map((point) => ({ title: dated(point.day), value: point.amount }))}
            />
          ))}
        </Stack>
      }
    >
      <InteractiveTrend
        formatDifference={(v) => displayAmount(v, props.data.account.currency, true)}
        height={104}
        label={tr("余额走势")}
        points={points()}
        compact
        headline={props.inspection}
        selectionKey={props.data.period ?? "month"}
        sparse
      />
    </If>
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
        id={`account-transaction-${index}`}
        run={{
          type: "account-action",
          id: props.account.id,
          target: { type: "open-transaction", id: row.id, day: row.day },
        }}
        subtitle={`${dated(row.day)} · ${row.time.slice(0, 5)}`}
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
    const checkedDay = row.checked_at.slice(0, 10);
    const time = row.checked_at.slice(11, 19);
    const when = checkedDay === row.day ? time : `${dated(checkedDay)} ${time}`;
    const title = tr("实测余额 · %{day}", { day: dated(row.day) });
    const subtitle = `${when} · ${STATUS[row.status]}`;
    const actual = formatNativeAmount(row.actual_minor, account.currency);
    if (!correction) {
      return <Facts items={[{ title, sub: subtitle, value: actual }]} />;
    }
    const adjustment = tr("调整 %{v}", {
      v: displayAmount(correction.minor, account.currency, true),
    });
    return (
      <ActionRow
        label={title}
        subtitle={subtitle}
        value={actual}
        valueDetail={adjustment}
        accessibilityLabel={`${title}, ${actual}, ${adjustment}, ${subtitle}`}
        id={`account-check-correction-${index}`}
        run={{
          type: "account-action",
          id: props.account.id,
          target: { type: "open-transaction", id: correction.id, day: correction.day },
        }}
      />
    );
  };
}
export function AccountPage(props: {
  data: Detail;
  checksOpen: Signal<boolean>;
  transactions: AssetPages<NaviExtension.AccountTransactionRow>;
  checks: AssetPages<NaviExtension.AccountCheckRow>;
  period: NaviExtension.HoldingPeriod;
  changePeriod: (period: NaviExtension.HoldingPeriod) => void;
}): JSX.Element {
  const data = () => props.data;
  const inspection = seriesSelection<Inspection | null>(() => data().period ?? "month", null);
  const hasBalance = () => data().account.balance_minor !== null;
  // The host supplies consecutive observations ending today. A first
  // balance (including zero) is dated above; a curve needs a second day.
  const hasTrend = () => data().trend.at(-2)?.minor != null;
  const act = (target: NaviExtension.AccountActionTarget) => ({
    type: "account-action" as const,
    id: data().account.id,
    target,
  });
  const facts = () => {
    const { account, opening } = data();
    return [
      {
        label: opening ? tr("起始余额 · %{day}", { day: dated(opening.day) }) : tr("起始余额"),
        value: opening ? formatNativeAmount(opening.minor, account.currency) : "—",
      },
      {
        label: tr("最近核对"),
        value: account.checked_day ? dated(account.checked_day) : tr("尚未核对"),
      },
    ];
  };
  return (
    <DetailPage
      testID="native-assets-account"
      summary={<AccountSummary data={data()} inspection={hasTrend() ? inspection() : null} />}
      chart={hasTrend() && <Trend data={data()} inspection={inspection} />}
      // Hosts that do not name the range can only supply a month.
      range={
        data().period && hasBalance() && (hasTrend() || data().period !== "month")
          ? {
              controlKey: "account-period",
              label: tr("期间"),
              value: props.period,
              options: ASSET_PERIODS,
              onChange: props.changePeriod,
            }
          : null
      }
      facts={hasBalance() ? facts() : []}
      primary={
        data().account.archived
          ? null
          : {
              icon: "check",
              label: hasBalance() ? tr("核对余额") : tr("设置起始余额"),
              id: "account-check-balance",
              run: act({ type: "check-balance" }),
            }
      }
      secondary={{
        icon: "pencil",
        label: data().account.kind === "liability" ? tr("还款") : tr("记一笔"),
        id: "account-record",
        run: act({ type: "record" }),
      }}
    >
      {hasBalance() && (
        <AccountRecords data={data()} checksOpen={props.checksOpen} checks={props.checks} />
      )}
      <Contributions />
      <Hairline />
      <Section>
        <TransactionsHeading count={data().transactions.total} />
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
    </DetailPage>
  );
}
