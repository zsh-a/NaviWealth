import type { NaviExtension } from "naviwealth-sdk/types";
import { cleanup, computed, effect, lifecycle, untracked, View } from "nsh";
import type { Accessor } from "nsh";
import { BackHandler } from "nsh/mobile";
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
  type Providers = Record<NaviExtension.PageTab, ModuleRef | null>;
  const providers = observe(() => NativePages.tabProviders() as Promise<Accessor<Providers>>);
  // NSH runs Rust back listeners before all JS listeners. Register the
  // shell fallback here first so the active page can close its own controls.
  BackHandler.on("press", () => {
    const page = nav.value();
    if (!page?.home || page.tab === "today") return false;
    void NativePages.returnToToday();
    return true;
  });
  // Link one built-in provider at a time after the active tab has settled.
  // No hidden components, query subscriptions or third-party module execution.
  // The actual mount shares the in-flight import and owns recovery on failure.
  effect(() => {
    const current = nav.value();
    const available = providers.value();
    if (!current?.home || !available || lifecycle() !== "active") return;
    const tabs = (["today", "records", "assets", "review"] as const).filter((tab) => {
      const page = available[tab];
      return tab !== current.tab && page?.bundled && !isLinked(page);
    });
    if (!tabs.length) return;
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const next = async () => {
      const tab = tabs.shift();
      if (!tab || cancelled) return;
      const page = available[tab]!;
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
  return { ...nav, providers };
}

type NavigationSource = ReturnType<typeof watchNavigation>;

// Keep unchanged entries mounted when another provider or feature changes.
function mount<T>(read: () => T | null | undefined) {
  type Entry = { key: string; value: T };
  return computed((previous?: Entry[]): Entry[] => {
    const value = read();
    if (!value) return previous?.length === 0 ? previous : [];
    const key = JSON.stringify(value);
    return previous?.[0]?.key === key ? previous : [{ key, value }];
  });
}

export function TabPage(props: { tab: NaviExtension.PageTab; nav: NavigationSource }) {
  const nav = props.nav;
  const scope: PageScope = { type: "tab", tab: props.tab };
  // Keep the last accepted page mounted. The query queue cancels pending
  // reads on suspension and requests only a changed revision on resume.
  const active = computed(
    () =>
      nav.value()?.home === true && nav.value()?.tab === props.tab && lifecycle() !== "background",
  );
  const visited = computed((seen?: boolean): boolean => seen || active());
  const pages = mount(() => (visited() ? nav.providers.value()?.[props.tab] : null));
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      {nav.providers.error() && (
        <Recovery error={nav.providers.error()} retry={nav.providers.retry} />
      )}
      <Each of={pages()} key={(item) => item.key}>
        {(item) => (
          <RenderModule exportName="Page" module={item().value} scope={scope} active={active()} />
        )}
      </Each>
    </View>
  );
}

export function FeaturePage(props: { depth: number; nav: NavigationSource }) {
  const nav = props.nav;
  const features = mount(() => nav.value()?.features?.[props.depth]);
  const input = () => {
    const event = nav.value()?.feature_input;
    return event?.depth === props.depth ? event : undefined;
  };
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      <Each of={features()} key={(item) => item.key}>
        {(item) => {
          const { page, scope } = untracked(item).value;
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
  const entries = mount(() => nav.value()?.settings);
  return (
    <View style={{ minWidth: 0 }}>
      {nav.error() && <Recovery error={nav.error()} retry={nav.retry} />}
      <Each of={entries()} key={(item) => item.key}>
        {(item) => (
          <RenderModule
            exportName="Contribution"
            module={item().value}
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
