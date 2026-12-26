import assert from "node:assert/strict";
import test from "node:test";
import {
  advance,
  amountOn,
  upcomingAnchor,
  cashFlow,
  publishPlans,
  sharing,
  reminderKey,
  reminderBills,
  detect,
  nextDate,
  parseMinor,
  savedPlan,
  snapshot,
} from "../src/model.ts";

const charge = (day, minor = -1200, account = "资产:Wallet") => ({
  day,
  payee: "Music",
  minor,
  account,
});
const history = [charge("2026-01-31"), charge("2026-02-28")];
const manual = {
  name: "Rent",
  minor: 240050,
  cycle: 3,
  due: "2026-04-01",
  anchor: 1,
  account: null,
  payee: null,
  state: "active",
};
function report(transactions, plans = {}, options = {}) {
  return snapshot({
    today: "2026-03-01",
    scope: { type: "today" },
    permissions: ["read-finance"],
    transactions,
    storage: { plans },
    ...options,
  });
}

test("only recent recurring expenses on the same account are suggested, never counted", () => {
  const { active, pending, monthly } = report(history);
  assert.equal(active.length, 0);
  assert.equal(monthly, 0n);
  assert.equal(pending.length, 1);
  assert.equal(pending[0].due, "2026-03-31");
  assert.equal(report(history, {}, { today: "2026-05-01" }).pending.length, 0);
  for (const extra of [
    charge("2026-02-28", 1200),
    charge("2026-02-28", -1200, "资产:Other"),
    charge("2026-02-02"),
  ]) {
    assert.deepEqual(detect([history[0], extra]), []);
  }
  assert.deepEqual(detect([...history, charge("2026-02-05")]), []);
});

test("merchant typography variants suggest a plan but cannot settle an existing one", () => {
  const variant = { ...history[1], payee: "ＭＵＳＩＣ " };
  const result = report([history[0], variant]);
  assert.equal(result.pending.length, 1);
  assert.equal(result.monthly, 0n);
  assert.equal(result.pending[0].payee, variant.payee);
  assert.equal(report([history[0], { ...variant, account: "资产:Other" }]).pending.length, 0);
  const [candidate] = detect(history);
  const plans = { [candidate.key]: savedPlan(candidate) };
  const next = report([...history, { ...variant, day: "2026-03-31" }], plans);
  assert.equal(next.pending.length, 0);
  assert.equal(next.active[0].due, "2026-03-31");
});

test("calendar anchors handle short months, early payments, quarters and leap years", () => {
  assert.equal(nextDate("2028-02-29", 12), "2029-02-28");
  assert.equal(nextDate("2029-02-28", 3, 31), "2029-05-31");
  assert.equal(
    detect([charge("2026-01-01"), charge("2026-01-31")])[0].due,
    "2026-03-01",
  );
  assert.equal(
    detect([charge("2026-01-31"), charge("2026-03-01")])[0].due,
    "2026-03-31",
  );
  assert.equal(
    detect([charge("2025-12-12"), charge("2026-03-12")])[0].cycle,
    3,
  );
  assert.equal(
    detect([charge("2025-03-12"), charge("2026-03-12")])[0].cycle,
    12,
  );
});

test("a price change requires confirmation; undo restores the prior due date", () => {
  const [candidate] = detect(history);
  const plans = { [candidate.key]: savedPlan(candidate) };
  const changed = report([...history, charge("2026-03-31", -1400)], plans, {
    today: "2026-04-01",
  });
  assert.equal(changed.annual, 0n);
  assert.equal(changed.pending.length, 1);
  const [item] = changed.pending;
  assert.equal(item.status, "changed");
  assert.equal(item.previous, 1200);
  assert.equal(item.minor, 1400);
  assert.equal(item.due, "2026-04-30");
  assert.equal(report(history, plans).active[0].due, "2026-03-31");
  const original = report(history, plans, { today: "2026-04-01" });
  assert.equal(original.pending[0].status, "overdue");
  assert.equal(original.monthly, 0n);
  assert.equal(
    report([charge("2027-04-30")], plans, { today: "2027-05-01" }).active[0]
      .due,
    "2027-05-31",
  );
});

test("paused and ignored plans stay suppressed; revoking finance preserves confirmed plans without checking debits", () => {
  const [candidate] = detect(history);
  const plans = {
    [candidate.key]: savedPlan(candidate),
    "bill-manual": manual,
  };
  assert.equal(
    report(history, plans, { scope: { type: "account", id: "资产:Wallet" } })
      .monthly,
    1200n,
  );
  const offline = report([...history, charge("2026-03-31", -1600)], plans, {
    today: "2026-04-01",
    permissions: [],
  });
  assert.equal(offline.monthly, 81217n);
  assert.equal(offline.active.length, 2);
  assert.deepEqual(offline.pending, []);
  assert.equal(offline.active[0].minor, 1200);
  for (const state of ["paused", "ignored"]) {
    const result = report(history, {
      [candidate.key]: { ...savedPlan(candidate), state },
    });
    assert.equal(result.inactive.length, 1);
    assert.equal(result.pending.length, 0);
    assert.equal(result.annual, 0n);
  }
});

test("manual amounts use integer cents and round the monthly average once", () => {
  assert.equal(parseMinor("2400.50"), 240050);
  assert.equal(parseMinor("0.1"), 10);
  for (const invalid of ["0", "1.001", "1e4", "-4", "0.00", ""]) {
    assert.equal(parseMinor(invalid), null);
  }
  const result = report([], {
    "bill-a": manual,
    "bill-b": { ...manual, name: "Insurance", cycle: 12, minor: 10003 },
  });
  assert.equal(result.annual, 970203n);
  assert.equal(result.monthly, 80850n);
});

test("budget reserves actual dues only and releases on posting, reversal and price review", () => {
  const [candidate] = detect(history);
  const plans = {
    [candidate.key]: {...savedPlan(candidate),reserve:true},
    "bill-annual":{...manual,reserve:true,cycle:12},
    "bill-today":{...manual,due:"2026-03-31",anchor:31},
  };
  const now={today:"2026-03-31"};
  const overlap=report([...history,charge(now.today)],{...plans,"bill-overlap":plans[candidate.key]},now);
  assert.equal(overlap.paidToday,1200n);
  assert.equal(overlap.pending[0].status,"overlap");
  assert.equal(report(history,plans,now).reserved,1200n);
  assert.equal(report(history,plans,{permissions:[]}).reserved,0n);
  for(const actual of [1200,1400]){
    const paid=report([...history,charge(now.today,-actual)],plans,now);
    assert.equal(paid.reserved,0n);
    assert.equal(paid.paidToday,BigInt(actual));
  }
  assert.equal(report(history,plans,now).reserved,1200n);
  assert.equal(report(history,plans,{today:"2026-04-01"}).reserved,240050n);
});

test("only active, unmatched payments are published; an exact salary receipt advances and undo restores it", () => {
  const today = "2026-03-01";
  const plans = {
    "bill-pay": { ...manual, name: "Salary", kind: "income", account: "资产:Bank", minor:600000, due:today, cycle:1 },
    "bill-rent": { ...manual, name:"Rent", payee:"Rent", account:"资产:Bank", minor:250000, due:"2026-03-05", cycle:1, anchor:5 },
    "bill-expired": { ...manual, due:"2026-01-01" },
    "bill-paused": { ...manual, state:"paused" },
    "bill-distant": { ...manual, due:"2026-07-01" },
  };
  const scheduled = (txns) => publishPlans(report(txns, plans, { today }).active, today);
  const initial = scheduled([]);
  assert.deepEqual(initial.map(p => [p.name, p.minor, p.due]),
    [["Salary", "600000", today], ["Rent", "250000", "2026-03-05"]]);
  const paid = {day:today,payee:"Salary",minor:600000,account:"资产:Bank",income:true};
  for (const input of [{...paid,income:false}, {...paid,account:"资产:B"}, {...paid,minor:-600000}, {...paid,payee:"Gift"}]) {
    assert.deepEqual(scheduled([input]), initial);
  }
  assert.deepEqual(scheduled([paid]).map(p=>p.due),["2026-03-05","2026-04-01"]);
  assert.deepEqual(scheduled([]), initial);
  assert.equal(sharing({ permissions:["publish-cash-plans"] }), false);
  assert.equal(sharing({ permissions:["publish-cash-plans","read-finance"] }), true);
});

test("cash flow rolls February, separates repayment and expense and never pools balances",()=>{
  const today="2026-02-01";
  const bill={...manual,due:today,cycle:1,minor:5000,account:"资产:A",reserve:true};
  const result=report([],{
    "bill-rent":bill,
    "bill-pay":{...bill,due:"2026-02-03",kind:"income",minor:10000},
    "bill-credit":{...bill,account:"负债:Card"},
    "bill-repay":{...bill,account:"资产:B",kind:"repayment"},
    "bill-unknown":{...bill,account:null,kind:"repayment"},
    "bill-paused":{...bill,state:"paused"},
  },{today});
  assert.equal(result.reserved,10000n);
  assert.equal(result.monthly,10000n);
  const accounts=["A","B"].map(name=>({id:"资产:"+name,kind:"asset",currency:"CNY",balance_minor:"2000",checked_day:today}));
  const week=cashFlow(result.active,today,7,accounts);
  const uncertain=cashFlow(result.active,today,7,accounts.map(a=>({...a,checked_day:null})));
  assert.equal(uncertain.shortages.size,0);
  assert.equal(uncertain.projections[0].closing,null);
  const zero=cashFlow(result.active,today,7,accounts.map(a=>({...a,balance_minor:"0"})));
  assert.equal(zero.shortages.get("资产:A").gap,5000n);
  const key=(flow,day=today,gap=true)=>reminderKey(day,"资产:A",flow.shortages.get("资产:A").bills,gap);
  assert.equal(key(week),key(zero));
  assert.notEqual(key(week),key(week,today,false));
  assert.notEqual(key(week),key(week,"2026-03-01"));
  assert.equal(week.outgoing,15000n);
  assert.equal(week.income,10000n);
  assert.equal(week.net,-5000n);
  assert.equal(week.calendar.length,2);
  assert.deepEqual([...week.shortages.keys()],["资产:A","资产:B"]);
  assert.equal(week.shortages.get("资产:A").day,today);
  assert.equal(week.shortages.get("资产:B").gap,3000n);
  assert.equal(week.shortages.get("资产:B").bills[0].kind,"repayment");
  assert.equal(cashFlow(result.active,today,7,[]).shortages.size,0);
  assert.equal(week.projections[0].gap,3000n);
  assert.equal(week.projections[0].closing,7000n);
  assert.equal(week.projections[1].closing,-3000n);
  assert.equal(week.projections[2].closing,null);
  assert.equal(cashFlow(result.active,today,30,accounts).calendar[2].day,"2026-03-01");
});

test("a reminder opens exactly its occurrence or the same-day debits behind its shortfall", () => {
  const a = { ...manual, key: "a", account: "资产:Cash", kind: "expense" };
  const b = { ...a, key: "b", kind: "repayment" };
  const plans = [a, b, { ...a, key: "c", kind: "income" }, { ...a, key: "d", account: "资产:Other" }];
  const gap = reminderKey(a.due, a.account, [b, a], true);
  assert.deepEqual(reminderBills(plans, gap), [a, b]);
  assert.deepEqual(reminderBills(plans.slice(1), gap), []);
  assert.deepEqual(reminderBills(plans, reminderKey(a.due, a.account, [b], false)), [b]);
});

test("one adjusted installment reaches the calendar, budget, projection and undo, never the next bill", () => {
  const plan = {
    ...manual,
    name: "Music",
    account: "资产:Wallet",
    payee: "Music",
    minor: 1200,
    cycle: 1,
    anchor: 31,
    due: "2026-03-31",
    once: { day: "2026-03-31", minor: 1600 },
    end: "2026-04-30",
    reserve: true,
  };
  const plans = { "bill-rent": plan };
  const today = "2026-03-31";
  const result = report([], plans, { today });
  assert.equal(result.annual, 2800n);
  assert.equal(result.reserved, 1600n);
  assert.equal(amountOn(result.active[0]), 1600);
  assert.deepEqual(savedPlan(result.active[0]), plan);
  const flow = cashFlow(result.active, today, 90, []);
  assert.deepEqual(
    flow.calendar.map((g) => [g.day, g.net]),
    [
      ["2026-03-31", -1600n],
      ["2026-04-30", -1200n],
    ],
  );
  const [terms] = publishPlans(result.active, today);
  assert.deepEqual([terms.minor, terms.first_minor, terms.end], ["1200", "1600", "2026-04-30"]);
  const paid = report([charge(today, -1600)], plans, { today });
  assert.equal(paid.paidToday, 1600n);
  assert.equal(paid.pending.length, 0);
  assert.equal(paid.active[0].due, "2026-04-30");
  assert.equal(amountOn(paid.active[0]), 1200);
  assert.equal(publishPlans(paid.active, today)[0].first_minor, undefined);
  assert.equal(report([], plans, { today }).reserved, 1600n);
  const ended = report([], plans, { today: "2026-05-01" });
  assert.equal(ended.inactive[0].status, "ended");
  assert.equal(ended.reserved, 0n);
  assert.equal(ended.annual, 0n);
  assert.equal(ended.pending.length, 0);
  assert.deepEqual(publishPlans(ended.active, "2026-05-01"), []);
});

test("skipping a period honors month-end and keeps the base amount", () => {
  assert.equal(upcomingAnchor("2028-02-17", 31), "2028-02-29");
  assert.equal(upcomingAnchor("2026-12-20", 1), "2027-01-01");
  assert.equal(upcomingAnchor("2026-02-15", 15), "2026-02-15");
  assert.equal(upcomingAnchor("2026-02-16", 15), "2026-03-15");
  const skipped = advance("2028-02-29", 1, 31, "2028-02-01");
  assert.equal(skipped, "2028-03-31");
  const next = savedPlan({
    ...manual,
    due: skipped,
    cycle: 1,
    anchor: 31,
    once: { day: "2028-02-29", minor: 1000 },
  });
  assert.equal(next.once, undefined);
  assert.equal(amountOn(next), manual.minor);
  assert.equal(advance("2027-01-31", 3, 31, "2027-08-02"), "2027-10-31");
});

test("switching a confirmed expense's account changes exact matching, not its merchant", () => {
  const plan = {
    ...manual,
    payee: "Music",
    account: "资产:New",
    minor: 1200,
    due: "2026-03-31",
    cycle: 1,
    anchor: 31,
  };
  const plans = { "bill-old": plan };
  const today = "2026-03-31";
  assert.equal(report([charge(today)], plans, { today }).active[0].due, today);
  assert.equal(
    report([charge(today, -1200, "资产:New")], plans, { today }).active[0].due,
    "2026-04-30",
  );
});

test("funding and target credit identity survive storage and publication", () => {
  const card = { ...manual, kind: "repayment", debt: "负债:Card A", account: "资产:Bank" };
  const [bill] = report([], { "bill-pay": savedPlan(card) }).active;
  const [published] = publishPlans([bill], "2026-03-01");
  assert.equal(published.debt, card.debt);
  assert.equal(published.account, card.account);
  assert.notEqual(
    published.key,
    publishPlans([{ ...bill, debt: "负债:Card B" }], "2026-03-01")[0].key,
  );
});


test("skipping the final due date or paying it early ends a plan without a phantom overdue item", () => {
  const today = "2026-03-29";
  const end = "2026-03-31";
  const last = {
    ...manual,
    name: "Music",
    account: "资产:Wallet",
    payee: "Music",
    minor: 1200,
    due: end,
    cycle: 1,
    anchor: 31,
    end,
    reserve: true,
  };
  const plans = { "bill-last": last };
  const paid = report([charge(today)], plans, { today });
  assert.equal(paid.inactive[0].status, "ended");
  assert.equal(paid.paidToday, 1200n);
  assert.equal(paid.reserved, 0n);
  assert.equal(report([], plans, { today }).reserved, 1200n);
  const skipped = savedPlan({ ...last, due: advance(end, 1, 31, today) });
  for (const permissions of [[], ["read-finance"]]) {
    const result = report([], { "bill-last": skipped }, { today, permissions });
    assert.equal(result.inactive[0].status, "ended");
    assert.equal(result.pending.length, 0);
    assert.equal(result.annual, 0n);
    assert.deepEqual(publishPlans(result.active, today), []);
  }
});

test("moving a payment account preserves exact matching, reservations and reminder identity even after name reuse", () => {
  const [candidate]=detect(history);
  const plans={[candidate.key]:{...savedPlan(candidate),reserve:true}};
  const today=candidate.due;
  const account_keys={"资产:Bank":"资产:Wallet","资产:Wallet":"@112233445566778899aabbccddeeff00"};
  const original=report([],plans,{today}).active[0];
  const renamed=report([],plans,{today,account_keys}).active[0];
  assert.equal(renamed.account,"资产:Bank");
  assert.equal(reminderKey(today,renamed.account,[renamed],false),reminderKey(today,original.account,[original],false));
  assert.equal(publishPlans([renamed],today)[0].account,"资产:Wallet");
  assert.equal(savedPlan(renamed,{account_keys}).account,"资产:Wallet");
  const paid=report([charge(today,-1200,"资产:Bank")],plans,{today,account_keys});
  assert.equal(paid.paidToday,1200n);
  assert.equal(paid.reserved,0n);
  assert.equal(report([charge(today)],plans,{today,account_keys}).reserved,1200n);
  assert.equal(report([],plans,{today,account_keys,archived_accounts:["资产:Bank"]}).active[0].archived,true);
  assert.equal(report([],plans,{today,account_keys,scope:{type:"account",id:"资产:Wallet"}}).active.length,0);
});
