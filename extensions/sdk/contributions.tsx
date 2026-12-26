import { NativeContribution, NativePages } from "naviwealth/native";
import { type Accessor, cleanup, computed } from "nsh";
import type { NaviExtension } from "./index";
import { type ModuleRef, Recovery, RenderModule } from "./modules";
import { type PageScope, section } from "./runtime";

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
  const target = section(() => ({
    extension: props.extension,
    scope: props.scope,
    kind: props.kind,
    selection: props.selection,
  }));
  const source = computed(async ({ signal }) => {
    const { extension, scope, kind, selection } = target();
    let mount: number | undefined;
    cleanup(() => {
      if (mount !== undefined) {
        void NativePages.unmountContribution(mount);
      }
    });
    const id = await NativePages.mountContribution(extension, scope, kind, selection);
    if (signal.aborted) {
      await NativePages.unmountContribution(id);
      return;
    }
    mount = id;
    return NativePages.contributions(extension, scope, kind, selection) as Promise<
      Accessor<Placement>
    >;
  });
  const placement = () => (source.state() === "ready" ? source()?.() : undefined);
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
      {source.state() === "errored" && (
        <Recovery error={source.error()} retry={() => source.refetch()} />
      )}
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

/** The host combines the provider's pending work with private reminders.
 * Only the owner's tap dispatches an action, in the original page scope. */
export function TodaySuggestions(props: {
  extension: string;
  scope: PageScope;
  pending?: readonly {
    target: Extract<
      NaviExtension.TodayAction,
      "statement-file" | "statement-import" | "review-draft" | "records" | "review"
    >;
    label: string;
    subtitle?: string;
  }[];
}) {
  return (
    <NativeContribution
      extension={props.extension}
      scope={JSON.stringify(props.scope)}
      kind="today"
      placement="suggestions"
      pending={JSON.stringify(props.pending)}
    />
  );
}
