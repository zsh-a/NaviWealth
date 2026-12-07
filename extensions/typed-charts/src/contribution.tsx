import { signal, Text, View } from "nsh";
import { Grid, Line, Plot, Sankey } from "nsh/base/plot";
import { Action, Note, palette, Row, Section } from "../../native-sdk/ui";

// Illustrative data only: this package requests no domain grants.
const weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const weights = [null, 70.2, 70.1, null, 69.8, 69.9, 69.7];
const walks = [0, 2, 0, 1, 0, 1, 0];
const activity = [null, 0, 1, 2, 4, 1, null, 0, 2, 1, 3, null, 1, 0];
const nodes = ["Salary", "Other", "Income", "Saving", "Spend"].map((label) => ({ label }));
const links = [
  { source: 0, target: 2, value: 12 },
  { source: 1, target: 2, value: 8 },
  { source: 2, target: 3, value: 15 },
  { source: 2, target: 4, value: 5 },
];

function Meter(props: {
  label: string;
  value: number;
  max: number;
  display: string;
  progress?: boolean;
}) {
  const p = palette();
  const exact = () =>
    `${props.value} / ${props.max}${props.value > props.max ? " · Over limit" : ""}`;
  return (
    <View
      role={props.progress ? "progressbar" : "image"}
      accessibilityLabel={
        props.progress ? props.label : `${props.label}, ${props.display}, ${exact()}`
      }
      accessibilityValue={props.progress ? { text: exact() } : undefined}
      style={{ gap: 5, minWidth: 0 }}
    >
      <Row>
        <Note>{props.label}</Note>
        <Note>{props.display}</Note>
      </Row>
      <View
        testID="extension-chart-track"
        style={{ height: 6, borderRadius: 3, backgroundColor: p().line, width: "100%" }}
      >
        <View
          testID="extension-chart-fill"
          style={{
            height: 6,
            borderRadius: 3,
            width: `${Math.min(props.value / props.max, 1) * 100}%`,
            backgroundColor: props.value > props.max ? p().danger : p().accentInk,
          }}
        />
      </View>
    </View>
  );
}
function Dots(props: { label: string; values: number[]; summary: string; comparison?: string }) {
  const p = palette();
  const description = () =>
    [
      props.label,
      props.summary,
      ...weekdays.map((day, i) => `${day}: ${props.values[i]}${props.comparison ? " walks" : ""}`),
      props.comparison,
    ]
      .filter(Boolean)
      .join(", ");
  return (
    <View role="image" accessibilityLabel={description()} style={{ gap: 6, minWidth: 0 }}>
      <Row>
        <Note>{props.label}</Note>
        <Note>
          {props.summary}
          {props.comparison ? ` · ${props.comparison}` : ""}
        </Note>
      </Row>
      <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap" }}>
        {props.values.map((value, index) => (
          <View style={{ minWidth: 28, flex: 1, alignItems: "center", gap: 4 }}>
            <Note>{weekdays[index]}</Note>
            <View
              style={{
                width: 18,
                height: 18,
                borderRadius: 9,
                backgroundColor: value ? p().accentInk : p().line,
              }}
            />
            {props.comparison && <Note>{value}</Note>}
          </View>
        ))}
      </View>
    </View>
  );
}
function WeightChart() {
  const p = palette();
  const show = signal(false);
  const runs = [
    [
      { index: 1, value: 70.2 },
      { index: 2, value: 70.1 },
    ],
    [
      { index: 4, value: 69.8 },
      { index: 5, value: 69.9 },
      { index: 6, value: 69.7 },
    ],
  ];
  return (
    <View testID="extension-sparkline" style={{ gap: 8 }}>
      <Note>Example weight</Note>
      <Plot
        data={[]}
        xScale={{ type: "linear", domain: [0, 6] }}
        yScale={{ type: "linear", domain: [69.6, 70.3] }}
        interactive={false}
        accessibilityLabel="Example weight, Latest 2026-12-07: 69.7 kg"
        style={{ height: 120, padding: 8 }}
      >
        <Grid ticks={3} style={{ stroke: p().line, strokeWidth: 0.5 }} />
        {runs.map((run) => (
          <Line
            data={run}
            x="index"
            y="value"
            curve="linear"
            dot
            dotStyle={{ width: 4, height: 4, backgroundColor: p().accentInk }}
            style={{ stroke: p().accentInk, strokeWidth: 2 }}
          />
        ))}
      </Plot>
      <Action
        label={show() ? "Hide data" : "Show data"}
        run={() => show.update((value) => !value)}
      />
      {show() &&
        weights.map((value, index) => (
          <Row>
            <Note>{`2026-12-0${index + 1}`}</Note>
            <Note>{value === null ? "No record" : `${value} kg`}</Note>
          </Row>
        ))}
    </View>
  );
}
function CalendarChart() {
  const p = palette();
  return (
    <View style={{ gap: 8 }}>
      <Note>Example activity</Note>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 4 }}>
        {activity.map((value, index) => (
          <View
            role="image"
            accessibilityLabel={`2026-12-${String(index + 1).padStart(2, "0")}: ${value === null ? "No record" : `${value} walks`}`}
            style={{
              width: "13%",
              minHeight: 30,
              borderRadius: 6,
              alignItems: "center",
              justifyContent: "center",
              backgroundColor:
                value === null ? p().surface2 : value === 0 ? p().line : p().accentSoft,
            }}
          >
            <Text style={{ color: p().ink, fontSize: 13 }}>{value === null ? "—" : value}</Text>
          </View>
        ))}
      </View>
    </View>
  );
}
function FlowChart() {
  const p = palette();
  const show = signal(false);
  return (
    <View testID="extension-sankey" style={{ gap: 8 }}>
      <Note>Example flows</Note>
      <Plot
        data={nodes}
        interactive={false}
        accessibilityLabel="Example flows, 20 CNY"
        style={{ height: 160 }}
      >
        <Sankey
          links={links}
          nodeLabel="label"
          nodeWidth={12}
          nodePadding={7}
          nodeCornerRadius={3}
          nodeLabelStyle={{ fontSize: 11, color: p().muted }}
          nodeStyle={{ fill: p().accentInk }}
          linkStyle={{ fill: p().accentSoft }}
        />
      </Plot>
      <Action
        label={show() ? "Hide data" : "Show data"}
        run={() => show.update((value) => !value)}
      />
      {show() &&
        links.map((link) => (
          <Row>
            <Note>{`${nodes[link.source].label} → ${nodes[link.target].label}`}</Note>
            <Note>{link.value} CNY</Note>
          </Row>
        ))}
    </View>
  );
}
export function Contribution() {
  return (
    <>
      <Section glass title="Habit dashboard">
        <Text style={{ fontSize: 30, color: palette()().ink }}>460 mg</Text>
        <Note>Estimated today</Note>
        <Meter label="Daily limit" value={460.5} max={400} display="Over limit" progress />
        <Meter label="Coffee" value={1.5} max={3} display="1.5 cups" />
        <Meter label="Tea" value={1} max={3} display="1 cup" />
        <Dots label="Walks" values={walks} summary="4 walks" comparison="+1" />
        <Dots label="Vitamin D" values={[0, 1, 1, 0, 0, 1, 0]} summary="3/7" />
      </Section>
      <Section glass title="Chart examples · sample data">
        <WeightChart />
        <CalendarChart />
        <FlowChart />
      </Section>
    </>
  );
}
