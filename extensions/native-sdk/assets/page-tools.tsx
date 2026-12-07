import type { JSX, Signal } from "nsh";
import { effect, signal } from "nsh";
import { Button } from "nsh/base";
import type { QueryResource } from "../runtime";
import { command } from "../runtime";
import { palette } from "../ui";
import { AssetActions, AssetContributions, AssetPalette, Caption, Stack } from "./ui";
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
      <Caption text={props.error()} />
    </If>
  );
}
export function QueryView<T>(props: {
  query: QueryResource<T>;
  render: (value: T) => JSX.Element;
}) {
  // Only this data-dependent section updates; its controls and owning route
  // remain mounted, including on an unrelated query or tab change.
  return (
    <Stack>
      {() => {
        const value = props.query.data();
        return value === undefined ? null : props.render(value);
      }}
      <If when={props.query.loading() && props.query.data() === undefined}>
        <Caption text="正在读取…" />
      </If>
      <If when={props.query.error()}>
        <Caption text={props.query.error()} />
        <Button onPress={props.query.retry} accessibilityLabel="重试">
          重试
        </Button>
      </If>
    </Stack>
  );
}
export function pageOffset<T>(page: NaviExtension.Page<T>) {
  return Math.min(page.offset, Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
}
export function clamp<T>(
  value: () => T | undefined,
  select: (data: T) => NaviExtension.Page<unknown>,
  at: Signal<number>,
) {
  effect(() => {
    const data = value();
    if (data !== undefined) {
      const page = select(data);
      const next = pageOffset(page);
      if (page.offset === at() && next !== at()) {
        at.set(next);
      }
    }
  });
}
export function object(value: NaviExtension.Json | undefined): Record<string, NaviExtension.Json> {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? value : {};
}
export function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}
export function actionOwner(
  props: AssetPageProps,
  commandError: () => string | null,
  action: (id: string, payload?: NaviExtension.Json) => void,
  children: () => JSX.Element,
) {
  const p = palette();
  return (
    <AssetPalette.Provider value={p}>
      <AssetActions.Provider value={action}>
        <AssetContributions.Provider value={props.contributions}>
          <ActionError error={commandError} />
          {children}
        </AssetContributions.Provider>
      </AssetActions.Provider>
    </AssetPalette.Provider>
  );
}
