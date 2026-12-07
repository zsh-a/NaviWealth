import { NativeContribution, NativePages } from "naviwealth/native";
import { type Accessor, cleanup, effect, signal } from "nsh";
import { type ModuleRef, Recovery, RenderModule } from "./modules";
import type { PageScope } from "./runtime";

interface Placement {
  active: boolean;
  scope: PageScope | null;
  modules: ModuleRef[];
}

/** A provider places contributions; each module owns its own native component. */
export function Contribution(props: {
  extension: string;
  scope: PageScope;
  kind: "today" | "review" | "account" | "holding";
  selection?: NaviExtension.ReviewSelection;
}) {
  const source = signal<Accessor<Placement> | null>(null);
  const error = signal<string | null>(null);
  const retry = signal(0);
  let generation = 0;
  cleanup(() => generation++);
  effect(() => {
    retry();
    const ticket = ++generation;
    source.set(null);
    error.set(null);
    void NativePages.contributions(props.extension, props.scope, props.kind, props.selection).then(
      (value) => {
        if (ticket === generation) {
          source.set(value as Accessor<Placement>);
        }
      },
      (problem: unknown) => {
        if (ticket === generation) {
          error.set(String(problem));
        }
      },
    );
  });
  const placement = () => source()?.();
  const entries = () => {
    const value = placement();
    const scope = value?.scope;
    return value && scope ? value.modules.map((module) => ({ module, scope })) : [];
  };
  return (
    <>
      <NativeContribution
        extension={props.extension}
        scope={JSON.stringify(props.scope)}
        kind={props.kind}
        selection={props.selection === undefined ? undefined : JSON.stringify(props.selection)}
      />
      {error() && <Recovery error={error()} retry={() => retry.update((value) => value + 1)} />}
      <Each of={entries()} key={(item) => JSON.stringify(item)}>
        {(item) => (
          <RenderModule
            exportName="Contribution"
            module={item().module}
            scope={item().scope}
            active={placement()?.active === true}
          />
        )}
      </Each>
    </>
  );
}
