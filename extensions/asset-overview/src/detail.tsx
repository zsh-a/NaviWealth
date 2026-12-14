import { DesignText } from "naviwealth-sdk/ui";
import { View } from "nsh";
import { tr } from "./i18n";

export function TransactionsHeading(props: { count: number }) {
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "baseline",
        flexWrap: "wrap",
        justifyContent: "space-between",
        gap: 6,
      }}
    >
      <DesignText variant="headline">{tr("交易记录")}</DesignText>
      {props.count > 0 && (
        <DesignText variant="caption" tone="muted">
          {tr("%{total} 笔", { total: props.count })}
        </DesignText>
      )}
    </View>
  );
}
