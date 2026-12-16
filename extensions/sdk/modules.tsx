import { DesignPending, NativePages } from "naviwealth/native";
import type { Component } from "nsh";
import { cleanup, ErrorBoundary, effect, signal, untracked, View } from "nsh";
import { tr } from "./copy";
import type { NaviExtension } from "./index";
import type { NativePageProps, PageScope } from "./runtime";
import { Action } from "./ui/actions";
import { Note } from "./ui/layout";
import { useLoadingHint } from "./ui/resources";

export interface ModuleRef {
  extension: string;
  module: string;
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
const modules = new Map<string, { id: string; promise: Promise<ModuleExports> }>();

// Both component mounts and named handlers share one in-flight import per
// exact revision. The Rust source resolver consumes its staged source once.
function importModule(extension: string, id: string, stage: () => Promise<unknown>) {
  const existing = modules.get(extension);
  if (existing?.id === id) {
    return existing.promise;
  }
  const promise = stage().then(() => __nsh_import(id, []));
  modules.set(extension, { id, promise });
  void promise.catch(() => {
    if (modules.get(extension)?.promise === promise) {
      modules.delete(extension);
    }
  });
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

function loadModule(extension: string, id: string, scope: PageScope) {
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
  const ref = untracked(() => props.module);
  // An action for the previous page at this depth must not replay on mount.
  const initialInput = untracked(() => props.input?.revision);
  const loaded = signal<{ view: Component<NativePageProps> } | null>(null);
  const mounted = signal(false);
  const error = signal<string | null>(null);
  const attempt = signal(0);
  let live = true;
  let pending = false;
  cleanup(() => {
    live = false;
  });
  effect(() => {
    attempt();
    if (!props.active || pending || untracked(loaded)) {
      return;
    }
    pending = true;
    error.set(null);
    void loadModule(
      ref.extension,
      ref.module,
      untracked(() => props.scope),
    ).then(
      (exports) => {
        pending = false;
        if (!live) {
          return;
        }
        const view = exports[props.exportName];
        if (typeof view === "function") {
          loaded.set({ view });
        } else {
          error.set(tr("扩展模块未导出 %{exportName} 组件", { exportName: props.exportName }));
        }
      },
      (problem) => {
        pending = false;
        if (live) {
          error.set(String(problem));
        }
      },
    );
  });
  // An import may complete after the owner rapidly changes tabs. Keep the
  // linked code warm, but don't create off-screen component state or start
  // its effects until the owner actually returns. A previously mounted
  // component is retained so local state and scroll do not reset.
  effect(() => {
    if (props.active && loaded() && !untracked(mounted)) {
      mounted.set(true);
    }
  });
  const hint = useLoadingHint(() => props.active && !loaded() && !error());
  function render() {
    const ComponentView = mounted() ? loaded()?.view : null;
    if (ComponentView) {
      return (
        <ComponentView
          extension={ref.extension}
          granted={ref.granted}
          scope={props.scope}
          active={props.active}
          input={props.input?.revision !== initialInput ? props.input : undefined}
        />
      );
    }
    const problem = error();
    if (problem) {
      return <Recovery error={problem} retry={() => attempt.set(untracked(attempt) + 1)} />;
    }
    if (props.scope.type !== "tab" && !hint()) {
      return null;
    }
    return (
      <DesignPending
        tab={props.scope.type === "tab" ? props.scope.tab : ""}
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
