import { signal, Text } from "nsh";
import { Contribution } from "../../native-sdk/contributions";
import { command, type NativePageProps } from "../../native-sdk/runtime";
import { BodyPage, TrendsPage } from "./body";
import { EventDetailPage, EventsPage } from "./events";
import { FinanceBreakdownPage, FinancePage } from "./finance";
import { NotesPage } from "./notes";
import { Overview } from "./overview";
import { ID, type PageProps } from "./page-types";
import { ReadingPage } from "./reading";
import { DEFAULT_SELECTION, detail } from "./selection";
import { colors, Label, Stack } from "./ui";

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-review")) {
    return <Label>请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。</Label>;
  }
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
    contributions: (selection) => (
      <Contribution kind="review" extension={ID} scope={props.scope} selection={selection} />
    ),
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
