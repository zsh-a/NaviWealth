/** Build-time fixtures. These declarations are not part of the runtime SDK. */
type NamedCase<Type extends string, Case> = { id: string; type: Type; case: Case };

export type Contract =
  | NamedCase<
      "view",
      {
        slot: NaviExtension.Slot;
        inputs: NaviExtension.Inputs;
        event?: NaviExtension.Interaction;
        expected: NaviExtension.Output;
      }
    >
  | NamedCase<"import", { file: NaviExtension.ImportFile; expected: NaviExtension.ImportReport }>
  | NamedCase<"hook", { input: NaviExtension.HookInput; expected: NaviExtension.HookOutput }>
  | NamedCase<
      "enrichment",
      { input: NaviExtension.EnrichmentInput; expected: NaviExtension.EnrichmentOutput }
    >
  | NamedCase<
      "tool",
      { tool_id: string; inputs: NaviExtension.Inputs; expected: NaviExtension.ToolOutput }
    >
  | NamedCase<
      "event",
      { event: NaviExtension.ForegroundEvent; expected: NaviExtension.ForegroundEventOutput }
    >
  | NamedCase<
      "service",
      {
        id: string;
        version: string;
        input: NaviExtension.ServiceValues;
        source?: NaviExtension.ServiceSourceData | null;
        expected: NaviExtension.ServiceValues;
      }
    >;

/** Declare independent expected outputs; never derive them from the handler under test. */
export function defineContracts(contracts: Contract[]): Contract[] {
  return contracts;
}
