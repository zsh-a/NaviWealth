import { displayAmount } from "naviwealth-sdk/assets/money";
import { Caption, DistributionBar, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Hairline, Reveal } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal } from "nsh";
import { tr } from "./i18n";

const LABELS: Partial<Record<string, string>> = {
  holdings: tr("持仓"),
  bank: tr("银行账户"),
  wallet: tr("电子钱包"),
  cash: tr("现金"),
  brokerage: tr("证券资金"),
  "unclassified-cash": tr("资金账户"),
};
export function shareLabel(tenths: number): string {
  return `${(tenths / 10).toFixed(1)}%`;
}

/** How the assets are split. The groups below already list every member, so
 * the bar opens only into currencies, and only when there are several. */
export function AllocationOverview(props: {
  allocation: NaviExtension.PortfolioAllocationSummary;
}): JSX.Element {
  const open = signal(false);
  const currencies = () => props.allocation.by_currency;
  const several = () => currencies().length > 1;
  const bar = () => {
    const types = props.allocation.by_type;
    return (types.length > 1 ? types : currencies()).map((slice) => ({
      label: LABELS[slice.key] ?? slice.key,
      value: slice.share_tenths,
      share: shareLabel(slice.share_tenths),
    }));
  };
  return (
    <Stack gap={4}>
      <If when={bar().length > 1}>
        <Reveal
          open={several() && open()}
          gap={4}
          content={
            <Stack gap={0} testID="native-assets-allocation">
              <Each of={currencies()} key={(slice) => slice.key}>
                {(slice, index) => (
                  <Stack gap={0}>
                    {index() > 0 && <Hairline />}
                    <InfoRow
                      label={slice().key}
                      subtitle={shareLabel(slice().share_tenths)}
                      value={displayAmount(slice().minor, "CNY")}
                    />
                  </Stack>
                )}
              </Each>
            </Stack>
          }
        >
          <DistributionBar
            label={tr("资产分布")}
            id="open-allocation"
            expanded={several() ? open() : undefined}
            run={() => open.set(!open())}
            items={bar()}
          />
        </Reveal>
      </If>
      <If when={props.allocation.negative_asset_accounts > 0}>
        <Caption
          text={tr("分布不含 %{n} 个账户的负余额：%{v}", {
            n: props.allocation.negative_asset_accounts,
            v: Object.entries(props.allocation.negative_balances)
              .map(([code, minor]) => displayAmount(minor, code))
              .join(tr("、")),
          })}
        />
      </If>
    </Stack>
  );
}
