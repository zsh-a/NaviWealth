import { ActionButton } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText } from "naviwealth-sdk/ui";
import { View } from "nsh";
import { tr } from "./i18n";

export function TransactionsHeading(props: {
  count: number;
  transfer?: string;
  explain?: NaviExtension.Command;
}) {
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        justifyContent: "space-between",
        gap: 6,
      }}
    >
      <DesignText variant="headline">{tr("交易记录")}</DesignText>
      {props.transfer ? (
        <ActionButton
          id="account-transfer"
          label={tr("转账")}
          variant="inline"
          size="compact"
          run={{ type: "account-action", id: props.transfer, target: { type: "transfer" } }}
        />
      ) : props.explain ? (
        <ActionButton
          id="ask-return"
          label={tr("解读收益")}
          variant="inline"
          size="compact"
          run={props.explain}
        />
      ) : (
        props.count > 0 && (
          <DesignText variant="caption" tone="muted">
            {tr("%{total} 笔", { total: props.count })}
          </DesignText>
        )
      )}
    </View>
  );
}
