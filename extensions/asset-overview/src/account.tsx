import { DetailPage } from "naviwealth-sdk/assets/detail";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Contributions,
  assetDate as dated,
  Facts,
  HistoryDisclosure,
  InfoRow,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { narrowReadout, ReadoutSlot } from "naviwealth-sdk/charts/readout";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline, seriesSelection } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, View } from "nsh";
import type { AssetPages } from "./continuous";
import { TransactionsHeading } from "./detail";
import { Comparison, type PeriodComparison } from "./history";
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
    const period = props.data.period ?? "month";
    const selected = trend.find(
      (row) =>
        row.day === props.inspection?.day && row.day !== trend.at(-1)?.day && row.minor !== null,
    );
    const first = trend.find((row) => row.minor !== null);
    const end = selected ?? trend.at(-1);
    /** The whole range by name, or the days it was really observed on. */
    const change = (): PeriodComparison | null => {
      if (!end?.minor) {
        return null;
      }
      const against = (day: string, minor: string, label?: string) => ({
        value: (BigInt(end.minor ?? "0") - BigInt(minor)).toString(),
        from: day,
        baseline: minor,
        day: end.day,
        currency: account.currency,
        label,
      });
      const named = ASSET_PERIODS.find((item) => item.value === period)?.label;
      if (!selected && period === "month" && change_30d_minor !== null) {
        return against(
          shiftDay(end.day, -30),
          (BigInt(end.minor) - BigInt(change_30d_minor)).toString(),
          named,
        );
      }
      return !first?.minor || first.day === end.day
        ? null
        : against(
            first.day,
            first.minor,
            !selected && period !== "all" && first === trend[0] ? named : undefined,
          );
    };
    const compared = change();
    const { purpose } = account;
    const currency = account.currency;
    return (
      <Stack gap={8}>
        <View
          style={{
            flexDirection: narrowReadout() ? "column" : "row",
            justifyContent: "space-between",
            alignItems: narrowReadout() ? "flex-start" : "baseline",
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
            text={`${purpose === null ? "" : `${PURPOSES[purpose]} · `}${currency}${account.archived ? tr(" · 已归档") : ""}`}
          />
        </View>
        {account.balance_minor !== null && (
          <ReadoutSlot variant="display">
            <MoneyMetric
              scale="display"
              minor={selected?.minor ?? account.balance_minor}
              currency={currency}
              testID="asset-account-balance"
            />
          </ReadoutSlot>
        )}
        {account.balance_minor === null ? (
          <DesignText variant="title" testID="asset-account-balance">
            {tr("未设置起始余额")}
          </DesignText>
        ) : (
          <ReadoutSlot variant="subhead" lines={narrowReadout() ? 2 : 1}>
            <View
              style={{
                flexDirection: narrowReadout() ? "column" : "row",
                alignItems: narrowReadout() ? "flex-start" : "baseline",
                columnGap: 6,
              }}
            >
              {compared && <Comparison {...compared} />}
              {selected && !compared && <Caption text={tr("区间起点")} />}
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
          </ReadoutSlot>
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
    const { opening, account, checks } = props.data;
    const latest = checks.offset === 0 ? checks.items[0] : undefined;
    const backfill = !opening && !account.archived && props.data.can_backfill;
    return (
      <HistoryDisclosure
        title={tr("余额核对")}
        subtitle={
          !account.checked_day ? tr("尚未核对") : latest ? STATUS[latest.status] : undefined
        }
        value={checks.total > 0 ? String(checks.total) : undefined}
        id="account-checks-toggle"
        expanded={props.checksOpen()}
        toggle={() => props.checksOpen.set(!props.checksOpen())}
      >
        <Stack gap={0}>
          <If when={checks.total > 0}>
            <ContinuousList
              items={props.checks.items()}
              keyExtractor={(row) => row.id}
              resource={props.checks}
              autoLoad={false}
              testID="account-checks"
            >
              {(row, index) => (
                <Stack gap={0}>
                  {index() > 0 && <Hairline />}
                  <CheckRow row={row()} account={props.data.account} index={index()} />
                </Stack>
              )}
            </ContinuousList>
            <Hairline />
          </If>
          {backfill ? (
            <ActionRow
              label={tr("补录起始余额")}
              id="account-backfill-opening"
              run={{
                type: "account-action",
                id: account.id,
                target: { type: "backfill-opening" },
              }}
            />
          ) : (
            <InfoRow
              label={tr("起始余额")}
              subtitle={opening ? dated(opening.day) : undefined}
              value={opening ? formatNativeAmount(opening.minor, account.currency) : "—"}
            />
          )}
        </Stack>
      </HistoryDisclosure>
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
        height={200}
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
        value={formatNativeAmount(row.minor, account.currency, true)}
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
    >
      {hasBalance() && (
        <AccountRecords data={data()} checksOpen={props.checksOpen} checks={props.checks} />
      )}
      <Contributions />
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
