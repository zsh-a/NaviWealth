import { DesignReviewTools } from "naviwealth/native";
import { command } from "naviwealth-sdk/commands";
import { Contribution } from "naviwealth-sdk/contributions";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Screen } from "naviwealth-sdk/ui";
import { fontScale, signal, windowSize } from "nsh";
import { BodyPage } from "./body";
import { EventDetailPage, EventsPage } from "./events";
import { FinanceBreakdownPage, FinancePage } from "./finance";
import { tr } from "./i18n";
import { Overview } from "./overview";
import { ID, type PageProps } from "./page-types";
import { PeriodSwitch } from "./period";
import { ReadingPage } from "./reading";
import { DEFAULT_SELECTION, detail, reviewCalendar } from "./selection";
import { Label, PageStack } from "./ui";

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-review")) {
    const denied = <Label>{tr("请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。")}</Label>;
    return props.scope.type === "tab" ? <Screen title={tr("回顾")}>{denied}</Screen> : denied;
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
  const initial = feature?.selection ?? DEFAULT_SELECTION;
  const calendar = reviewCalendar(initial, feature && "day" in feature ? (feature.day ?? "") : "");
  const page: PageProps = {
    get scope() {
      return props.scope;
    },
    selection: initial,
    calendar,
    run,
    contributions: (selection) => (
      <Contribution kind="review" extension={ID} scope={props.scope} selection={selection} />
    ),
  };
  const { selection } = calendar;
  const headerSwitch = () => props.scope.type === "tab" && windowSize().width / fontScale() >= 340;
  const content = () => {
    switch (feature?.route) {
      case "finance":
        return (
          <FinancePage netFirst={feature.lead === "net-worth"} {...page} active={props.active} />
        );
      case "finance-breakdown":
        return <FinanceBreakdownPage {...page} active={props.active} feature={feature} />;
      case "body":
        return (
          <BodyPage
            day={feature.day}
            weightFirst={feature.lead === "weight"}
            {...page}
            active={props.active}
          />
        );
      case "events":
        return <EventsPage {...page} active={props.active} />;
      case "event-records":
        return <EventDetailPage {...page} active={props.active} feature={feature} />;
      case "reading":
        return <ReadingPage {...page} active={props.active} />;
      default:
        return (
          <Overview
            {...page}
            active={props.active}
            selection={selection()}
            headerSwitch={headerSwitch()}
          />
        );
    }
  };
  const body = () => (
    <>
      {() =>
        failure() ? (
          <DesignText tone="danger" variant="callout">
            {failure()}
          </DesignText>
        ) : null
      }
      {content()}
    </>
  );
  return props.scope.type === "tab" ? (
    <Screen
      title={tr("回顾")}
      testID="native-review-overview"
      pinTitle
      tab="review"
      control={
        <>
          {headerSwitch() && <PeriodSwitch calendar={calendar} />}
          <DesignReviewTools />
        </>
      }
    >
      {body()}
    </Screen>
  ) : (
    <PageStack testID={`native-review-${feature?.route ?? "overview"}`}>{body()}</PageStack>
  );
}
