// The website (rust/dist, built by rust/build-web.sh) used like a person would, on the made-up demo data (?demo, as
// if it were 8 Dec 2026): every tab and the sheets behind them, adding a payment, searching, editing one, hiding
// amounts, the colour and theme choices, an address that opens a sheet, the phone's Back, and the laptop: its sidebar
// and header, the payments table with a payment open beside it, the keys (1–7, N, /, Esc), dark, 1024 to 1920 wide.
// Fails on anything the page reports as broken (a crash, an error in the console). Saves a picture of every screen.
//   node tools/ui/app.test.mjs [pictures folder]
import { chromium } from "playwright";
import fs from "fs";
import path from "path";
import url from "url";
import assert from "assert";

const ROOT = path.resolve(path.dirname(url.fileURLToPath(import.meta.url)), "../..");
const DIST = path.join(ROOT, "rust/dist");
const OUT = process.argv[2] || path.join(ROOT, "tools/ui/shots");
assert.ok(fs.existsSync(path.join(DIST, "index.html")), "build the website first: rust/build-web.sh");
fs.mkdirSync(OUT, { recursive: true });

const TYPES = { ".js": "text/javascript", ".html": "text/html", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json", ".woff2": "font/woff2",
  ".svg": "image/svg+xml", ".png": "image/png", ".webmanifest": "application/manifest+json" };
// the pre-installed Chromium where a machine has one (CI uses Playwright's own)
const PW = "/opt/pw-browsers";
const CHROMIUM = process.env.CHROMIUM || (fs.existsSync(PW) ? fs.readdirSync(PW).filter((d) => /^chromium-\d+$/.test(d)).sort().reverse()
  .flatMap((d) => ["chrome-linux64", "chrome-linux"].map((sub) => path.join(PW, d, sub, "chrome"))).find((f) => fs.existsSync(f)) : undefined);
const browser = await chromium.launch(CHROMIUM ? { executablePath: CHROMIUM } : {});
const pages = [];
async function page(opts) {
  // no service worker: it would fetch from the real site, past the stand-in below
  const ctx = await browser.newContext({ ...opts, serviceWorkers: "block" });
  // the site from rust/dist, at its real address; nothing else is reachable (the demo never asks the server)
  await ctx.route("**/*", (r) => {
    const u = new URL(r.request().url());
    if (u.hostname !== "yash-money.pages.dev") return r.abort();
    let f = path.join(DIST, decodeURIComponent(u.pathname));
    if (!f.startsWith(DIST) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) f = path.join(DIST, "index.html");
    return r.fulfill({ body: fs.readFileSync(f), contentType: TYPES[path.extname(f)] || "application/octet-stream" });
  });
  ctx.setDefaultTimeout(15000);
  const p = await ctx.newPage();
  pages.push(p);
  const errors = [];
  p.on("pageerror", (e) => errors.push(String(e)));
  p.on("console", (m) => { if (m.type() === "error" && !/Failed to load resource|ERR_FAILED/.test(m.text())) errors.push(m.text()); });
  p.errors = errors;
  return p;
}
let n = 0;
// on a failure, what any page that crashed says (the crash screen covers everything, so a click elsewhere times out)
const ok = async (name, fn) => {
  try { await fn(); } catch (e) {
    for (const p of pages) { const c = await p.locator("#crash").innerText({ timeout: 2000 }).catch(() => ""); if (c) console.log("crash on the page:\n" + c.slice(0, 3000)); }
    throw e;
  }
  n++; console.log("ok   " + name);
};
const shot = (p, name) => p.screenshot({ path: path.join(OUT, name + ".png") });
const healthy = async (p, where) => {
  if (await p.locator("#crash").count()) assert.fail(where + ": the page crashed: " + (await p.locator("#crash").textContent()));
  assert.deepStrictEqual(p.errors, [], where + ": errors in the page");
};
const TABS = ["Today", "Plan", "Cards", "Spending", "Activity", "Trips", "Rewards"];
// a page: on a phone through the grid button's list of pages, on a laptop from the sidebar
const tab = async (p, name) => {
  if (await p.locator(".fb-menu").count()) {
    if (!(await p.locator(".menu").count())) { await p.locator(".fb-menu").click(); await p.locator(".menu").waitFor(); }
    await p.locator(".menu").getByLabel(name, { exact: true }).click();
    await p.locator(".menu").waitFor({ state: "detached" });
  } else await p.locator("nav.dock").getByLabel(name, { exact: true }).click();
};
const sheet = (p) => p.locator(".sheet");
// Add a payment: on a phone the last thing in the grid button's list
const addPayment = async (p) => { await p.locator(".fb-menu").click(); await p.locator(".menu").waitFor(); await p.locator(".menu").getByLabel("Add a payment", { exact: true }).click(); };
const closeSheet = async (p) => { await p.locator(".sheet-x").click(); await p.waitForTimeout(350); };
const open = async (p, q) => { await p.goto("https://yash-money.pages.dev/" + (q || "?demo&at=2026-12-08")); await p.locator("nav.dock").waitFor({ timeout: 30000 }); await p.waitForTimeout(800); };

/* ---------------- a phone ---------------- */
const phone = await page({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
await open(phone);

await ok("every tab opens and draws", async () => {
  for (const t of TABS) {
    await tab(phone, t); await phone.waitForTimeout(700);
    assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), t, "the title says " + t);
    assert.ok((await phone.locator(".page").first().innerText()).trim().length > 40, t + " shows something");
    await shot(phone, "phone-light-" + t.toLowerCase());
    if (t === "Today") await phone.locator(".fb-row").screenshot({ path: path.join(OUT, "part-dock.png") });
    if (t === "Plan") { const emi = phone.locator("section.panel").filter({ hasText: "EMIs" }).first(); if (await emi.count()) { await emi.scrollIntoViewIfNeeded(); await emi.screenshot({ path: path.join(OUT, "part-emis.png") }); } }
    await healthy(phone, t);
  }
  await phone.getByLabel("Settings", { exact: true }).first().click(); await phone.waitForTimeout(700);
  assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), "Settings");
  await shot(phone, "phone-light-settings");
  await healthy(phone, "Settings");
});

await ok("Today: Safe to spend, and how it's worked out", async () => {
  await tab(phone, "Today"); await phone.waitForTimeout(500);
  await phone.locator(".hero").first().waitFor();
  const how = phone.getByText("How this is worked out", { exact: false }).first();
  if (await how.count()) { await how.click(); await sheet(phone).waitFor(); await shot(phone, "phone-light-explain"); await closeSheet(phone); }
  await healthy(phone, "Today");
});

await ok("add a payment, find it by searching, edit it", async () => {
  await tab(phone, "Activity"); await phone.waitForTimeout(500);
  await addPayment(phone); await sheet(phone).waitFor();
  await phone.locator(".sheet input").first().fill("432");
  await phone.locator(".sheet input").nth(1).fill("Test lunch");
  await shot(phone, "phone-light-add");
  await phone.locator(".sheet .actions .btn").click(); await phone.waitForTimeout(500);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.match(await phone.locator(".toast").first().textContent(), /Added ₹432/);
  await phone.locator(".search input").fill("Test lunch"); await phone.waitForTimeout(400);
  const row = phone.locator(".page .rows").getByText("Test lunch").first();
  await row.waitFor();
  await row.click(); await sheet(phone).waitFor();
  await shot(phone, "phone-light-transaction");
  await phone.locator(".sheet .chip").filter({ hasText: "Groceries" }).first().click();
  await phone.locator(".sheet .actions .btn").last().click(); await phone.waitForTimeout(500);
  assert.match(await phone.locator(".page").first().innerText(), /Groceries/, "the new category shows");
  await phone.locator(".search input").fill("");
  await healthy(phone, "Activity");
});

await ok("Activity: the payments of one card", async () => {
  await tab(phone, "Activity"); await phone.waitForTimeout(500);
  const chip = (t) => phone.locator(".page .chip").filter({ hasText: new RegExp("^" + t + "$") });
  const rows = () => phone.locator(".page .day-card .row").allInnerTexts();
  assert.strictEqual(await phone.locator(".act-cards").count(), 0, "only under Cards");
  await chip("Cards").click(); await phone.waitForTimeout(300);
  assert.ok(await phone.locator(".act-cards .chip").count() >= 3, "all cards, then each card");
  const all = await rows();
  await chip("Lotus Orbit").click(); await phone.waitForTimeout(300);
  const one = await rows();
  assert.ok(one.length && one.every((r) => r.includes("Lotus Orbit ·")) && !all.every((r) => r.includes("Lotus Orbit ·")), "only that card's payments");
  assert.strictEqual(await chip("Lotus Orbit").count(), 1, "the card is said once");
  await shot(phone, "phone-light-activity-card"); await healthy(phone, "Activity, one card");
  await chip("Bank").click(); await phone.waitForTimeout(300);
  assert.ok((await rows()).length, "leaving Cards drops the card"); assert.strictEqual(await phone.locator(".act-cards, .active-f").count(), 0);
  await chip("All").click(); await phone.waitForTimeout(200);
});

await ok("money in on a card: a refund, and a bill payment", async () => {
  await tab(phone, "Activity"); await phone.waitForTimeout(500);
  const addIn = async () => {
    await addPayment(phone); await sheet(phone).waitFor();
    await phone.locator(".sheet .seg-o").filter({ hasText: "Money in" }).click(); await phone.waitForTimeout(250);
    await phone.locator(".sheet .chip").filter({ hasText: "Lotus Orbit" }).first().click(); await phone.waitForTimeout(250);
  };
  // a refund to the card
  await addIn();
  const kinds = await phone.locator(".sheet .chips").nth(1).innerText();
  assert.match(kinds, /Bill payment/); assert.match(kinds, /Refund/); assert.doesNotMatch(kinds, /Salary/, "a card's own kinds");
  await phone.locator(".sheet .chip").filter({ hasText: /^Refund$/ }).click();
  await phone.locator(".sheet input").first().fill("321");
  await phone.locator(".sheet input").nth(1).fill("Shoe refund");
  await phone.waitForTimeout(300);   // the chips' colour change settles first
  await shot(phone, "phone-light-add-card-in");
  await phone.locator(".sheet .actions .btn").click(); await phone.waitForTimeout(500);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.match(await phone.locator(".toast").first().textContent(), /Added ₹321 in/);
  await phone.locator(".search input").fill("Shoe refund"); await phone.waitForTimeout(400);
  const row = phone.locator(".page .rows").getByText("Shoe refund").first();
  await row.waitFor();
  assert.match(await phone.locator(".page .rows").first().innerText(), /Lotus Orbit/, "listed on the card");
  await phone.locator(".search input").fill("");
  // a bill payment to the card from somewhere the emails don't cover
  await addIn();
  assert.strictEqual(await phone.locator(".sheet input").count(), 1, "only the amount (and the day) to fill in");
  await phone.locator(".sheet input").first().fill("1000");
  assert.match(await phone.locator(".sheet .actions .btn").innerText(), /Record payment/);
  await phone.locator(".sheet .actions .btn").click(); await phone.waitForTimeout(500);
  assert.match(await phone.locator(".toast").first().textContent(), /payment to Lotus Orbit recorded|Lotus Orbit bill paid in full/);
  await healthy(phone, "money in on a card");
});

await ok("hide amounts, then show them again", async () => {
  await tab(phone, "Today"); await phone.waitForTimeout(400);
  await phone.getByLabel("Hide amounts").click(); await phone.waitForTimeout(400);
  assert.ok(!/₹\s?\d/.test(await phone.locator(".hero").first().innerText()), "no amounts on Safe to spend");
  await shot(phone, "phone-light-hidden");
  await phone.getByLabel("Show amounts").click(); await phone.waitForTimeout(300);
  assert.ok(/₹/.test(await phone.locator(".hero").first().innerText()));
});

// a folded section of Plan or Rewards, opened
const fold = (p, title) => p.locator(".fold").filter({ has: p.locator("h2", { hasText: title }) });
async function unfold(p, title) {
  const b = fold(p, title).locator(".fold-b");
  if (await b.getAttribute("aria-expanded") !== "true") { await b.click(); await p.waitForTimeout(500); }
}
await ok("Plan and Rewards: each section is one line until it's tapped, and stays as you left it", async () => {
  for (const [t, n, title, inside] of [["Plan", 5, /^Goals$/, ".card"], ["Rewards", 5, /^Earned this month/, ".row"]]) {
    await tab(phone, t); await phone.waitForTimeout(500);
    const all = phone.locator(".page .fold");
    assert.ok(await all.count() >= n, `${t}: ${await all.count()} folded sections`);
    assert.strictEqual(await phone.locator(".page .fold.on").count(), 0, t + ": all folded to start with");
    for (const x of await all.all()) assert.ok((await x.locator(".fold-l").innerText()).trim().length > 3, "says what's inside: " + await x.innerText());
    await phone.screenshot({ path: path.join(OUT, `phone-light-${t.toLowerCase()}-folded.png`), fullPage: true });
    const f = fold(phone, title);
    assert.strictEqual(await f.locator(inside).count(), 0);
    await f.locator(".fold-b").click(); await phone.waitForTimeout(500);
    assert.ok(await f.locator(inside).count() > 0, "opens");
    await tab(phone, "Today"); await phone.waitForTimeout(300); await tab(phone, t); await phone.waitForTimeout(500);
    assert.ok(await f.locator(inside).count() > 0, "still open after going away and back");
    await f.locator(".fold-b").click(); await phone.waitForTimeout(400);
    assert.strictEqual(await f.locator(inside).count(), 0, "closes");
    await healthy(phone, t + " folded");
  }
  // hiding amounts covers the one-liners too
  await tab(phone, "Today"); await phone.waitForTimeout(400); await phone.getByLabel("Hide amounts").click();
  await tab(phone, "Plan"); await phone.waitForTimeout(500);
  for (const x of await phone.locator(".fold-l").allInnerTexts()) assert.ok(!/₹\d/.test(x), x);
  await tab(phone, "Today"); await phone.waitForTimeout(400); await phone.getByLabel("Show amounts").click();
});

await ok("Trips: the trip becomes a goal on Plan in one tap", async () => {
  await tab(phone, "Trips"); await phone.waitForTimeout(500);
  const s = phone.locator(".saveup");
  assert.match(await s.innerText(), /Save up for it[\s\S]*₹[\d,]+ by \d+ \w+ \d{4}: ₹[\d,]+ a month/);
  await s.scrollIntoViewIfNeeded(); await shot(phone, "phone-light-trips-saveup");
  await s.locator(".btn", { hasText: "Make it a goal" }).click(); await phone.waitForTimeout(500);
  assert.match(await phone.locator(".toast").first().textContent(), /On Plan: ₹[\d,]+ a month/);
  assert.match(await s.innerText(), /On your plan/); assert.strictEqual(await s.locator(".btn", { hasText: "Make it a goal" }).count(), 0);
  await s.locator(".btn", { hasText: "See it on Plan" }).click(); await phone.waitForTimeout(700);
  const g = phone.locator(".card", { hasText: "Trip to " });
  assert.strictEqual(await g.count(), 1); await g.scrollIntoViewIfNeeded(); await shot(phone, "phone-light-plan-trip-goal");
  const del = g.getByRole("button", { name: /remove|delete/i }).first();
  await del.click(); await phone.waitForTimeout(300); await del.click(); await phone.waitForTimeout(500);
  assert.strictEqual(await g.count(), 0, "removed again");
  await healthy(phone, "trip goal");
});

await ok("Spending: a category's monthly limit", async () => {
  await tab(phone, "Spending"); await phone.waitForTimeout(600);
  const box = phone.locator(".cats");
  await box.locator(".btn", { hasText: "Set limits" }).click(); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  await sheet(phone).getByLabel("Limit for Food & dining").fill("100");
  await sheet(phone).getByLabel("Limit for Shopping").fill("900000");
  await shot(phone, "phone-light-limits");
  await sheet(phone).locator(".btn", { hasText: "Save limits" }).click(); await phone.waitForTimeout(600);
  assert.strictEqual(await sheet(phone).count(), 0, "saved and closed");
  assert.match(await box.locator(".row", { hasText: "Food & dining" }).innerText(), /₹[\d,]+ over ₹100/);
  assert.match(await box.locator(".row", { hasText: "Shopping" }).innerText(), /\d+% of ₹9,00,000/);
  await box.scrollIntoViewIfNeeded(); await shot(phone, "phone-light-spending-limits");
  await box.locator(".btn", { hasText: /^Limits$/ }).click(); await sheet(phone).waitFor(); await phone.waitForTimeout(300);
  for (const c of ["Food & dining", "Shopping"]) await sheet(phone).getByLabel("Limit for " + c).fill("");
  await sheet(phone).locator(".btn", { hasText: "Save limits" }).click(); await phone.waitForTimeout(600);
  assert.strictEqual(await box.locator(".lim").count(), 0, "taken off again");
  await healthy(phone, "limits");
});

await ok("the sheets behind Plan, Cards, Trips and Rewards open and close", async () => {
  for (const [t, name, pick] of [["Plan", "goal", (p) => p.locator(".addrow").filter({ hasText: "Add a goal" })],
    ["Plan", "salary", (p) => p.locator("button").filter({ hasText: "Salary settings" })],
    ["Cards", "card", (p) => p.locator(".stack .slot.last .face")],
    ["Trips", "sources", (p) => p.locator("button").filter({ hasText: "Where the numbers come from" })],
    ["Trips", "card", (p) => p.locator(".page button.row").filter({ hasText: /per ₹100/ })],
    ["Trips", "way", (p) => p.locator(".bk-best")],
    ["Rewards", "card", (p) => p.locator(".page .rows .press, .page .rows button")]]) {
    await tab(phone, t); await phone.waitForTimeout(500);
    if (t === "Plan") await unfold(phone, /^Goals$/); if (t === "Rewards") await unfold(phone, /^Earned this month/);
    const b = pick(phone).first();
    await b.scrollIntoViewIfNeeded(); await b.click();
    await sheet(phone).waitFor().catch(async (e) => { await shot(phone, "fail-" + t + "-" + name); throw new Error(t + " " + name + ": no sheet opened (" + (await b.textContent()) + ")"); });
    assert.ok((await sheet(phone).innerText()).trim().length > 20, t + " " + name + ": the sheet shows something");
    await shot(phone, "phone-light-" + t.toLowerCase() + "-" + name);
    await closeSheet(phone);
    assert.strictEqual(await sheet(phone).count(), 0, "closed");
    await healthy(phone, t + " " + name);
  }
});

await ok("Trips: search any city, see the best way to book and the points there, at home and abroad", async () => {
  await tab(phone, "Trips"); await phone.waitForTimeout(500);
  const ends = () => phone.locator(".tk-n").allInnerTexts();
  const go = async (label, text, want) => {
    await phone.locator(".tk-end").nth(label === "from" ? 0 : 1).click(); await sheet(phone).waitFor();
    await phone.getByLabel("Search a city").fill(text); await phone.waitForTimeout(200);
    const hit = sheet(phone).locator("button.row").first();
    assert.match(await hit.innerText(), new RegExp(want), text + " finds " + want);
    if (label === "to" && text === "bombay") await shot(phone, "phone-light-trips-search");
    await hit.click(); await sheet(phone).waitFor({ state: "detached" }); await phone.waitForTimeout(400);
  };
  assert.deepStrictEqual(await ends(), ["Delhi", "Goa"], "starts within India");
  assert.match(await phone.locator(".page").innerText(), /Air India Maharaja Club[\s\S]*5,000 points each way[\s\S]*IndiGo BluChip[\s\S]*Club ITC/, "the points programmes within India");
  await go("to", "bombay", "Mumbai"); await go("from", "banglore", "Bengaluru");
  assert.deepStrictEqual(await ends(), ["Bengaluru", "Mumbai"]);
  await phone.getByLabel("Swap the two cities").click(); await phone.waitForTimeout(600);
  assert.deepStrictEqual(await ends(), ["Mumbai", "Bengaluru"]);
  // a typed fare is what it's all worked out on
  const fare = phone.getByLabel("Round-trip fare for one person in rupees");
  await fare.fill("10000"); await fare.press("Tab"); await phone.waitForTimeout(400);
  assert.match(await phone.locator(".bk").first().innerText(), /2 people, there and back · your price/);
  await phone.locator(".bk-more").first().click(); await phone.waitForTimeout(500); await phone.locator(".bk").first().scrollIntoViewIfNeeded(); await shot(phone, "phone-light-trips-ways");
  await go("to", "thailand", "Bangkok");
  assert.match(await phone.locator(".page").innerText(), /KrisFlyer[\s\S]*20,000 miles each way/, "and abroad");
  assert.ok(!/IndiGo BluChip/.test(await phone.locator(".page").innerText()));
  await phone.locator(".tk-end").nth(1).click(); await sheet(phone).waitFor(); await phone.getByLabel("Search a city").fill("qqqqq"); await phone.waitForTimeout(200);
  assert.match(await sheet(phone).innerText(), /nearest bigger city/, "a place that isn't there says what to do"); await closeSheet(phone);
  await phone.getByText("Start again").click(); await phone.waitForTimeout(400);
  assert.deepStrictEqual(await ends(), ["Delhi", "Goa"]);
  await healthy(phone, "Trips");
});

await ok("the floating buttons: Cards, Today in the middle, and the list of pages with Add", async () => {
  await tab(phone, "Today"); await phone.waitForTimeout(400);
  await phone.locator(".fb-menu").click(); await phone.locator(".menu").waitFor(); await phone.waitForTimeout(450);
  assert.strictEqual(await phone.locator(".menu .mi").count(), 9, "every page, Settings and Add a payment");
  assert.strictEqual((await phone.locator(".menu .mi").last().innerText()).trim(), "Add payment", "Add a payment nearest the thumb");
  assert.strictEqual((await phone.locator(".menu .mi.on").innerText()).trim(), "Today", "the page you're on is marked");
  await shot(phone, "phone-light-menu");
  await phone.locator(".menu-scrim").click({ position: { x: 40, y: 200 } }); await phone.waitForTimeout(300);
  assert.strictEqual(await phone.locator(".menu").count(), 0, "a tap beside it closes the list");
  await phone.locator(".title-btn").click(); await phone.locator(".menu").waitFor();
  assert.strictEqual(await phone.evaluate(() => window.UI.back()), true, "Back closes the list first"); await phone.waitForTimeout(300);
  assert.strictEqual(await phone.locator(".menu").count(), 0);
  await phone.locator(".fb-row").getByLabel("Cards", { exact: true }).click(); await phone.waitForTimeout(600);
  assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), "Cards", "the card button opens Cards");
  await phone.locator(".fb-row > .fb").nth(1).click(); await phone.waitForTimeout(600);
  assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), "Today", "the middle button opens Today");
  await healthy(phone, "floating buttons");
});

await ok("Cards: the wallet, a card's sheet, its back, and Payments from it", async () => {
  await tab(phone, "Cards"); await phone.waitForTimeout(600);
  const n = await phone.locator(".stack .face").count();
  assert.ok(n >= 2, "every card in the wallet");
  // the summary folds away under one line
  await phone.locator(".sumrow").click(); await phone.waitForTimeout(300);
  assert.match(await phone.locator(".page").first().innerText(), /To pay on|Card bills/, "the summary opens");
  await phone.locator(".sumrow").click(); await phone.waitForTimeout(300);
  // the top card, by its visible edge
  await phone.locator(".stack .face").first().click({ position: { x: 120, y: 22 } }); await sheet(phone).waitFor(); await phone.waitForTimeout(500);
  const txt = await sheet(phone).innerText();
  assert.match(txt, /Remaining limit|On the card/); assert.match(txt, /To pay/); assert.match(txt, /Record payment/);
  await shot(phone, "phone-light-card-sheet");
  await phone.locator(".sheet .flip .face").first().click(); await phone.waitForTimeout(800);
  assert.strictEqual(await phone.locator(".sheet .flip.on").count(), 1, "the card turns over");
  assert.match(await phone.locator(".sheet .face.back").innerText(), /Card number[\s\S]*Statement/);
  await shot(phone, "phone-light-card-back");
  await phone.locator(".sheet button").filter({ hasText: /^Payments$/ }).click(); await phone.waitForTimeout(400);
  assert.match(await sheet(phone).innerText(), /Payments to/, "Payments opens from the card");
  await closeSheet(phone);
  await healthy(phone, "Cards");
});

await ok("Cards: add a card by hand; it joins the wallet with its limit", async () => {
  await tab(phone, "Cards"); await phone.waitForTimeout(500);
  const n = await phone.locator(".stack .face").count();
  await phone.locator(".addrow").filter({ hasText: "Add a card" }).click(); await sheet(phone).waitFor();
  await phone.locator(".sheet .chip").filter({ hasText: /^Axis$/ }).click();
  await phone.locator(".sheet .chip").filter({ hasText: "Axis Horizon" }).click(); await phone.waitForTimeout(200);
  assert.strictEqual(await phone.locator(".sheet input").first().inputValue(), "Axis Horizon", "picking the card fills its name");
  await phone.locator(".sheet .actions .btn").click(); await phone.waitForTimeout(300);
  assert.match(await sheet(phone).innerText(), /last 4 digits/, "the missing digits are asked for");
  await phone.locator(".sheet input").nth(1).fill("9876");
  await phone.locator(".sheet input").nth(2).fill("131000");
  await phone.locator(".sheet input").nth(3).fill("15");
  await shot(phone, "phone-light-add-card");
  await phone.locator(".sheet .actions .btn").click(); await phone.waitForTimeout(600);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.match(await phone.locator(".toast").first().textContent(), /Axis Horizon added/);
  assert.strictEqual(await phone.locator(".stack .face").count(), n + 1, "one more card in the wallet");
  await phone.locator(".stack .slot.last .face").click(); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  const t = await sheet(phone).innerText();
  assert.match(t, /Remaining limit[\s\S]*1,31,000/, "its limit"); assert.match(t, /No bill yet|First bill/, "a new card: no bill yet");
  await closeSheet(phone);
  await healthy(phone, "add a card");
});

await ok("Cards: edit a card — bill day, days to pay, limit, another card number", async () => {
  await tab(phone, "Cards"); await phone.waitForTimeout(500);
  await phone.locator(".stack .face", { hasText: "Axis Horizon" }).first().click({ position: { x: 60, y: 20 } }); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  await sheet(phone).locator(".cs-acts .btn", { hasText: "Edit card" }).click(); await phone.waitForTimeout(400);
  assert.match(await sheet(phone).locator("h2").innerText(), /Edit card/);
  // a bill due just after payday can be paid from the salary before; one due mid-month doesn't ask
  const due = sheet(phone).locator(".row2 input").nth(1), days = await due.inputValue(), bill = sheet(phone).locator(".row2 input").nth(0), on = await bill.inputValue();
  await bill.fill("11"); await due.fill("20"); await phone.waitForTimeout(200);
  assert.match(await sheet(phone).innerText(), /Paid from the salary before/); await shot(phone, "phone-light-editcard-payday");
  await bill.fill("21"); await phone.waitForTimeout(200);
  assert.ok(!/Paid from the salary before/.test(await sheet(phone).innerText()), "due on the 10th: no choice to make");
  await bill.fill(on); await due.fill(days);
  const field = (label) => sheet(phone).locator("label.fwrap", { hasText: label }).locator("input");
  assert.strictEqual(await field("Bill day").inputValue(), "15");
  assert.match(await sheet(phone).locator(".ec-preview").innerText(), /Next bill on 15 Dec, due 4 Jan/);
  await field("Bill day").fill("20"); await field("Due, days after").fill("20"); await phone.waitForTimeout(200);
  assert.match(await sheet(phone).locator(".ec-preview").innerText(), /Next bill on 20 Dec, due 9 Jan/, "the preview follows what's typed");
  assert.strictEqual(await field("Credit limit").inputValue(), "131000");
  await field("Credit limit").fill("150000");
  assert.strictEqual(await field("First bill").inputValue(), "2026-12-20", "a new card's first bill follows the bill day");
  await field("Add another card number").fill("1111");
  await sheet(phone).locator(".actions .btn", { hasText: "Save" }).click(); await phone.waitForTimeout(300);
  assert.match(await sheet(phone).innerText(), /ending 1111 is on Lotus Orbit/, "a number on another card is refused");
  await field("Add another card number").fill("5555");
  await shot(phone, "phone-light-edit-card");
  await sheet(phone).locator(".actions .btn", { hasText: "Save" }).click(); await phone.waitForTimeout(600);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.match(await phone.locator(".toast").first().textContent(), /saved/);
  await phone.locator(".stack .face", { hasText: "Axis Horizon" }).first().click({ position: { x: 60, y: 20 } }); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  const t = await sheet(phone).innerText();
  assert.match(t, /5555/, "the new number is on the card"); assert.match(t, /1,50,000/, "the new limit");
  await closeSheet(phone);
  // the same form from Settings → Your banks and cards
  await tab(phone, "Settings"); await phone.waitForTimeout(400);
  await phone.locator(".set-row", { hasText: "Your banks and cards" }).first().click(); await sheet(phone).waitFor(); await phone.waitForTimeout(300);
  assert.match(await sheet(phone).innerText(), /Lotus Shopper[\s\S]*bill on the 20th, due 20 days later/);
  await sheet(phone).locator(".row", { hasText: "Axis Horizon" }).click(); await phone.waitForTimeout(400);
  assert.strictEqual(await field("Bill day").inputValue(), "20");
  assert.strictEqual(await sheet(phone).locator(".ec-num").count(), 2, "9876 and 5555");
  await closeSheet(phone);
  await healthy(phone, "edit a card");
});

await ok("Cards: an overdue bill says why, and \"Paid already?\" clears it", async () => {
  await tab(phone, "Cards"); await phone.waitForTimeout(500);
  const box = phone.locator(".alertbox.a-alert");
  assert.match(await box.innerText(), /bill to pay now[\s\S]*late/);
  assert.doesNotMatch(await phone.locator(".page").first().innerText(), /\d{4,}d ago/, "no card 'not used' for thousands of days");
  await box.locator(".ab-open").first().click(); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  assert.match(await sheet(phone).innerText(), /hasn't seen a payment for this bill/, "the card says why it's overdue");
  await closeSheet(phone);
  await box.locator(".ab-paid").first().click(); await sheet(phone).waitFor();
  assert.match(await sheet(phone).innerText(), /Record a payment/);
  assert.ok(Number((await sheet(phone).locator("input").first().inputValue())) > 0, "the bill's amount is filled in");
  await sheet(phone).locator(".actions .btn").click(); await phone.waitForTimeout(600);
  assert.match(await phone.locator(".toast").first().textContent(), /paid in full/);
  assert.strictEqual(await phone.locator(".alertbox.a-alert").count(), 0, "nothing left to pay now");
  await healthy(phone, "paid already");
});

await ok("Plan: subscriptions found from the pattern; one taken off the list and put back", async () => {
  await tab(phone, "Plan"); await phone.waitForTimeout(500);
  const box = phone.locator(".panel").filter({ has: phone.locator("h2", { hasText: /^Subscriptions$/ }) });
  await unfold(phone, /^Subscriptions$/); await box.scrollIntoViewIfNeeded();
  const rows = box.locator(".subs-sum + .rows .row");
  assert.strictEqual(await rows.count(), 3, "music, phone plan, streaming");
  const t = await box.innerText();
  assert.match(t, /Netflix\.com[\s\S]*Every month · Lotus Orbit[\s\S]*Late · 4 Dec/, "the December charge hasn't come");
  assert.match(t, /Jio Prepaid Recharge[\s\S]*Every 28 days/);
  assert.match(t, /a month[\s\S]*a year/);
  await shot(phone, "phone-light-plan-subscriptions");
  await rows.filter({ hasText: "Spotify" }).click(); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  assert.match(await sheet(phone).innerText(), /Went up from ₹119 on 7 Oct[\s\S]*Charges \(7\)/, "the price change and every charge");
  await sheet(phone).locator(".btn", { hasText: "Take off the list" }).click(); await phone.waitForTimeout(500);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.strictEqual(await rows.count(), 2, "one fewer");
  await box.locator(".subs-more").click(); await phone.waitForTimeout(300);
  await box.locator(".row", { hasText: "Put back" }).click(); await phone.waitForTimeout(500);
  assert.strictEqual(await rows.count(), 3, "back on the list");
  await healthy(phone, "subscriptions");
});

await ok("Plan: add a subscription yourself, change it, remove it", async () => {
  await tab(phone, "Plan"); await phone.waitForTimeout(500);
  const box = phone.locator(".panel").filter({ has: phone.locator("h2", { hasText: /^Subscriptions$/ }) });
  await unfold(phone, /^Subscriptions$/);
  await box.locator(".addrow", { hasText: "Add a subscription" }).click(); await sheet(phone).waitFor(); await phone.waitForTimeout(300);
  await sheet(phone).locator(".actions .btn", { hasText: "Add subscription" }).click(); await phone.waitForTimeout(200);
  assert.match(await sheet(phone).innerText(), /Give it a name/, "what to fix");
  await sheet(phone).locator("input").nth(0).fill("Amazon Prime");
  await sheet(phone).locator("input").nth(1).fill("1499");
  await sheet(phone).locator(".chip", { hasText: /^Every year$/ }).click();
  await sheet(phone).locator('input[type="date"]').fill("2027-03-15");
  await sheet(phone).locator(".chip", { hasText: "Lotus Shopper" }).click();
  await shot(phone, "phone-light-add-subscription");
  await sheet(phone).locator(".actions .btn", { hasText: "Add subscription" }).click(); await phone.waitForTimeout(500);
  assert.strictEqual(await sheet(phone).count(), 0, "the sheet closes");
  assert.match(await phone.locator(".toast").first().textContent(), /Subscription added/);
  const row = box.locator(".row", { hasText: "Amazon Prime" });
  assert.match(await row.innerText(), /Every year · Lotus Shopper · added by you[\s\S]*1,499[\s\S]*15 Mar/);
  await row.click(); await sheet(phone).waitFor(); await phone.waitForTimeout(300);
  await sheet(phone).locator(".btn", { hasText: /^Edit$/ }).click(); await phone.waitForTimeout(300);
  await sheet(phone).locator("input").nth(1).fill("1799");
  await sheet(phone).locator(".actions .btn", { hasText: /^Save$/ }).click(); await phone.waitForTimeout(500);
  assert.match(await row.innerText(), /1,799/, "the new price");
  await row.click(); await sheet(phone).waitFor(); await phone.waitForTimeout(300);
  await sheet(phone).locator(".btn", { hasText: /^Remove$/ }).click(); await phone.waitForTimeout(500);
  assert.strictEqual(await row.count(), 0, "removed");
  await healthy(phone, "add a subscription");
});

await ok("Plan: a goal says what next month asks for, catching up on its own", async () => {
  await tab(phone, "Plan"); await phone.waitForTimeout(500);
  await unfold(phone, /^Goals$/);
  const goal = phone.locator(".card", { hasText: "Laptop" });
  await goal.scrollIntoViewIfNeeded();
  assert.match(await goal.locator(".goal-next").innerText(), /^Next month ₹[\d,]+, or ₹[\d,]+ if this month's ₹[\d,]+ isn't moved\.$/);
  await shot(phone, "phone-light-plan-goals");
  await healthy(phone, "goals next month");
});

await ok("Spending: the ring's pieces fit in one turn, six at most", async () => {
  await tab(phone, "Spending"); await phone.waitForTimeout(600);
  for (const m of ["Dec", "Nov", "Oct"]) {
    await phone.locator(".chip, button", { hasText: new RegExp("^" + m + "$") }).first().click(); await phone.waitForTimeout(500);
    const n = await phone.locator(".donut2 .dseg").count();
    assert.ok(n >= 1 && n <= 6, `${m}: ${n} pieces`);
    // each piece starts where the one before ended (clockwise from the top), and the last ends before the top again
    const ends = await phone.locator(".donut2 .dseg").evaluateAll((ps) => ps.map((p) => { const t = p.getTotalLength(); const a = p.getPointAtLength(0), b = p.getPointAtLength(t * 0.5); return [a.x, a.y, b.x, b.y]; }));
    const ang = ends.map(([x, y]) => (Math.atan2(x - 180, -(y - 150)) + 2 * Math.PI) % (2 * Math.PI));
    for (let i = 1; i < ang.length; i++) assert.ok(ang[i] > ang[i - 1], `${m}: piece ${i} doesn't fold back over the ones before`);
  }
  await healthy(phone, "donut");
});

await ok("Rewards: points and miles, with a balance typed in", async () => {
  await tab(phone, "Rewards"); await phone.waitForTimeout(500);
  const box = phone.locator(".panel").filter({ has: phone.locator("h2", { hasText: /^Points and miles$/ }) });
  await unfold(phone, /^Points and miles$/);
  assert.match(await box.innerText(), /Harbour Miles[\s\S]*Travel Credits since 14 Nov[\s\S]*as Accor points/);
  await box.locator(".row").first().click(); await sheet(phone).waitFor(); await phone.waitForTimeout(400);
  const t = await sheet(phone).innerText();
  assert.match(t, /Where they move[\s\S]*Air India Maharaja Club[\s\S]*1:1[\s\S]*Accor Live Limitless[\s\S]*2 Travel Credits make 1 Accor point/);
  assert.match(t, /expire 24 months/); assert.match(t, /add-on card/);
  await sheet(phone).locator("input").first().fill("12500");
  await sheet(phone).locator(".actions .btn", { hasText: "Save balance" }).click(); await phone.waitForTimeout(500);
  assert.match(await phone.locator(".toast").first().textContent(), /Balance saved/);
  assert.match(await sheet(phone).locator(".cs-fig").innerText(), /^12,500$/, "typed in today: nothing since");
  await shot(phone, "phone-light-points-sheet");
  await closeSheet(phone);
  assert.match(await box.innerText(), /balance from 8 Dec[\s\S]*12,500/);
  await healthy(phone, "points");
});

await ok("Rewards: a search answers", async () => {
  await tab(phone, "Rewards"); await phone.waitForTimeout(500);
  const box = phone.locator(".page input").first();
  await box.fill("a new iPhone for 80k"); await box.press("Enter"); await phone.waitForTimeout(900);
  assert.match(await phone.locator(".page").first().innerText(), /Amazon/i, "the best way mentions Amazon");
  await shot(phone, "phone-light-rewards-search");
  await healthy(phone, "Rewards search");
});

await ok("Settings: colours and the dark theme", async () => {
  await phone.getByLabel("Settings", { exact: true }).first().click(); await phone.waitForTimeout(500);
  const accent = () => phone.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim());
  const before = await accent();
  await phone.locator(".pal-list .chip").filter({ hasText: "Forest" }).click(); await phone.waitForTimeout(300);
  assert.notStrictEqual(await accent(), before, "Forest changes the accent");
  await phone.locator(".seg-o").filter({ hasText: "Dark" }).first().click(); await phone.waitForTimeout(400);
  assert.ok(await phone.evaluate(() => document.documentElement.classList.contains("dk")), "dark");
  await shot(phone, "phone-dark-settings-forest");
  await tab(phone, "Today"); await phone.waitForTimeout(500); await shot(phone, "phone-dark-today-forest");
  // back to Signal, and the dark theme for every tab's picture
  await phone.getByLabel("Settings", { exact: true }).first().click(); await phone.waitForTimeout(400);
  await phone.locator(".pal-list .chip").filter({ hasText: "Signal" }).click(); await phone.waitForTimeout(300);
  assert.strictEqual(await accent(), "#5B8CFF", "Signal's dark accent");
  for (const t of TABS) { await tab(phone, t); await phone.waitForTimeout(600); await shot(phone, "phone-dark-" + t.toLowerCase()); }
  await phone.getByLabel("Settings", { exact: true }).first().click(); await phone.waitForTimeout(400);
  await phone.locator(".seg-o").filter({ hasText: "Light" }).first().click(); await phone.waitForTimeout(300);
  assert.ok(!(await phone.evaluate(() => document.documentElement.classList.contains("dk"))));
  await healthy(phone, "Settings");
});

await ok("an address opens a place: the widget's + and an alert's Cards", async () => {
  await open(phone, "?demo&at=2026-12-08#/today?sheet=add");
  await sheet(phone).waitFor();
  assert.match(await sheet(phone).innerText(), /Add a payment/);
  assert.ok(!(await phone.evaluate(() => location.hash)), "the address goes back to plain");
  // the Android app's back button: the sheet first, then Today, then it lets the app go
  assert.strictEqual(await phone.evaluate(() => window.UI.back()), true); await phone.waitForTimeout(300);
  assert.strictEqual(await sheet(phone).count(), 0);
  await phone.evaluate(() => window.UI.open("#/cards")); await phone.waitForTimeout(500);
  assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), "Cards");
  assert.strictEqual(await phone.evaluate(() => window.UI.back()), true); await phone.waitForTimeout(300);
  assert.strictEqual((await phone.locator(".title").first().textContent()).trim(), "Today");
  assert.strictEqual(await phone.evaluate(() => window.UI.back()), false, "on Today, Back leaves the app");
  await healthy(phone, "addresses");
});

await ok("your bank balances: each bank's balance on top, That's right to confirm it, a box only for a new number", async () => {
  await open(phone, "?demo&at=2026-12-08#/today?sheet=balance");
  await sheet(phone).waitFor();
  const box = sheet(phone).locator(".balbox").first();
  assert.match(await box.innerText(), /You entered ₹[\d,]+ on \d+ \w+/);
  assert.match(await box.innerText(), /alerts?/);
  assert.strictEqual(await box.locator("input").inputValue(), "", "the box is empty: the balance isn't a placeholder");
  await shot(phone, "phone-balances");
  const now = (await box.locator(".fig").innerText()).trim();
  await box.getByRole("button", { name: "That's right", exact: true }).click(); await phone.waitForTimeout(400);
  assert.match(await box.innerText(), /Checked today/);
  assert.strictEqual((await box.locator(".fig").innerText()).trim(), now, "the balance stays as it was");
  assert.match(await box.innerText(), /You entered .* today/);
  await healthy(phone, "bank balances");
  await phone.evaluate(() => window.UI.back()); await phone.waitForTimeout(300);
});

/* ---------------- inside the Android app (a stand-in bridge) ---------------- */
await ok("inside the Android app: the phone's bars, its settings rows, and a payment from a bank SMS", async () => {
  const app = await page({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  await app.addInitScript(() => {
    const calls = (window.__calls = []);
    const rec = (n, v) => (...a) => { calls.push([n, ...a]); return typeof v === "function" ? v(...a) : v; };
    window.AndroidBridge = { version: rec("version", "1.0.999"), haptic: rec("haptic"), setBars: rec("setBars"), setBarColors: rec("setBarColors"), systemColors: rec("systemColors", "{}"),
      lockInfo: rec("lockInfo", JSON.stringify({ available: true, enabled: true, after: 60, hideRecents: false })), notifInfo: rec("notifInfo", JSON.stringify({ permission: "granted", enabled: true, muted: false })),
      pushWidget: rec("pushWidget"), clearWidget: rec("clearWidget"), hasDeviceKey: rec("hasDeviceKey", true), smsState: rec("smsState", "granted"), sessionGet: rec("sessionGet", null),
      readSms: rec("readSms", "[]") };
    // bank SMS on, with one made-up payment read before (8 Dec, 1 pm) that no bank email matches
    localStorage.setItem("money-rs-sms-on", "1");
    localStorage.setItem("money-rs-sms", JSON.stringify({ last: 0, hidden: [], items: [{ id: "sms-1796630400000-64900", ts: 1796630400000, amt: 649, dir: "out",
      desc: "CHAI POINT", account: "HDFC Bank ··1234", acct_key: null, alias: null, kind: "bank", body: "Sent Rs.649.00 From HDFC Bank A/C *1234 To CHAI POINT On 08/12/26" }] }));
  });
  await open(app);
  await app.waitForTimeout(1200);
  const calls = await app.evaluate(() => window.__calls);
  const w = calls.filter((c) => c[0] === "pushWidget");
  assert.strictEqual(w.length, 0, "the demo never sends the widget numbers");
  assert.ok(calls.some((c) => c[0] === "setBars"), "the phone's bars follow the theme");
  await app.getByLabel("Settings", { exact: true }).first().click(); await app.waitForTimeout(500);
  const text = await app.locator(".page").first().innerText();
  assert.match(text, /Fingerprint lock/); assert.match(text, /Read bank SMS/); assert.match(text, /System/, "the phone's own colours are a choice");
  assert.match(text, /Count them straight away/, "SMS is on");
  const lockAfter = app.locator(".set-row").filter({ hasText: "Lock after" }).first();
  await lockAfter.evaluate((el) => el.scrollIntoView({ block: "center" })); await app.waitForTimeout(300); await lockAfter.screenshot({ path: path.join(OUT, "part-lock-after.png") });
  // the highlight sits exactly on the chosen option
  const [hl, on] = await Promise.all([lockAfter.locator(".seg-hl").boundingBox(), lockAfter.locator(".seg-o.on").boundingBox()]);
  assert.ok(Math.abs(hl.x - on.x) < 1.5 && Math.abs(hl.width - on.width) < 1.5, "the highlight covers 1 min exactly");
  await shot(app, "app-settings");
  // the SMS payment waits in Activity; it can be added with its figures filled in, or hidden
  await tab(app, "Activity"); await app.waitForTimeout(500);
  const act = await app.locator(".page").first().innerText();
  assert.match(act, /From your SMS · waiting for the bank.s email[\s\S]*Chai Point/, act.slice(0, 300));
  await shot(app, "app-activity-sms");
  await app.locator(".page .rows").getByText("Chai Point").first().click(); await sheet(app).waitFor();
  assert.match(await sheet(app).innerText(), /From a bank SMS[\s\S]*Not mine/);
  await shot(app, "app-sms-sheet");
  await sheet(app).getByText("Add it now").click(); await app.waitForTimeout(300);
  assert.strictEqual(await app.locator(".sheet input").first().inputValue(), "649", "the amount comes filled in");
  await closeSheet(app);
  await app.locator(".page .rows").getByText("Chai Point").first().click(); await sheet(app).waitFor();
  await sheet(app).getByText("Not mine").click(); await app.waitForTimeout(400);
  assert.ok(!/Chai Point/.test(await app.locator(".page").first().innerText()), "hidden");
  await healthy(app, "inside the app");
  await app.context().close();
});

/* ---------------- a laptop ---------------- */
const lapTitle = (p) => p.locator(".main > .top .title").innerText();
await ok("a laptop: the sidebar, the header, every page laid out side by side", async () => {
  const lap = await page({ viewport: { width: 1440, height: 900 } });
  await open(lap);
  assert.strictEqual(await lap.locator(".app.wide").count(), 1, "the laptop layout");
  assert.match(await lap.locator(".safe-mini").innerText(), /Safe to spend\s*₹/, "Safe to spend in the sidebar");
  assert.strictEqual(await lap.locator(".fbar").count(), 0, "Add payment is in the header, not floating");
  for (const t of TABS) {
    await lap.locator("nav.dock").getByLabel(t, { exact: true }).click(); await lap.waitForTimeout(600);
    assert.strictEqual((await lapTitle(lap)).trim(), t, "the header says " + t);
    await shot(lap, "laptop-" + t.toLowerCase());
  }
  await lap.locator('[aria-label="Settings"]:visible').first().click(); await lap.waitForTimeout(600);
  assert.strictEqual((await lapTitle(lap)).trim(), "Settings");
  assert.doesNotMatch(await lap.locator(".page").first().innerText(), /Vibration/, "a laptop can't vibrate");
  await shot(lap, "laptop-settings");
  await healthy(lap, "laptop");
  await lap.context().close();
});

await ok("a laptop: payments as a table, one open beside the list, the keys", async () => {
  const lap = await page({ viewport: { width: 1440, height: 900 } });
  await open(lap);
  await lap.keyboard.press("5"); await lap.waitForTimeout(600);
  assert.strictEqual((await lapTitle(lap)).trim(), "Activity", "5 opens Activity");
  const rows = lap.locator(".txt-row");
  assert.ok((await rows.count()) > 10, "the payments as a table");
  assert.match(await lap.locator(".txt-head").innerText(), /Payee[\s\S]*Category[\s\S]*Account[\s\S]*Amount/);
  const fchip = (t) => lap.locator(".wide-act .chip").filter({ hasText: new RegExp("^" + t + "$") });
  await fchip("Cards").click(); await fchip("Lotus Orbit").click(); await lap.waitForTimeout(300);
  assert.deepStrictEqual([...new Set(await lap.locator(".txt-row .c-acct").allInnerTexts())], ["Lotus Orbit"], "one card's payments");
  await shot(lap, "laptop-activity-card");
  await fchip("All").click(); await lap.waitForTimeout(300);
  await rows.nth(0).click(); await sheet(lap).waitFor();
  const first = await lap.locator(".sheet .tx-payee").innerText();
  await rows.nth(1).click(); await lap.waitForTimeout(400);
  assert.notStrictEqual(await lap.locator(".sheet .tx-payee").innerText(), first, "the next payment opens in the same panel, straight from the list");
  assert.strictEqual(await lap.locator(".txt-row.on").count(), 1, "the open one is lit");
  await shot(lap, "laptop-activity-panel");
  await lap.keyboard.press("2"); await lap.waitForTimeout(300);
  assert.strictEqual((await lapTitle(lap)).trim(), "Activity", "the page keys wait while a panel is open");
  await lap.keyboard.press("Escape"); await lap.waitForTimeout(350);
  assert.strictEqual(await sheet(lap).count(), 0, "Esc closes the panel");
  // what's in the list: a category narrows it
  const cat = (await lap.locator(".ls-cat .ls-n").first().innerText()).trim();
  await lap.locator(".ls-cat").first().click(); await lap.waitForTimeout(400);
  assert.match(await lap.locator(".active-f").innerText(), new RegExp(cat.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")), "filtered to " + cat);
  await lap.locator(".active-f .chip").first().click(); await lap.waitForTimeout(300);
  // N adds a payment; the header button does too; / searches
  await lap.keyboard.press("n"); await sheet(lap).waitFor();
  assert.match(await sheet(lap).innerText(), /Add a payment/, "N opens Add a payment");
  await shot(lap, "laptop-add");
  await lap.keyboard.press("Escape"); await lap.waitForTimeout(350);
  await lap.keyboard.press("2"); await lap.waitForTimeout(500);
  assert.strictEqual((await lapTitle(lap)).trim(), "Plan", "2 opens Plan");
  await lap.locator(".add-top").click(); await sheet(lap).waitFor();
  assert.match(await sheet(lap).innerText(), /Add a payment/);
  await lap.locator("nav.dock").getByLabel("Cards", { exact: true }).click(); await lap.waitForTimeout(500);
  assert.strictEqual(await sheet(lap).count(), 0, "going to another page closes the panel");
  await lap.keyboard.press("/"); await lap.waitForTimeout(500);
  assert.strictEqual((await lapTitle(lap)).trim(), "Activity", "/ opens Activity");
  assert.ok(await lap.evaluate(() => !!document.activeElement && !!document.activeElement.closest(".search")), "and puts you in the search");
  await lap.keyboard.type("Swiggy"); await lap.waitForTimeout(400);
  assert.strictEqual((await lapTitle(lap)).trim(), "Activity", "typing in the search is just typing");
  assert.ok((await rows.count()) >= 1 && (await rows.count()) < 40, "the search narrows the table");
  await lap.locator(".safe-mini").click(); await lap.waitForTimeout(500);
  assert.strictEqual((await lapTitle(lap)).trim(), "Today", "Safe to spend in the sidebar opens Today");
  await healthy(lap, "laptop keys");
  await lap.context().close();
});

await ok("a laptop in dark, and every laptop width without sideways scrolling", async () => {
  const dk = await page({ viewport: { width: 1440, height: 900 }, colorScheme: "dark" });
  await open(dk);
  await shot(dk, "laptop-dark-today");
  await dk.locator("nav.dock").getByLabel("Activity", { exact: true }).click(); await dk.waitForTimeout(600);
  await shot(dk, "laptop-dark-activity");
  await dk.locator("nav.dock").getByLabel("Cards", { exact: true }).click(); await dk.waitForTimeout(600);
  await shot(dk, "laptop-dark-cards");
  await healthy(dk, "laptop dark");
  await dk.context().close();
  for (const [w, h] of [[1024, 700], [1280, 800], [1920, 1080]]) {
    const lap = await page({ viewport: { width: w, height: h } });
    await open(lap);
    for (const t of TABS) {
      await lap.locator("nav.dock").getByLabel(t, { exact: true }).click(); await lap.waitForTimeout(450);
      const over = await lap.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      assert.ok(over <= 0, `${w} px wide: ${t} scrolls sideways by ${over} px`);
    }
    if (w === 1024) { await lap.locator("nav.dock").getByLabel("Today", { exact: true }).click(); await lap.waitForTimeout(500); await shot(lap, "laptop-1024-today"); }
    await healthy(lap, `laptop ${w}`);
    await lap.context().close();
  }
});

await healthy(phone, "the end");
await browser.close();
console.log("\nall " + n + " passed · pictures in " + OUT);
