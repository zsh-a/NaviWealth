const weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

// Synthetic metrics and dot counts, independent of the owner's live data.
export const habitDashboard: NaviExtension.View = {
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
            { label: "Coffee", value: 1.5, max: 3, display: "1.5 cups" },
            { label: "Tea", value: 1, max: 3, display: "1 cup" },
          ],
        },
      ],
    },
    { type: "dots-head", days: weekdays },
    {
      type: "dots",
      label: "Walks",
      values: [0, 2, 0, 1, 0, 1, 0],
      days: weekdays,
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
};
