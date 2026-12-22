import { mount, platform, Scroll, signal, View } from "nsh";
import { FlowChart } from "naviwealth-sdk/assets/flow";
import { displayAmount } from "naviwealth-sdk/assets/money";
import { InteractiveTrend } from "naviwealth-sdk/assets/trend";
import { DesignText, palette } from "naviwealth-sdk/ui";

// Native device fixture: the production SDK with synthetic exact dated inputs.
// Neither the app's ledger nor its network or test-only host capabilities are involved.
function Charts() {
  const p = palette();
  const focus = signal<string | null>(null);
  const points = [
    { day: "2026-12-01", exact: "10023", value: 100.23, amount: "CNY 100.23" },
    { day: "2026-12-02", exact: "12541", value: 125.41, amount: "CNY 125.41" },
    { day: "2026-12-03", value: null, amount: null },
    { day: "2026-12-04", exact: "18012", value: 180.12, amount: "CNY 180.12" },
    { day: "2026-12-05", exact: "20097", value: 200.97, amount: "CNY 200.97" },
  ];
  return (
    <Scroll
      testID="chart-fixture-scroll"
      accessibilityLabel={platform.os}
      style={{ flex: 1, backgroundColor: p().canvas }}
    >
      <View style={{ padding: 20, gap: 16 }}>
        <DesignText variant="largeTitle">资产趋势</DesignText>
        <InteractiveTrend
          formatDifference={(v) => displayAmount(v, "CNY", true)}
          label="净资产走势"
          points={points}
          selectionKey="month"
        />
        <DesignText variant="headline">资产构成</DesignText>
        <FlowChart
          label="资产分布"
          currency="CNY"
          columns={[
            [{ key: "total", label: "正资产", value: 20097, color: 0 }],
            [
              { key: "holding", label: "持仓", value: 12097, color: 1, dimmed: focus() === "cash" },
              { key: "cash", label: "现金", value: 8000, color: 2, dimmed: focus() === "holding" },
            ],
          ]}
          links={[
            { from: "total", to: "holding", value: 12097 },
            { from: "total", to: "cash", value: 8000 },
          ]}
          onNodePress={(key) => focus.set(key === "total" ? null : key)}
        />
        <DesignText testID="chart-allocation-selected" accessibilityLabel={focus() ?? "全部"}>
          {focus() ?? "全部"}
        </DesignText>
        <View style={{ height: 520 }} />
        <DesignText>页面末尾</DesignText>
      </View>
    </Scroll>
  );
}
mount(Charts);
