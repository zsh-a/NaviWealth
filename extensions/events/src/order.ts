import type { NaviExtension } from "naviwealth-sdk/types";
import type { Snapshot, Tracker } from "./model";

// Unknown, removed and duplicated IDs cannot hide or duplicate live kinds.
// The package and owner definitions remain authoritative.
export function orderedTrackers(kinds: Tracker[], saved: NaviExtension.Json | undefined) {
  const remaining = new Map(kinds.map((k) => [k.kind.id, k]));
  const result: Tracker[] = [];
  if (Array.isArray(saved)) {
    for (const id of saved) {
      if (typeof id !== "string") {
        continue;
      }
      const tracker = remaining.get(id);
      if (tracker) {
        result.push(tracker);
        remaining.delete(id);
      }
    }
  }
  return result.concat([...remaining.values()]);
}

export function compactTrackers(items: Tracker[], events: Snapshot["events"], manual: boolean) {
  if (items.length <= 4) {
    return items;
  }
  const pinned = items.filter((k) => k.kind.pinned);
  if (pinned.length) {
    return pinned;
  }
  if (manual) {
    return items.slice(0, 3);
  }
  // Recent usage only chooses the set; the relative order stays stable.
  const recent = new Set<string>();
  for (const row of events) {
    if (items.some((k) => k.kind.id === row.kind_id)) {
      recent.add(row.kind_id);
    }
    if (recent.size === 3) {
      break;
    }
  }
  for (const item of items) {
    if (recent.size === 3) {
      break;
    }
    recent.add(item.kind.id);
  }
  return items.filter((item) => recent.has(item.kind.id));
}

// Move only live rows. Restoring an archived tracker also restores its slot.
export function moveTracker(all: Tracker[], from: number, to: number) {
  const ids = all.filter((k) => !k.archived).map((k) => k.kind.id);
  ids.splice(to, 0, ids.splice(from, 1)[0]);
  let index = 0;
  return all.map((row) => (row.archived ? row.kind.id : ids[index++]));
}
