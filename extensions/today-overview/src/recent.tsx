import { JournalRow, type useJournalActions } from "naviwealth-sdk/journal";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignIcon, DesignText, pressed } from "naviwealth-sdk/ui";
import { computed, View } from "nsh";
import { Button } from "nsh/base";
import type { TodayActions } from "./format";
import { tr } from "./i18n";

const PREVIEW = 3;
// A weigh-in and wearable observation may already be in the daily brief.
export const PAGE_SIZE = PREVIEW + 2;
export function Recent(
  props: TodayActions & {
    data?: NaviExtension.RecordsResult;
    bodyDay?: string;
    hasGarmin: boolean;
    actions: ReturnType<typeof useJournalActions>;
  },
) {
  const total = computed(() => props.data?.page.total);
  const preview = computed(() =>
    (props.data?.page.items ?? [])
      .filter(
        ({ record }) =>
          !(record.kind === "weight" && record.day === props.bodyDay) &&
          !(record.kind === "garmin" && props.hasGarmin),
      )
      .slice(0, PREVIEW),
  );
  return (
    <If when={!!total()}>
      <Button
        testID="extension-action-all-today-records"
        accessibilityLabel={tr("当日明细 (%{total})", { total: total() ?? 0 })}
        onPress={() => props.action("day-records")}
        style={{
          minHeight: 48,
          justifyContent: "center",
          backgroundColor: "transparent",
        }}
        activeStyle={pressed("row")}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          {preview().length > 0 && <DesignText variant="headline">{tr("最近记录")}</DesignText>}
          <View style={{ flexDirection: "row", alignItems: "center", gap: 3 }}>
            <DesignText variant="caption" tone={preview().length ? "muted" : "accent"}>
              {preview().length ? tr("全部") : tr("当日明细 (%{total})", { total: total() ?? 0 })}
            </DesignText>
            <DesignIcon icon="chevron" size={15} tone="muted" />
          </View>
        </View>
      </Button>
      <Each of={preview()} key={({ record }) => `${record.kind}:${record.id}`}>
        {(latest, index) => (
          <JournalRow
            row={latest()}
            compact={
              !preview().some(
                (other) =>
                  other.record.id !== latest().record.id &&
                  other.title === latest().title &&
                  other.record.kind === latest().record.kind,
              )
            }
            id={["latest-record", "previous-record", "earlier-record"][index()]}
            last={index() === preview().length - 1}
            actions={props.actions}
          />
        )}
      </Each>
    </If>
  );
}
