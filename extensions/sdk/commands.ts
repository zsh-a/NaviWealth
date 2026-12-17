import { NativePages } from "naviwealth/native";
import type { NaviExtension } from "./index";
import type { PageScope } from "./runtime";
export type PageCommand = NaviExtension.Command;

export async function command(
  extension: string,
  scope: PageScope,
  intent: PageCommand,
): Promise<void> {
  await NativePages.command(extension, scope, intent);
}

export type TrackingSheet =
  | { type: "create"; template?: NaviExtension.RecordKind }
  | { type: "configure" | "log"; kind: string }
  | { type: "record"; id: string };

/** Only opens a host sheet; writing requires an explicit action there. */
export function openTrackingSheet(extension: string, scope: PageScope, request: TrackingSheet) {
  return NativePages.trackingSheet(extension, scope, request);
}
