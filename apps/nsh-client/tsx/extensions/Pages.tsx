import type { NaviExtension } from "naviwealth-sdk/types";
import { cleanup, computed, effect, untracked, View } from "nsh";
import type { Accessor } from "nsh";
import { NativePages } from "naviwealth/native";
import type { FeatureInput, PageScope } from "naviwealth-sdk/runtime";
import {
  isLinked,
  loadModule,
  Recovery,
  RenderModule,
  type ModuleRef,
} from "naviwealth-sdk/modules";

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

function observe<T>(connect: () => Promise<Accessor<T>>) {
  const source = computed(async () => connect());
  return {
    value: () => source()?.(),
    error: () => (source.state() === "errored" ? String(source.error()) : null),
    retry: () => source.refetch(),
  };
}

export function watchNavigation() {
  const nav = observe(() => NativePages.navigation() as Promise<Accessor<Navigation>>);
  // Link one built-in provider at a time after the active tab has settled.
  // No hidden components, query subscriptions or third-party module execution.
  // The actual mount shares the in-flight import and owns recovery on failure.
  effect(() => {
    const current = nav.value();
    if (!current?.home) return;
    const tabs = (["today", "records", "assets", "review"] as const).filter((tab) => {
      const page = current.providers[tab];
      return tab !== current.tab && page?.bundled && !isLinked(page);
    });
    if (!tabs.length) return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const next = async () => {
      const tab = tabs.shift();
      if (!tab || cancelled) return;
      const page = current.providers[tab]!;
      try {
        await loadModule(page.extension, page.module, { type: "tab", tab });
      } catch {
        // importModule drops rejected revisions; opening the tab retries.
      }
      if (!cancelled && tabs.length) timer = setTimeout(next, 180);
    };
    timer = setTimeout(next, 480);
    cleanup(() => {
      cancelled = true;
      clearTimeout(timer);
    });
  });
  return nav;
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
        {(item) => {
          const { page, scope } = untracked(item);
          return (
            page && (
              <RenderModule
                exportName="Page"
                module={page}
                scope={scope}
                input={input()}
                active={!!nav.value()?.feature && nav.value()?.features.length === props.depth + 1}
              />
            )
          );
        }}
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
  const placement = observe(
    () => NativePages.contextualContributions() as Promise<Accessor<Placement | null>>,
  );
  const entries = () => {
    const current = placement.value();
    return current?.modules.map((module) => ({ module, scope: current.scope })) ?? [];
  };
  return (
    <View style={{ minWidth: 0 }}>
      {placement.error() && <Recovery error={placement.error()} retry={placement.retry} />}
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
