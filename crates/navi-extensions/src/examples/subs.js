// 订阅追踪: finds monthly charges (same payee and amount, 27–32 days apart) in the granted
// transactions, shows a Today card and publishes the monthly total as a fact.
function yuan(minor) {
  const s = (minor / 100).toFixed(2), [i, f] = s.split(".");
  return "¥" + i.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + "." + f;
}
function dayNumber(day) { return Date.UTC(+day.slice(0, 4), +day.slice(5, 7) - 1, +day.slice(8, 10)) / 86400000; }
function detect(transactions) {
  const byPayee = {};
  for (const t of transactions) if (t.minor < 0) (byPayee[t.payee] = byPayee[t.payee] || []).push(t);
  const subs = [];
  for (const [payee, list] of Object.entries(byPayee)) {
    if (list.length < 2 || !list.every((t) => t.minor === list[0].minor)) continue;
    const days = list.map((t) => dayNumber(t.day)).sort((a, b) => a - b);
    const monthly = days.slice(1).every((d, i) => d - days[i] >= 27 && d - days[i] <= 32);
    if (monthly) subs.push({ name: payee, minor: -list[0].minor });
  }
  return subs.sort((a, b) => b.minor - a.minor);
}
function today(api) {
  let transactions;
  try { transactions = api.query.transactions(); } catch (e) { return {}; }  // not granted: show nothing
  const subs = detect(transactions);
  if (subs.length === 0) return {};
  const total = subs.reduce((s, x) => s + x.minor, 0);
  return {
    views: [{ slot: "today-cards", view: { type: "card", title: "订阅", children: [
      { type: "metric", value: yuan(total), caption: subs.length + " 个订阅 · 每月" },
      { type: "list", items: subs.slice(0, 3).map((s) => ({ title: s.name, value: yuan(s.minor) })) },
    ] } }],
    facts: [{ id: "monthly", label: "订阅每月合计", value: total, unit: "cny_minor" }],
  };
}
