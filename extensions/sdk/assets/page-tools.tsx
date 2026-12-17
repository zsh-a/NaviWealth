import type { JSX } from "nsh";
import { signal } from "nsh";
import { command } from "../commands";
import type { NaviExtension } from "../index";
import { DesignText } from "../ui";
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
export function actionOwner(
  props: AssetPageProps,
  native: ReturnType<typeof useCommand>,
  children: () => JSX.Element,
) {
  return (
    <AssetActions.Provider
      value={(intent) => {
        if (props.active === false) {
          return;
        }
        if (typeof intent === "function") {
          intent();
        } else {
          native.run(intent);
        }
      }}
    >
      <AssetContributions.Provider value={props.contributions}>
        <ActionError error={native.error} />
        {children}
      </AssetContributions.Provider>
    </AssetActions.Provider>
  );
}
