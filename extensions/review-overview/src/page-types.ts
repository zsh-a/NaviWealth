import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh/types";
import type { ReviewCalendar, Selection } from "./selection";

export const ID = "review-overview";
export type Action = (command: NaviExtension.Command) => void;
export type PageProps = {
  scope: NaviExtension.Scope;
  active?: boolean;
  selection: Selection;
  calendar: ReviewCalendar;
  run: Action;
  contributions?: (selection: Selection) => JSX.Element;
};

export function openPage(run: Action, route: string, selection: Selection, params = {}) {
  run({ type: "open-page", route, params: { ...selection, ...params } });
}
