import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";
import { accountKey, type Bill, dayNumber, detect, hash, metadata, metadataKey } from "./model";

// A hook sees only the just-committed CNY rows and the bounded *prior* ledger.
// It cannot write storage. The owner must separately confirm the proposed move.
export function importCommitted(input: NaviExtension.HookInput): NaviExtension.HookOutput {
  const prior = detect(input.transactions).filter(
    (s): s is Bill & { account: string; last: string } => Boolean(s.account && s.last),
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
        Math.abs(dayNumber(row.day) - dayNumber(s.due)) <= 3,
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
      (typeof previous !== "string" ||
        !priorMeta ||
        priorMeta.to !== accountKey(input, old.account))
    ) {
      continue;
    }
    if (priorMeta && priorMeta.to === accountKey(input, row.account)) {
      continue;
    }
    const value = JSON.stringify({
      name: old.name,
      minor: old.minor,
      from: accountKey(input, old.account),
      to: accountKey(input, row.account),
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
        v: row.account.slice(row.account.indexOf(":") + 1),
        v1: old.account.slice(old.account.indexOf(":") + 1),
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
