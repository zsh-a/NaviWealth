import { formatMillionths } from "naviwealth-sdk/assets/money";
import {
  assetDate,
  formatObservedTime,
  HistoryDisclosure,
  InfoRow,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { InfiniteQueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal } from "nsh";
import { sourceLabel } from "./common";
import { tr } from "./i18n";

type Change = NaviExtension.ValuationChange;

function ChangeRow(props: { row: Change }): JSX.Element {
  return () => {
    const { row } = props;
    const retracted = row.value_scaled === "0" && row.source === "manual_retracted";
    return (
      <InfoRow
        label={`${row.currency ?? row.name} · ${assetDate(row.day)}`}
        subtitle={[
          sourceLabel(row.source),
          row.baseline ? tr("基线留存") : "",
          formatObservedTime(row.received_at),
        ]
          .filter(Boolean)
          .join(" · ")}
        value={retracted ? tr("已撤回") : formatMillionths(row.value_scaled)}
      />
    );
  };
}

/** Every saved rate, corrected or withdrawn, in the order it arrived. */
export function RateChanges(props: {
  resource: InfiniteQueryResource<NaviExtension.ValuationChangesResult, Change>;
}): JSX.Element {
  const open = signal(false);
  return (
    <If when={(props.resource.total() ?? 0) > 0}>
      <HistoryDisclosure
        id="rate-changes"
        title={tr("修改记录")}
        value={String(props.resource.total() ?? 0)}
        expanded={open()}
        toggle={() => open.set(!open())}
      >
        <ContinuousList
          items={props.resource.items()}
          keyExtractor={(row) => row.id}
          resource={props.resource}
          autoLoad={false}
          testID="changes"
        >
          {(row, index) => (
            <Stack gap={0} testID={`valuation-change-${index()}`}>
              <If when={index() > 0}>
                <Hairline />
              </If>
              <ChangeRow row={row()} />
            </Stack>
          )}
        </ContinuousList>
      </HistoryDisclosure>
    </If>
  );
}
