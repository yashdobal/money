// The server's engine as the functions run it: Deno, the clock in UTC (as on Supabase), engine.ts loading the
// WebAssembly that build.sh wrote. On the demo data at the 42 recorded moments, the widget and the 9 PM summary must be
// the ones the app works out (rust/core/tests/golden/snapshot.json.gz).
//   ./build.sh && TZ=UTC deno test --allow-read --no-check deno.test.ts
import { runEngine } from "../../supabase/functions/_shared/engine.ts";

const root = new URL("../../", import.meta.url);
const read = async (p: string) => await Deno.readFile(new URL(p, root));
// the same JSON whatever the order of its keys (the recordings may list them differently)
const canon = (v: unknown): string => JSON.stringify(v, (_k, x) => x && typeof x === "object" && !Array.isArray(x)
  ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, (x as Record<string, unknown>)[k]])) : x);
const gunzip = async (b: Uint8Array) => new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream("gzip"))).text();

Deno.test("the server works out the app's widget and summary", async () => {
  const f = JSON.parse(new TextDecoder().decode(await read("tools/demo/demo-fixture.json")));
  const rows = { tx: f.transactions, emails: f.card_emails, pays: f.card_payments, goals: f.goals, contribs: f.goal_contributions,
    rules: f.rules, settings: f.settings, lastSync: null, editRows: { rules: f.payee_rules ?? [], notes: f.txn_notes ?? [] } };
  const golden = JSON.parse(await gunzip(await read("rust/core/tests/golden/snapshot.json.gz")));
  let n = 0;
  for (const g of golden) {
    const e = runEngine(rows as never, g.at);
    const w = { ...e.widget() } as Record<string, unknown>;
    if (w.at !== g.at) throw new Error(`widget.at ${w.at} ≠ ${g.at}`);
    delete w.at;
    const got = canon({ widget: w, digest: e.digest() }), want = canon(g.server);
    if (got !== want) throw new Error(`at ${new Date(g.at).toISOString()}:\n got ${got.slice(0, 400)}\nwant ${want.slice(0, 400)}`);
    n++;
  }
  console.log(`${n} moments, the same widget and summary`);
});

Deno.test("bad rows are an error, not a crash", () => {
  let msg = "";
  try { runEngine("nope" as never, 0); } catch (e) { msg = (e as Error).message; }
  // a string isn't the rows object: the engine reads it as no data at all and still answers
  if (msg && !msg.startsWith("engine:")) throw new Error(msg);
});

Deno.test("bill reminders come from the app's bills, estimated ones included, until paid", async () => {
  const { billReminders } = await import("../../supabase/functions/_shared/alerts.ts");
  const f = JSON.parse(new TextDecoder().decode(await read("tools/demo/demo-fixture.json")));
  const rows = { tx: f.transactions, emails: f.card_emails, pays: f.card_payments, goals: f.goals, contribs: f.goal_contributions,
    rules: f.rules, settings: f.settings, lastSync: null, editRows: { rules: f.payee_rules ?? [], notes: f.txn_notes ?? [] } };
  const bills = runEngine(rows as never, Date.parse("2026-12-04T04:00:00Z")).bills();
  if (!bills.length) throw new Error("the demo has bills to pay");
  const b = bills[0], at = (n: number) => new Date(Date.parse(b.due) - n * 86400000).toISOString().slice(0, 10);
  const keys = (day: string) => billReminders([b], day).filter((x) => x.note).map((x) => x.key.split("|")[0]);
  const want: [number, string[]][] = [[6, []], [5, ["bill-5"]], [3, []], [1, ["bill-1"]], [0, ["bill-0"]], [-1, ["bill-over"]], [-2, ["bill-over"]],
    [-4, []], [-7, ["bill-over7"]], [-9, ["bill-over7"]], [-12, []]];
  for (const [n, k] of want) if (keys(at(n)).join() !== k.join()) throw new Error(`${n} days before: ${keys(at(n))} ≠ ${k}`);
  // an estimated bill says so; a part-paid bill says what's left of what
  const est = billReminders([{ ...b, estimated: true, left: 3267, billed: 5000 }], at(1))[0].note!;
  if (!/no statement email/.test(est.body) || !/₹3,267 left to pay \(of ₹5,000\)/.test(est.body)) throw new Error(est.body);
  // each card and due date has its own key, so a reminder goes out once
  const k1 = billReminders([b], at(1))[0].key, k2 = billReminders([{ ...b, due: at(-30) }], at(-29))[0].key;
  if (k1 === k2) throw new Error("the next month's bill needs its own key");
});

Deno.test("a category limit alerts at 80%, and once more over it", async () => {
  const { limitAlerts } = await import("../../supabase/functions/_shared/alerts.ts");
  const l = { cat: "Food & dining", ym: "2026-12", limit: 10000, spent: 0 };
  const at = (spent: number, day = "2026-12-20", limit = 10000) => limitAlerts([{ ...l, spent, limit }], day)[0];
  for (const [n, k] of [[7999, ""], [8000, "limit-80"], [10000, "limit-80"], [10001, "limit-over"]] as [number, string][]) {
    const a = at(n); if ((a.note ? a.key.split("|")[0] : "") !== k) throw new Error(`${n}: ${a.key}`);
  }
  if (!/₹8,200 of ₹10,000 spent this month\. ₹1,800 left, 11 days left in the month/.test(at(8200).note!.body)) throw new Error(at(8200).note!.body);
  if (at(8200).key !== at(9100).key) throw new Error("the same alert goes out once");
  if (at(8200).key === at(9700, "2026-12-20", 12000).key) throw new Error("a new limit starts afresh");
  if (limitAlerts([{ ...l, spent: 9000 }], "2027-01-01").length) throw new Error("last month's figures don't alert in the new month");
});
