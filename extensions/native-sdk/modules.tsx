import { NativePages } from "naviwealth/native";
import type { Component } from "nsh";
import { cleanup, ErrorBoundary, effect, signal, Text, untracked, View } from "nsh";
import { Button } from "nsh/base";
import type { NativePageProps, PageScope } from "./runtime";

export interface ModuleRef {
  extension: string;
  module: string;
  granted: NaviExtension.Permission[];
}

// NSH's split-module loader. It links real ES modules with the same runtime
// and UI modules as this application, rather than evaluating source strings.
declare function __nsh_import(id: string, needs: string[]): Promise<ModuleExports>;

type HandlerExports = {
  parseStatement: (file: NaviExtension.ImportFile) => NaviExtension.ImportReport;
  enrichStatement: (input: NaviExtension.EnrichmentInput) => NaviExtension.EnrichmentOutput;
};
type ModuleExports = Partial<Record<ExportName, Component<NativePageProps>> & HandlerExports>;
export type ExportName = "Page" | "Contribution";
const modules = new Map<string, { id: string; promise: Promise<ModuleExports> }>();

/** Non-visual exports use the ordinary NSH linker, just like components. */
export async function invokeHandler(request: unknown): Promise<unknown> {
  const { module, entry, input } = request as
    | { module: string; entry: "parseStatement"; input: NaviExtension.ImportFile }
    | { module: string; entry: "enrichStatement"; input: NaviExtension.EnrichmentInput };
  const exports = await __nsh_import(module, []);
  if (entry === "parseStatement" && exports.parseStatement) {
    return exports.parseStatement(input);
  }
  if (entry === "enrichStatement" && exports.enrichStatement) {
    return exports.enrichStatement(input);
  }
  throw new Error(`Extension module does not export ${entry}`);
}

function loadModule(extension: string, id: string, scope: PageScope) {
  const existing = modules.get(extension);
  if (existing?.id === id) {
    return existing.promise;
  }
  const promise = NativePages.stageModule(extension, scope, id).then(() => __nsh_import(id, []));
  modules.set(extension, { id, promise });
  void promise.catch(() => {
    if (modules.get(extension)?.promise === promise) {
      modules.delete(extension);
    }
  });
  return promise;
}

export function Recovery(props: { error: unknown; retry: () => void }) {
  return (
    <View style={{ gap: 8, paddingVertical: 12 }}>
      <Text>无法打开扩展组件：{String(props.error)}</Text>
      <Button onPress={props.retry}>
        <Text>重试</Text>
      </Button>
      <Button onPress={() => NativePages.settings()}>
        <Text>设置</Text>
      </Button>
    </View>
  );
}

export function RenderModule(props: {
  module: ModuleRef;
  scope: PageScope;
  active: boolean;
  exportName: ExportName;
}) {
  const ref = untracked(() => props.module);
  const loaded = signal<{ view: Component<NativePageProps> } | null>(null);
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
          error.set(`扩展模块未导出 ${props.exportName} 组件`);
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
  function render() {
    const ComponentView = loaded()?.view;
    if (ComponentView) {
      return (
        <ComponentView
          extension={ref.extension}
          granted={ref.granted}
          scope={props.scope}
          active={props.active}
        />
      );
    }
    const problem = error();
    if (problem) {
      return <Recovery error={problem} retry={() => attempt.set(untracked(attempt) + 1)} />;
    }
    return <Text>正在加载扩展…</Text>;
  }
  return (
    <ErrorBoundary fallback={(error, reset) => <Recovery error={error} retry={reset} />}>
      {render}
    </ErrorBoundary>
  );
}
