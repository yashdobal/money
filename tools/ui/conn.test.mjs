// A signed-in website on a bad connection, with a pretend server: a dropped request is tried again without a word, a
// longer outage says so and mends itself, and a late hourly check asks for a new one. node tools/ui/conn.test.mjs
import { chromium } from "playwright";
import http from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { extname, join } from "node:path";
import assert from "node:assert/strict";
const dist = new URL("../../rust/dist/", import.meta.url).pathname;
const type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
const srv = http.createServer((q, r) => { let f = join(dist, new URL(q.url, "http://x").pathname); if (f.endsWith("/")) f += "index.html"; if (!existsSync(f)) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": type[extname(f)] ?? "application/octet-stream" }); r.end(readFileSync(f)); }).listen(0);
await new Promise((r) => srv.once("listening", r));
const demo = JSON.parse(readFileSync(join(dist, "demo.json"), "utf8"));
const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {});

/** Opens the site signed in; `plan(n, path)` says what the pretend server does with its n-th request. */
async function open({ plan = () => "ok", syncAgo = 5 }) {
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, serviceWorkers: "block" });
  const st = { n: 0, asked: 0, sync: Date.now() - syncAgo * 60000 };
  await ctx.addInitScript(() => localStorage.setItem("money-rs-session", JSON.stringify({ access_token: "t", refresh_token: "r", expires_at: Math.floor(Date.now() / 1000) + 3600, email: "a@example.com" })));
  await ctx.route(/supabase\.co/, async (route) => {
    const u = new URL(route.request().url()), path = u.pathname;
    const cors = { "access-control-allow-origin": "*", "access-control-allow-headers": "*", "access-control-allow-methods": "*" };
    if (route.request().method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
    const what = plan(++st.n, path);
    if (what === "drop") return route.abort("connectionreset");
    if (what === 503) return route.fulfill({ status: 503, headers: cors, json: { message: "busy" } });
    if (path.endsWith("/functions/v1/app")) { st.asked++; setTimeout(() => (st.sync = Date.now()), 2000); return route.fulfill({ headers: cors, json: { ok: true, requestedAt: Date.now() } }); }
    const t = path.split("/").pop();
    const rows = t === "ingest_log" ? [{ received_at: new Date(st.sync).toISOString() }] : (demo[t] ?? []);
    route.fulfill({ headers: cors, json: Number(u.searchParams.get("offset") ?? 0) > 0 ? [] : rows });
  });
  const page = await ctx.newPage();
  await page.goto(`http://localhost:${srv.address().port}/`);
  return { page, st, feed: () => page.locator(".feed span").first().innerText(), until: (re, ms = 25000) => page.waitForFunction((s) => new RegExp(s).test(document.querySelector(".feed span")?.textContent ?? ""), re.source, { timeout: ms }) };
}
async function t(name, f) { await f(); console.log("ok  ", name); }

await t("a dropped request and a busy server: tried again, and it loads", async () => {
  const a = await open({ plan: (n) => (n === 2 ? "drop" : n === 5 ? 503 : "ok") });
  await a.until(/Emails checked 5 min ago/); assert.equal(a.st.asked, 0); await a.page.close();
});
await t("a longer outage says it's trying again, then loads by itself", async () => {
  let down = true;
  const a = await open({ plan: () => (down ? "drop" : "ok") });
  await a.until(/Trying again/); down = false;
  await a.until(/Emails checked 5 min ago/); await a.page.close();
});
await t("the hourly check is late: the app asks for one itself, once", async () => {
  const a = await open({ syncAgo: 200 });
  await a.until(/Emails checked just now/); assert.equal(a.st.asked, 1); await a.page.close();
});
await t("the reload button asks for a check and shows the result", async () => {
  const a = await open({});
  await a.until(/Emails checked 5 min ago/);
  await a.page.getByLabel("Refresh").first().click();
  await a.until(/Checking Gmail/); await a.until(/Emails checked just now/); assert.equal(a.st.asked, 1);
});
await browser.close(); srv.close();
