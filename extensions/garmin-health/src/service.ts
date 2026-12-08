import { NativePages } from "naviwealth/native";
import type { NaviExtension } from "naviwealth-sdk/types";
import { runIntegration } from "./protocol";

/** The native runtime passes only an opaque authorized task ticket. */
export function integrationTask(input: NaviExtension.IntegrationTaskInput) {
  return runIntegration(input, {
    fetch: async (request) =>
      (await NativePages.integrationFetch(
        input.ticket,
        request,
      )) as NaviExtension.IntegrationResponse,
    publish: async (patch) => NativePages.integrationPublish(input.ticket, patch),
    pause: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
  });
}
