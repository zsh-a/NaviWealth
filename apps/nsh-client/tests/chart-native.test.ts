import { test } from "nsh/test";
import { verifyCharts } from "./chart-flow";

test(
  "native chart inspection retains exact dated values and yields vertical scrolling",
  () => verifyCharts(true),
  120000,
);
