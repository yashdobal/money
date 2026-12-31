// The collector's readers and schedule, run here with stand-ins for Google's services. Every email below is made up,
// in the banks' real wording. node --test tools/collector/collector.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const read = (f) => readFileSync(new URL("../../collector/" + f, import.meta.url), "utf8");
function script({ props = {}, now = "2026-12-31T19:05:00", mails = [], refresh = false } = {}) {
  const seen = { searches: [], fetches: 0, log: [] };
  const RealDate = Date, at = new RealDate(now).getTime();
  class D extends RealDate { constructor(...a) { a.length ? super(...a) : super(at); } static now() { return at; } }
  const sheet = () => { const rows = [["h"]]; const range = (r, c, n, w) => ({ getValues: () => rows.slice(r - 1, r - 1 + n).map((x) => x.slice(c - 1, c - 1 + w)), setValues(v) { v.forEach((x, i) => (rows[r - 1 + i] = x)); return this; },
    setNumberFormat() { return this; }, setFontWeight() { return this; } });
    return { rows, getLastRow: () => rows.length, getLastColumn: () => 12, getRange: range, insertRowAfter(n) { rows.splice(n, 0, []); }, deleteRows() {} }; };
  const tabs = { Transactions: sheet(), "Card events": sheet(), "Run log": sheet() };
  const store = { getProperty: (k) => props[k] ?? null, getProperties: () => ({ ...props }), setProperty(k, v) { props[k] = v; } };
  const ctx = vm.createContext({ Date: D, console: { log() {}, warn() {} }, JSON, Math, Number, String, RegExp, parseInt, parseFloat, isNaN,
    PropertiesService: { getScriptProperties: () => store }, Session: { getScriptTimeZone: () => "Asia/Kolkata" },
    LockService: { getScriptLock: () => ({ tryLock: () => true, releaseLock() {} }) },
    SpreadsheetApp: { getActiveSpreadsheet: () => ({ getId: () => "sheet", getSheetByName: (n) => tabs[n] ?? null }) },
    GmailApp: { search(q) { seen.searches.push(q); return mails.length ? [1] : []; }, getMessagesForThreads: () => [mails] },
    Utilities: { formatDate: (d) => new RealDate(d).toISOString().slice(0, 7), computeHmacSha256Signature: () => [1], Charset: {} },
    UrlFetchApp: { fetch() { seen.fetches++; return { getResponseCode: () => 200, getContentText: () => JSON.stringify({ ok: true, refresh }) }; } } });
  vm.runInContext(read("money-collector.gs") + "\n" + read("supabase-sync.gs"), ctx);
  return { ctx, props, seen, tabs };
}
const HDFC = "HDFC Bank InstaAlerts <alerts@hdfcbank.bank.in>";
const mail = (id, subject, body, when = "2026-12-31T18:57:00", from = HDFC) => ({ getId: () => id, getFrom: () => from, getSubject: () => subject, getPlainBody: () => body, getDate: () => new Date(when) });
const parse = (m) => { const { ctx } = script(); return ctx.parseMessage_(ctx.ctx_(m)); };

const SALARY = mail("s1", "❗ New Deposit Alert: Check your A/c balance now!", `Dear Customer,\n\nYou have received a credit in your HDFC Bank account.\n\nDetails of the transaction:\n Amount received: INR 1,02,345.00\n Account: XX1234\n Date: 31-DEC-2026\n Reference Details: FT- 1234567890 - XXXXXXXXXX0001 - EXAMPLE EMPLOYER SERVICES LIMITED- Salary Dec 2026\n\n\nAvailable Balance: INR 1,02,400.04\n\nFor real-time account balance, please call 1800 270 3333.`);

test("HDFC: a salary credit, in the wording used since Dec 2026", () => {
  const t = parse(SALARY);
  assert.equal(t.amount, 102345);
  assert.equal(t.direction, "in");
  assert.equal(t.account, "HDFC Bank Savings XX1234");
  assert.equal(t.category, "Money in");
  assert.equal(t.counted, false);
  assert.match(t.description, /^Example Employer Services - Salary Dec 2026$/);
  assert.match(t.raw, /Salary Dec 2026/);
  assert.equal(t.date.getHours(), 18, "the email's own time, on the same day");
});
test("HDFC: a UPI credit to 'account ending in'", () => {
  const t = parse(mail("u1", "View: Account update for your HDFC Bank A/c", "Dear Customer, Greetings from HDFC Bank! We're writing to inform you that Rs.12000.00 has been successfully credited to your HDFC Bank account ending in 1234. Transaction Details: a. Date: 04-12-26 b. Sender: A FRIEND (VPA: ******1234@apl) c. UPI Reference No.: 630000000000 Need Help?", "2026-12-04T12:26:00"));
  assert.deepEqual([t.amount, t.direction, t.account, t.category], [12000, "in", "HDFC Bank Savings XX1234", "Money in"]);
  assert.match(t.description, /A Friend/i);
  assert.equal(t.date.getDate(), 4);
});
test("HDFC: the older wordings still read", () => {
  const out = parse(mail("o1", "❗ You have done a UPI txn. Check details!", "Greetings from HDFC Bank! Rs.551.00 is debited from your account ending 1234 towards VPA ****load@yapl (Amazon Pay Balance) on 09-12-26. UPI transaction reference no.: 634302676000. If you did not", "2026-12-09T18:37:00"));
  assert.deepEqual([out.amount, out.direction, out.account], [551, "out", "HDFC Bank Savings XX1234"]);
  const neft = parse(mail("o2", "Update", "Update! INR 54,606.00 deposited in HDFC Bank A/c XX1234 on 30-OCT-26 for NEFT Cr-HDFC0000000-EXAMPLE EMPLOYER LTD-YOUR NAME-EMP0001.Avl bal INR 54,606.00."));
  assert.deepEqual([neft.amount, neft.direction], [54606, "in"]);
  const card = parse(mail("o3", "A payment was made using your Credit Card", "We would like to inform you that Rs. 593.00 has been debited from your HDFC Bank Credit Card ending 5678 towards MYNTRA on 27 Dec, 2026 at 21:38:52. To check"));
  assert.deepEqual([card.amount, card.account, card.category], [593, "HDFC Credit Card XX5678", "Shopping"]);
});
test("a run files the salary, and names a bank alert it can't read (not OTPs)", () => {
  const { ctx, tabs } = script({ props: { ingestSecret: "x" }, mails: [SALARY,
    mail("n1", "Some new alert", "INR 700.00 was debited in a wording nobody has seen"),
    mail("n2", "OTP For online Ecom Transaction", "123456 is the OTP for the transaction of INR 1999.00"),
    mail("n3", "Congratulations! vouchers", "vouchers worth over Rs. 2200 are here")] });
  const msg = ctx.collect();
  assert.equal(tabs.Transactions.rows.length, 2);
  assert.match(msg, /Added 1.*ignored 3.*COULD NOT READ 1: Some new alert/);
});
test("how far back: 10 days after an update, then 2, then 10 again a day later or after a gap", () => {
  const now = new Date("2026-12-31T19:05:00").getTime(), H = 3600000;
  const back = (props) => script({ props }).ctx.lookback_();
  assert.equal(back({}), 10);
  assert.equal(back({ lastFull: "4.5|" + now, lastRun: String(now) }), 10);
  assert.equal(back({ lastFull: "4.6|" + (now - 2 * H), lastRun: String(now - H) }), 2);
  assert.equal(back({ lastFull: "4.6|" + (now - 21 * H), lastRun: String(now - H) }), 10);
  const s = script(); s.ctx.collect(); s.ctx.collect();
  assert.ok(s.seen.searches[0].endsWith("newer_than:10d") && s.seen.searches[1].endsWith("newer_than:2d"));
});
test("the minute check: collects when asked or when the hourly run is late, and rests at night", () => {
  const now = new Date("2026-12-31T19:05:00").getTime(), base = { ingestSecret: "x", sheetId: "sheet", lastRun: String(now - 600000) };
  let s = script({ props: { ...base } }); s.ctx.checkRefresh();
  assert.deepEqual([s.seen.fetches, s.seen.searches.length], [1, 0], "nothing asked: one quick call");
  s = script({ props: { ...base }, refresh: true }); s.ctx.checkRefresh();
  assert.equal(s.seen.searches.length, 1, "asked: collects");
  s = script({ props: { ...base, lastRun: String(now - 80 * 60000) } }); s.ctx.checkRefresh();
  assert.equal(s.seen.searches.length, 1, "late: collects");
  s = script({ props: { ...base, lastRun: String(now - 80 * 60000), healedAt: String(now - 60000) } }); s.ctx.checkRefresh();
  assert.equal(s.seen.searches.length, 0, "but not every minute");
  s = script({ props: { ...base }, now: "2026-12-31T03:05:00" }); s.ctx.checkRefresh();
  assert.equal(s.seen.fetches, 0, "3:05 at night: rests");
});
