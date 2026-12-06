import { chartExamples } from "./chart-examples";
import { habitDashboard } from "./habit-dashboard";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "today-cards") {
    throw new Error("Unsupported invocation");
  }

  return {
    views: [
      { slot: "today-cards", view: habitDashboard },
      { slot: "today-cards", view: chartExamples },
    ],
  };
}
