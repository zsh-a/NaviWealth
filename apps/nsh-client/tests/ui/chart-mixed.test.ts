import { test } from "nsh/test";
import { verifyCharts } from "./chart-flow";

test(
  "chart inspection retains exact dated values and yields vertical scrolling",
  () => verifyCharts(false),
  120000,
);
