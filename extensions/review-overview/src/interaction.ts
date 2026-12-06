/** The host supplies payloads only from the currently accepted view tree. */
export function payload(event: {
  payload?: NaviExtension.Json;
}): Record<string, NaviExtension.Json> {
  const value = event.payload;
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}
