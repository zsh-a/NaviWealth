import type { NaviExtension } from "naviwealth-sdk/types";
import { cleanup, signal, View } from "nsh";
import type { Accessor } from "nsh";
import { NativePages } from "naviwealth/native";
import type { FeatureInput, PageScope } from "naviwealth-sdk/runtime";
import { Recovery, RenderModule, type ModuleRef } from "naviwealth-sdk/modules";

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
  feature_input?: (FeatureInput & { depth: number }) | null;
  features: Feature[];
  settings: ModuleRef | null;
}

export function watchNavigation() {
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

type NavigationSource = ReturnType<typeof watchNavigation>;

export function TabPage(props: { tab: NaviExtension.PageTab; nav: NavigationSource }) {
  const nav = props.nav;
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

export function FeaturePage(props: { depth: number; nav: NavigationSource }) {
  const nav = props.nav;
  const feature = () => nav.value()?.features?.[props.depth];
  const input = () => {
    const event = nav.value()?.feature_input;
    return event?.depth === props.depth ? event : undefined;
  };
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
              input={input()}
              active={!!nav.value()?.feature && nav.value()?.features.length === props.depth + 1}
            />
          )
        }
      </Each>
    </View>
  );
}

export function SettingsPage(props: { nav: NavigationSource }) {
  const nav = props.nav;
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
