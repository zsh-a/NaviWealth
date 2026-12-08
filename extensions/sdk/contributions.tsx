import { NativeContribution, NativePages } from "naviwealth/native";
import { type Accessor, cleanup, effect, signal } from "nsh";
import type { NaviExtension } from "./index";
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
  nativePlacement?: "all" | "quick-log" | "suggestions" | "none";
}) {
  const source = signal<Accessor<Placement> | null>(null);
  const error = signal<string | null>(null);
  const retry = signal(0);
  let generation = 0;
  let mount: number | undefined;
  function release() {
    if (mount !== undefined) {
      void NativePages.unmountContribution(mount);
      mount = undefined;
    }
  }
  cleanup(() => {
    generation++;
    release();
  });
  effect(() => {
    retry();
    const ticket = ++generation;
    release();
    source.set(null);
    error.set(null);
    void NativePages.mountContribution(props.extension, props.scope, props.kind, props.selection)
      .then(async (placement) => {
        if (ticket !== generation) {
          await NativePages.unmountContribution(placement);
          return;
        }
        mount = placement;
        const value = await NativePages.contributions(
          props.extension,
          props.scope,
          props.kind,
          props.selection,
        );
        if (ticket === generation) {
          source.set(value as Accessor<Placement>);
        }
      })
      .catch((problem: unknown) => {
        if (ticket === generation) {
          error.set(String(problem));
        }
      });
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
        placement={props.nativePlacement}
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

/** A Today provider may place the host suggestion cards separately from quick logs. */
export function TodaySuggestions(props: { extension: string; scope: PageScope }) {
  return (
    <NativeContribution
      extension={props.extension}
      scope={JSON.stringify(props.scope)}
      kind="today"
      placement="suggestions"
    />
  );
}
