/** The source is limited to the declared index projection. The host supplies
 * the complete matching count, even when it projects just one done flag. */
export function dailyStatus(
  request: Extract<NaviExtension.Invocation, { type: "service" }>,
): NaviExtension.ServiceValues {
  if (request.id !== "daily-status" || request.version !== "1.0.0" || request.source === null) {
    throw new Error("Unsupported checklist service");
  }
  return { count: request.source.total };
}
