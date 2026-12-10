import type { Accessor, JSX } from "nsh";
import { signal } from "nsh";
import type { NaviExtension } from "../index";
import type { QueryResource } from "../runtime";
import { command } from "../runtime";
import { DesignText, QueryContent } from "../ui";
import { AssetActions, AssetContributions } from "./ui";
export interface AssetPageProps {
  scope: NaviExtension.Scope;
  active?: boolean;
  contributions?: JSX.Element;
}

export function useCommand(extension: string, props: AssetPageProps) {
  const error = signal<string | null>(null);
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(extension, props.scope, intent).catch((problem: unknown) =>
      error.set(String(problem)),
    );
  }
  return { error, run };
}
export function ActionError(props: { error: () => string | null }): JSX.Element {
  return (
    <If when={props.error()}>
      <DesignText tone="danger" variant="body">
        {props.error()}
      </DesignText>
    </If>
  );
}
export function QueryView<T>(props: {
  query: QueryResource<T>;
  render: (value: Accessor<T>) => JSX.Element;
}) {
  return <QueryContent query={props.query} render={props.render} />;
}
export function object(value: NaviExtension.Json | undefined): Record<string, NaviExtension.Json> {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? value : {};
}
export function actionOwner(
  props: AssetPageProps,
  commandError: () => string | null,
  action: (id: string, payload?: NaviExtension.Json) => void,
  children: () => JSX.Element,
) {
  return (
    <AssetActions.Provider value={action}>
      <AssetContributions.Provider value={props.contributions}>
        <ActionError error={commandError} />
        {children}
      </AssetContributions.Provider>
    </AssetActions.Provider>
  );
}
