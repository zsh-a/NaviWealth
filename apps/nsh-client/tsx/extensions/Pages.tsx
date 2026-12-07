import { cleanup, signal, View } from "nsh";
import type { Accessor } from "nsh";
import { NativePages } from "naviwealth/native";
import type { PageScope } from "../../../../extensions/native-sdk/runtime";
import { Recovery, RenderModule, type ModuleRef } from "../../../../extensions/native-sdk/modules";

interface Feature {
  extension: string;
  scope: PageScope;
  page: ModuleRef | null;
}
interface Navigation {
  tab: NaviExtension.PageTab;
  home: boolean;
  providers: Record<NaviExtension.PageTab, ModuleRef | null>;
  feature: Feature | null;
  features: Feature[];
  settings: ModuleRef | null;
}

function watchNavigation() {
  const source = signal<Accessor<Navigation> | null>(null);
  const error = signal<string | null>(null);
  let live = true;
  cleanup(() => {
    live = false;
  });
  function connect() {
    error.set(null);
    void NativePages.navigation().then(
      (value) => {
        if (live) source.set(value as Accessor<Navigation>);
      },
      (problem) => {
        if (live) error.set(String(problem));
      },
    );
  }
  connect();
  return { value: () => source()?.(), error, retry: connect };
}

export function TabPage(props: { tab: NaviExtension.PageTab }) {
  const nav = watchNavigation();
  const scope: PageScope = { type: "tab", tab: props.tab };
  const page = () => nav.value()?.providers[props.tab];
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      <Each of={page() ? [page()!] : []} key={(item) => JSON.stringify(item)}>
        {(item) => (
          <RenderModule
            exportName="Page"
            module={item()}
            scope={scope}
            active={nav.value()?.home === true && nav.value()?.tab === props.tab}
          />
        )}
      </Each>
    </View>
  );
}

export function FeaturePage(props: { depth: number }) {
  const nav = watchNavigation();
  const feature = () => nav.value()?.features?.[props.depth];
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      <Each of={feature() ? [feature()!] : []} key={(item) => JSON.stringify(item)}>
        {(item) =>
          item().page && (
            <RenderModule
              exportName="Page"
              module={item().page!}
              scope={item().scope}
              active={JSON.stringify(nav.value()?.feature) === JSON.stringify(item())}
            />
          )
        }
      </Each>
    </View>
  );
}

export function SettingsPage() {
  const nav = watchNavigation();
  const entries = () => {
    const page = nav.value()?.settings;
    return page ? [page] : [];
  };
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      <Each of={entries()} key={(item) => JSON.stringify(item)}>
        {(item) => (
          <RenderModule
            exportName="Contribution"
            module={item()}
            scope={{ type: "settings" }}
            active={true}
          />
        )}
      </Each>
    </View>
  );
}

export function ContextualPage() {
  interface Placement {
    scope: PageScope;
    modules: ModuleRef[];
  }
  const source = signal<Accessor<Placement | null> | null>(null);
  const error = signal<string | null>(null);
  let live = true;
  cleanup(() => {
    live = false;
  });
  function connect() {
    error.set(null);
    void NativePages.contextualContributions().then(
      (value) => {
        if (live) {
          source.set(value as Accessor<Placement | null>);
        }
      },
      (problem: unknown) => {
        if (live) {
          error.set(String(problem));
        }
      },
    );
  }
  connect();
  const entries = () => {
    const placement = source()?.();
    return placement?.modules.map((module) => ({ module, scope: placement.scope })) ?? [];
  };
  return (
    <View style={{ minWidth: 0 }}>
      {error() && <Recovery error={error()} retry={connect} />}
      <Each of={entries()} key={(item) => JSON.stringify(item)}>
        {(item) => (
          <RenderModule
            exportName="Contribution"
            module={item().module}
            scope={item().scope}
            active={true}
          />
        )}
      </Each>
    </View>
  );
}
