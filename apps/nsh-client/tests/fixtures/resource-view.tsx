import { mount, signal, Text, View, type Accessor } from "nsh";
import { Button } from "nsh/base";
import { InteractiveTrend, type ChartPoint } from "naviwealth-sdk/assets/trend";
import { type QueryResource } from "naviwealth-sdk/runtime";
import { QueryContent, useSwitchHint } from "naviwealth-sdk/ui";

type Series = { period: string; points: ChartPoint[] };
const short: Series = {
  period: "short",
  points: [
    { day: "2026-12-04", value: 10, amount: "CNY 10.00" },
    { day: "2026-12-05", value: 20, amount: "CNY 20.00" },
  ],
};
const long: Series = {
  period: "long",
  points: [
    { day: "2026-11-01", value: 5, amount: "CNY 5.00" },
    { day: "2026-12-04", value: null, amount: null },
    { day: "2026-12-05", value: 35, amount: "CNY 35.00" },
  ],
};

function Fixture() {
  const display = signal<Series | undefined>(short);
  const loading = signal(false);
  const previous = signal(false);
  const error = signal<string | null>(null);
  let mounts = 0;
  // Deliberately drive the presentation contract directly; actual authorized
  // resource reads are exercised by the Assets and Review mixed flows.
  const query: QueryResource<Series> = {
    data: () => (previous() ? undefined : display()),
    display,
    loading,
    previous,
    error,
    retry: () => {
      error.set(null);
      loading.set(true);
    },
  };
  const hint = useSwitchHint(query);
  function Chart(props: { value: Accessor<Series> }) {
    const mount = ++mounts;
    return (
      <View>
        <Text testID="resource-mount">Mount {mount}</Text>
        <InteractiveTrend
          label="Fixture"
          compact={true}
          points={props.value().points}
          selectionKey={props.value().period}
          status={
            hint() === "updating"
              ? "正在更新…"
              : props.value().points.length === 0
                ? "暂无完整估值"
                : null
          }
        />
      </View>
    );
  }
  return (
    <View style={{ padding: 16, gap: 6 }}>
      <View style={{ flexDirection: "row", gap: 8 }}>
        <Button
          onPress={() => {
            previous.set(true);
            loading.set(true);
          }}
        >
          <Text>Request</Text>
        </Button>
        <Button
          onPress={() => {
            error.set("读取失败");
            loading.set(false);
          }}
        >
          <Text>Fail</Text>
        </Button>
        <Button
          onPress={() => {
            display.set(long);
            previous.set(false);
            loading.set(false);
          }}
        >
          <Text>Publish</Text>
        </Button>
      </View>
      <View style={{ flexDirection: "row", gap: 8 }}>
        <Button
          onPress={() => {
            display.set({ period: "empty", points: [] });
            previous.set(false);
            loading.set(false);
          }}
        >
          <Text>Empty</Text>
        </Button>
        <Button onPress={() => display.set({ ...short })}>
          <Text>Short</Text>
        </Button>
        <Button
          onPress={() =>
            display.set({
              period: "flat",
              points: short.points.map(({ day }) => ({ day, value: 8, amount: "CNY 8.00" })),
            })
          }
        >
          <Text>Flat</Text>
        </Button>
        <Button
          onPress={() => {
            display.set(undefined);
            previous.set(false);
            loading.set(false);
          }}
        >
          <Text>Clear</Text>
        </Button>
      </View>
      <QueryContent query={query} render={(value) => <Chart value={value} />} />
      <Text testID="after-resource">Unrelated content</Text>
    </View>
  );
}
mount(Fixture);
