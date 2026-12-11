import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";
import {
  accountName,
  dayNumber,
  detect,
  hash,
  metadata,
  metadataKey,
  type Subscription,
} from "./model";

// A hook sees only the just-committed CNY rows and the bounded *prior* ledger.
// It cannot write storage. The owner must separately confirm the proposed move.
export function importCommitted(input: NaviExtension.HookInput): NaviExtension.HookOutput {
  const prior = detect(input.transactions).filter((s): s is Subscription & { account: string } =>
    Boolean(s.account),
  );
  const candidates = new Map<string, NaviExtension.HookSuggestion[]>();
  for (const row of input.rows) {
    if (!row.id || !row.account || row.minor >= 0 || !Number.isSafeInteger(row.minor)) {
      continue;
    }
    const possible = prior.filter(
      (s) =>
        s.name === row.payee &&
        s.minor === -row.minor &&
        s.account !== row.account &&
        dayNumber(row.day) - dayNumber(s.last) >= 27 &&
        dayNumber(row.day) - dayNumber(s.last) <= 32,
    );
    if (possible.length !== 1) {
      continue;
    }
    const old = possible[0];
    const key = metadataKey(old.name, old.minor);
    const previous = Object.hasOwn(input.storage, key) ? input.storage[key] : null;
    const priorMeta = metadata(previous);
    if (
      previous !== null &&
      (typeof previous !== "string" || !priorMeta || priorMeta.to !== old.account)
    ) {
      continue;
    }
    if (priorMeta && priorMeta.to === row.account) {
      continue;
    }
    const value = JSON.stringify({
      name: old.name,
      minor: old.minor,
      from: old.account,
      to: row.account,
      oldLast: old.last,
      newDay: row.day,
      newId: row.id,
    });
    if (value.length > 1024) {
      continue;
    }
    const proposal: NaviExtension.HookSuggestion = {
      key: `account-change-${hash([old.name, old.minor, old.account, row.account, row.id])}`,
      title: tr("%{name} 换了扣款账户？", { name: old.name }),
      subtitle: tr("账单使用「%{v}」，之前连续扣款在「%{v1}」", {
        v: accountName(row.account),
        v1: accountName(old.account),
      }),
      patch: [{ key, expected: previous, value }],
    };
    if (proposal.title.length > 160 || proposal.subtitle.length > 160) {
      continue;
    }
    const group = candidates.get(key) || [];
    group.push(proposal);
    candidates.set(key, group);
  }
  return {
    suggestions: Array.from(candidates.values())
      .filter((group) => group.length === 1)
      .map((group) => group[0])
      .slice(0, 12),
  };
}
