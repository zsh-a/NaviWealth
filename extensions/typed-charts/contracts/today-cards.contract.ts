import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-today-charts",
    type: "view",
    case: {
      slot: "today-cards",
      inputs: {
        today: "2026-12-07",
        storage: {},
      },
      expected: {
        views: [
          {
            slot: "today-cards",
            view: {
              type: "card",
              title: "Habit dashboard",
              children: [
                {
                  type: "stack",
                  children: [
                    {
                      type: "metric",
                      value: "460 mg",
                      caption: "Estimated today",
                    },
                    {
                      type: "progress",
                      label: "Daily limit",
                      value: 460.5,
                      max: 400,
                      over: true,
                    },
                    {
                      type: "bars",
                      items: [
                        {
                          label: "Coffee",
                          value: 1.5,
                          max: 3,
                          display: "1.5 cups",
                        },
                        {
                          label: "Tea",
                          value: 1,
                          max: 3,
                          display: "1 cup",
                        },
                      ],
                    },
                  ],
                },
                {
                  type: "dots-head",
                  days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                },
                {
                  type: "dots",
                  label: "Walks",
                  values: [0, 2, 0, 1, 0, 1, 0],
                  days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                  unit: "walks",
                  showCount: true,
                  summary: "4 walks",
                  vs: "+1",
                },
                {
                  type: "dots",
                  label: "Vitamin D",
                  values: [0, 1, 1, 0, 0, 1, 0],
                  summary: "3/7",
                },
              ],
            },
          },
          {
            slot: "today-cards",
            view: {
              type: "card",
              title: "Chart examples · sample data",
              children: [
                {
                  type: "sparkline",
                  label: "Example weight",
                  unit: "kg",
                  points: [
                    {
                      day: "2026-12-01",
                      value: null,
                    },
                    {
                      day: "2026-12-02",
                      value: 70.2,
                    },
                    {
                      day: "2026-12-03",
                      value: 70.1,
                    },
                    {
                      day: "2026-12-04",
                      value: null,
                    },
                    {
                      day: "2026-12-05",
                      value: 69.8,
                    },
                    {
                      day: "2026-12-06",
                      value: 69.9,
                    },
                    {
                      day: "2026-12-07",
                      value: 69.7,
                    },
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
                      {
                        key: "a",
                        label: "Salary",
                        value: 12,
                      },
                      {
                        key: "b",
                        label: "Other",
                        value: 8,
                      },
                    ],
                    [
                      {
                        key: "all",
                        label: "Income",
                        value: 20,
                      },
                    ],
                    [
                      {
                        key: "c",
                        label: "Saving",
                        value: 15,
                      },
                      {
                        key: "d",
                        label: "Spend",
                        value: 5,
                      },
                    ],
                  ],
                  links: [
                    {
                      from: "a",
                      to: "all",
                      value: 12,
                    },
                    {
                      from: "b",
                      to: "all",
                      value: 8,
                    },
                    {
                      from: "all",
                      to: "c",
                      value: 15,
                    },
                    {
                      from: "all",
                      to: "d",
                      value: 5,
                    },
                  ],
                },
              ],
            },
          },
        ],
      },
    },
  },
]);
