import { signal, Text } from "nsh";
import type { JSX } from "nsh/types";
import { command } from "../runtime";
import { BodyPage, TrendsPage } from "./body";
import { EventDetailPage, EventsPage } from "./events";
import { FinanceBreakdownPage, FinancePage } from "./finance";
import { NotesPage } from "./notes";
import { ReadingPage } from "./reading";
import { Overview } from "./overview";
import { DEFAULT_SELECTION, detail, type Selection } from "./selection";
import { ID, type PageProps } from "./page-types";
import { colors, Stack } from "./ui";

export function ReviewPage(props: {
  scope: NaviExtension.Scope;
  active?: boolean;
  contributions?: (selection: Selection) => JSX.Element;
}) {
  const failure = signal<string | null>(null);
  const run = (request: NaviExtension.Command) => {
    failure.set(null);
    // Native owns the business command (including consent/write confirmation).
    // This component only owns the immediate UI error state of its interaction.
    void command(ID, props.scope, request).catch((error: unknown) =>
      failure.set(error instanceof Error ? error.message : String(error)),
    );
  };
  const feature = detail(props.scope);
  const page: PageProps = {
    get scope() {
      return props.scope;
    },
    get active() {
      return props.active;
    },
    selection: feature?.selection ?? DEFAULT_SELECTION,
    run,
    contributions: props.contributions,
  };
  const content = () => {
    switch (feature?.route) {
      case "finance":
        return <FinancePage {...page} active={props.active} />;
      case "finance-breakdown":
        return <FinanceBreakdownPage {...page} active={props.active} feature={feature} />;
      case "body":
        return <BodyPage {...page} active={props.active} />;
      case "body-trends":
        return <TrendsPage {...page} active={props.active} />;
      case "events":
        return <EventsPage {...page} active={props.active} />;
      case "event-records":
      case "event-association":
        return <EventDetailPage {...page} active={props.active} feature={feature} />;
      case "notes":
        return <NotesPage {...page} active={props.active} />;
      case "reading":
        return <ReadingPage {...page} active={props.active} />;
      default:
        return <Overview {...page} active={props.active} />;
    }
  };
  return (
    <Stack gap={18} testID={`native-review-${feature?.route ?? "overview"}`}>
      {() =>
        failure() ? <Text style={{ color: colors().error, fontSize: 14 }}>{failure()}</Text> : null
      }
      {content()}
    </Stack>
  );
}
