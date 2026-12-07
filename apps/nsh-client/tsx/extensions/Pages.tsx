import { cleanup, effect, ErrorBoundary, signal, Text, View, untracked } from "nsh";
import { Button } from "nsh/base";
import type { Accessor, Component } from "nsh";
import { NativePages } from "naviwealth/native";
import { TodayPage } from "./TodayPage";
import { RecordsPage } from "./RecordsPage";
import {
  AssetsPage,
  AssetHistoryPage,
  RecordedNetWorthPage,
  ValuationMaintenancePage,
} from "./assets";
import { ReviewPage } from "./review";
import type { PageScope } from "./runtime";

interface PageProps {
  extension: string;
  scope: PageScope;
  active?: boolean;
}
interface PageRef {
  extension: string;
  module: string | null;
}
interface Feature {
  extension: string;
  scope: PageScope;
  page: PageRef | null;
}
interface Navigation {
  tab: NaviExtension.PageTab;
  home: boolean;
  providers: Record<NaviExtension.PageTab, PageRef | null>;
  feature: Feature | null;
  features: Feature[];
}

const pages: Record<string, Component<PageProps>> = {
  "today-overview": TodayPage,
  "records-overview": RecordsPage,
  "asset-overview": AssetsPage,
  "review-overview": ReviewPage,
  "asset-history": AssetHistoryPage,
  "recorded-net-worth": RecordedNetWorthPage,
  "valuation-maintenance": ValuationMaintenancePage,
};
// NSH's split-module loader. It links real ES modules with the same runtime
// and UI modules as this application, rather than evaluating source strings.
declare function __nsh_import(
  id: string,
  needs: string[],
): Promise<{ Page?: Component<PageProps> }>;

const modules = new Map<string, { id: string; promise: Promise<Component<PageProps>> }>();

function loadPage(extension: string, id: string, scope: PageScope) {
  const existing = modules.get(extension);
  if (existing?.id === id) return existing.promise;
  const promise = NativePages.stageModule(extension, scope, id)
    .then(() => __nsh_import(id, []))
    .then((exports) => {
      if (typeof exports.Page !== "function") throw new Error("扩展模块未导出 Page 组件");
      return exports.Page;
    });
  modules.set(extension, { id, promise });
  void promise.catch(() => {
    if (modules.get(extension)?.promise === promise) modules.delete(extension);
  });
  return promise;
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

function Recovery(props: { error: unknown; retry: () => void }) {
  return (
    <View style={{ gap: 8, paddingVertical: 12 }}>
      <Text>无法打开扩展页面：{String(props.error)}</Text>
      <Button onPress={props.retry}>
        <Text>重试</Text>
      </Button>
      <Button onPress={() => NativePages.settings()}>
        <Text>设置</Text>
      </Button>
    </View>
  );
}

function RenderPage(props: { page: PageRef; scope: PageScope; active: boolean }) {
  const ref = untracked(() => props.page);
  const loaded = signal<{ Page: Component<PageProps> } | null>(
    ref.module === null && pages[ref.extension] ? { Page: pages[ref.extension] } : null,
  );
  const error = signal<string | null>(null);
  const attempt = signal(0);
  let live = true;
  let pending = false;
  cleanup(() => {
    live = false;
  });
  effect(() => {
    attempt();
    if (!props.active || pending || untracked(loaded) || ref.module === null) return;
    pending = true;
    error.set(null);
    void loadPage(
      ref.extension,
      ref.module,
      untracked(() => props.scope),
    ).then(
      (Page) => {
        pending = false;
        if (live) loaded.set({ Page });
      },
      (problem) => {
        pending = false;
        if (live) error.set(String(problem));
      },
    );
  });
  function render() {
    const Page = loaded()?.Page;
    if (Page) return <Page extension={ref.extension} scope={props.scope} active={props.active} />;
    const problem = error();
    if (problem || ref.module === null)
      return (
        <Recovery
          error={problem ?? "没有可用的页面模块"}
          retry={() => attempt.set(untracked(attempt) + 1)}
        />
      );
    return <Text>正在加载扩展…</Text>;
  }
  return (
    <ErrorBoundary fallback={(error, reset) => <Recovery error={error} retry={reset} />}>
      {render}
    </ErrorBoundary>
  );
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
          <RenderPage
            page={item()}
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
            <RenderPage
              page={item().page!}
              scope={item().scope}
              active={JSON.stringify(nav.value()?.feature) === JSON.stringify(item())}
            />
          )
        }
      </Each>
    </View>
  );
}
