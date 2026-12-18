import { DesignPending, NativePages } from "naviwealth/native";
import type { Component } from "nsh";
import { computed, ErrorBoundary, resource, untracked, View } from "nsh";
import { tr } from "./copy";
import type { NaviExtension } from "./index";
import type { NativePageProps, PageScope } from "./runtime";
import { Action } from "./ui/actions";
import { Note } from "./ui/layout";
import { useLoadingHint } from "./ui/resources";

export interface ModuleRef {
  extension: string;
  module: string;
  bundled: boolean;
  granted: NaviExtension.Permission[];
  name: string;
  page: boolean;
}

// NSH's split-module loader. It links real ES modules with the same runtime
// and UI modules as this application, rather than evaluating source strings.
declare function __nsh_import(id: string, needs: string[]): Promise<ModuleExports>;

type ModuleExports = Partial<Record<ExportName, Component<NativePageProps>>> &
  Record<string, unknown>;
export type ExportName = "Page" | "Contribution";
type Link = { id: string; promise: Promise<ModuleExports>; ready?: ModuleExports };
const modules = new Map<string, Link>();

export function isLinked(ref: ModuleRef) {
  return modules.get(ref.extension)?.id === ref.module;
}

// Both component mounts and named handlers share one in-flight import per
// exact revision. The Rust source resolver consumes its staged source once.
function importModule(extension: string, id: string, stage: () => Promise<unknown>) {
  const existing = modules.get(extension);
  if (existing?.id === id) {
    return existing.promise;
  }
  const promise = stage().then(() => __nsh_import(id, []));
  const link: Link = { id, promise };
  modules.set(extension, link);
  void promise.then(
    (value) => {
      link.ready = value;
    },
    () => {
      if (modules.get(extension) === link) {
        modules.delete(extension);
      }
    },
  );
  return promise;
}

/** Named non-visual functions share the same module linker. */
export async function invokeHandler(request: unknown): Promise<unknown> {
  const { extension, module, entry, input } = request as {
    extension: string;
    module: string;
    entry: string;
    input: unknown;
  };
  const exports = await importModule(extension, module, () => Promise.resolve());
  const handler = exports[entry];
  if (typeof handler !== "function") {
    throw new Error(`Extension module does not export ${entry}`);
  }
  return handler(input);
}

export function loadModule(extension: string, id: string, scope: PageScope) {
  return importModule(extension, id, () => NativePages.stageModule(extension, scope, id));
}

export function Recovery(props: { error: unknown; retry: () => void }) {
  return (
    <View style={{ gap: 8, padding: 16 }}>
      <Note error>{tr("无法打开扩展组件：%{v}", { v: String(props.error) })}</Note>
      <View style={{ flexDirection: "row", gap: 8 }}>
        <Action variant="tonal" label={tr("重试")} run={props.retry} />
        <Action variant="quiet" label={tr("设置")} run={() => void NativePages.settings()} />
      </View>
    </View>
  );
}

export function RenderModule(props: {
  module: ModuleRef;
  scope: PageScope;
  active: boolean;
  input?: NativePageProps["input"];
  exportName: ExportName;
}) {
  // The parent keys each mount by module and scope. Fresh navigation snapshots
  // can change activity or input, but never the identity of this subscription.
  const { module: ref, scope } = untracked(() => ({ module: props.module, scope: props.scope }));
  // An action for the previous page at this depth must not replay on mount.
  const initialInput = untracked(() => props.input?.revision);
  // Start once, on first activation. A late import warms the code but must
  // not mount a hidden tab. Once mounted it retains its scroll and local state.
  const started = computed((last?: boolean): boolean => last || props.active);
  const component = (exports: ModuleExports) => {
    const view = exports[props.exportName];
    if (typeof view !== "function") {
      throw new Error(tr("扩展模块未导出 %{exportName} 组件", { exportName: props.exportName }));
    }
    return { view };
  };
  const loaded = resource(started, () => {
    const link = modules.get(ref.extension);
    return link?.id === ref.module && link.ready
      ? component(link.ready)
      : loadModule(ref.extension, ref.module, scope).then(component);
  });
  const mounted = computed((last?: boolean): boolean => last || (props.active && !!loaded()));
  const hint = useLoadingHint(() => props.active && loaded.loading());
  function render() {
    const ComponentView = mounted() ? loaded()?.view : null;
    if (ComponentView) {
      return (
        <ComponentView
          extension={ref.extension}
          granted={ref.granted}
          scope={scope}
          active={props.active}
          input={props.input?.revision !== initialInput ? props.input : undefined}
        />
      );
    }
    if (loaded.state() === "errored") {
      return <Recovery error={loaded.error()} retry={() => loaded.refetch()} />;
    }
    if (scope.type !== "tab" && !hint()) {
      return null;
    }
    return (
      <DesignPending
        tab={scope.type === "tab" ? scope.tab : ""}
        label={hint() ? tr("正在加载扩展…") : ""}
      />
    );
  }
  return (
    <ErrorBoundary fallback={(error, reset) => <Recovery error={error} retry={reset} />}>
      {render}
    </ErrorBoundary>
  );
}
