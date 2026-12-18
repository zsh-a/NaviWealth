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

export function compactTrackers(items: Tracker[], data: Snapshot | undefined, manual: boolean) {
  if (items.length <= 4) {
    return items;
  }
  const visible = new Set(items.filter((item) => item.kind.pinned).map((item) => item.kind.id));
  if (data && !manual && visible.size < 4) {
    const live = new Set(items.map((item) => item.kind.id));
    // Today's taps must not evict another shortcut during logging or Undo.
    for (const row of data.events) {
      if (row.day < data.today && live.has(row.kind_id)) {
        visible.add(row.kind_id);
      }
      if (visible.size >= 4) {
        break;
      }
    }
  }
  for (const item of items) {
    if (visible.size >= 4) {
      break;
    }
    visible.add(item.kind.id);
  }
  return items.filter((item) => visible.has(item.kind.id));
}

// Move only live rows. Restoring an archived tracker also restores its slot.
export function moveTracker(all: Tracker[], from: number, to: number) {
  const ids = all.filter((k) => !k.archived).map((k) => k.kind.id);
  ids.splice(to, 0, ids.splice(from, 1)[0]);
  let index = 0;
  return all.map((row) => (row.archived ? row.kind.id : ids[index++]));
}
