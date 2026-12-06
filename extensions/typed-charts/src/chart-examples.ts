// Synthetic data demonstrate missing observations and conserved flow totals.
export const chartExamples: NaviExtension.View = {
  type: "card",
  title: "Chart examples · sample data",
  children: [
    {
      type: "sparkline",
      label: "Example weight",
      unit: "kg",
      points: [
        { day: "2026-12-01", value: null },
        { day: "2026-12-02", value: 70.2 },
        { day: "2026-12-03", value: 70.1 },
        { day: "2026-12-04", value: null },
        { day: "2026-12-05", value: 69.8 },
        { day: "2026-12-06", value: 69.9 },
        { day: "2026-12-07", value: 69.7 },
      ],
    },
    {
      type: "calendar-heatmap",
      label: "Example activity",
      unit: "walks",
      start: "2026-12-01",
      values: [null, 0, 1, 2, 4, 1, null, 0, 2, 1, 3, null, 1, 0],
      max: 4,
    },
    {
      type: "sankey",
      label: "Example flows",
      unit: "CNY",
      columns: [
        [
          { key: "a", label: "Salary", value: 12 },
          { key: "b", label: "Other", value: 8 },
        ],
        [{ key: "all", label: "Income", value: 20 }],
        [
          { key: "c", label: "Saving", value: 15 },
          { key: "d", label: "Spend", value: 5 },
        ],
      ],
      links: [
        { from: "a", to: "all", value: 12 },
        { from: "b", to: "all", value: 8 },
        { from: "all", to: "c", value: 15 },
        { from: "all", to: "d", value: 5 },
      ],
    },
  ],
};
