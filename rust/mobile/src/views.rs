//! What each native screen shows, worked out by the engine and handed to the Android app as JSON. The app only lays
//! these out: every figure and every sentence comes from here, so the app and the website always agree.
use money_core::engine::{not_spending, parse_float, Attn, CalEv, DayGroup, Hero, HeroRow, Row, CATS, IN_PICK};
use money_core::fmt::{compact, group_in, nice, plural, round, take, ym_short};
use money_core::time::{self, Ms};
use money_core::Engine;
use serde_json::{json, Value};

/// ₹1,23,456 (Indian grouping, whole rupees).
pub fn rup(v: f64) -> String { format!("₹{}", group_in(round(v.abs()) as u64)) }
/// An amount with its sign: "plus" shows + for money in, otherwise only − for money out.
pub fn amt_s(n: f64, sign: &str) -> String {
    let v = n.abs();
    let s = match sign {
        "plus" => if n < 0.0 && v >= 0.5 { "−" } else if v >= 0.5 { "+" } else { "" },
        _ => if n < 0.0 && v >= 0.5 { "−" } else { "" },
    };
    format!("{}{}", s, rup(v))
}
pub fn amt(n: f64) -> String { amt_s(n, "") }
fn in_days(n: i32) -> String {
    match n { 0 => "today".into(), 1 => "tomorrow".into(), n if n < 0 => format!("{} ago", plural(-n as i64, "day")), n => format!("in {}", plural(n as i64, "day")) }
}
fn day_name(today: Ms, d: Ms) -> String {
    match time::days(today, d) { 0 => "Today".into(), 1 => "Tomorrow".into(), -1 => "Yesterday".into(), _ => time::fmt_d(d) }
}

fn hero_row(r: &HeroRow) -> Value {
    json!({ "title": r.title, "detail": r.detail, "amt": round(r.amt), "text": amt(r.amt), "tone": r.tone, "total": r.total })
}
fn attn(a: &Attn) -> Value {
    json!({ "tone": a.tone, "icon": a.icon, "title": a.title, "detail": a.detail, "amt": a.amt.map(amt), "go": a.go })
}
fn cal(g: &DayGroup, e: &CalEv) -> Value {
    let tone = if e.soft { "soft" } else if e.dot == "in" { "pos" } else if e.dot == "bill" && g.n <= 3 { "warn" } else { "" };
    json!({ "dot": e.dot, "title": e.title, "detail": e.detail, "soft": e.soft, "tone": tone, "card": e.card,
        "amt": e.amt.map(|a| if e.soft { amt(a.abs()) } else { amt_s(a, "plus") }) })
}

/// Every day of the balance graph: what's in the bank at the end of it, and what comes in and goes out. "now" is the
/// balance before any of it. The phone shows the day under your finger.
fn chart_days(e: &Engine, h: &Hero) -> (Value, Vec<Value>, Vec<Value>) {
    let Some(f) = &h.f else { return (Value::Null, vec![], vec![]) };
    let c = &h.chart;
    // a short name: "Phone EMI 3 of 3 (3,196.80 + 47.90 interest…" is "Phone EMI 3 of 3"
    let title = |x| { let t = e.ev_row(x).title; t.split(" (").next().unwrap_or(&t).to_string() };
    let (low, buf) = (amt(c.low.1), rup(c.buffer));
    let note = if c.low.1 < c.buffer { format!("Your balance falls to {} on {}, under the {} you keep.", low, time::fmt(c.low.0), buf) }
        else if c.buffer >= 1.0 { format!("It never falls below {}, on {}. That's {} more than the {} you always keep.", low, time::fmt(c.low.0), rup(c.low.1 - c.buffer), buf) }
        else { format!("It never falls below {}, on {}.", low, time::fmt(c.low.0)) };
    let now = json!({ "name": "In the bank now", "v": round(f.b.bal), "text": amt(f.b.bal), "note": note, "items": [] });
    let (mut days, mut paydays) = (vec![], vec![]);
    for i in 0..time::days(c.from, c.to) {
        let d = time::add_days(c.from, i);
        let bal = f.segs.iter().filter(|g| g.d <= d).last().map(|g| g.bal).unwrap_or(f.b.bal);
        let mut evs: Vec<_> = f.ev.iter().filter(|x| x.d == d).collect();
        evs.sort_by(|a, b| b.amt.abs().partial_cmp(&a.amt.abs()).unwrap());
        let payday = i > 0 && evs.iter().any(|x| x.kind == "salary");
        if payday { paydays.push(json!([i, time::fmt(d)])); }
        let name = if i == 0 { if evs.is_empty() { "Today".to_string() } else { "Today, after what's due".into() } } else { format!("{}{}", time::fmt_d(d), if payday { " · payday" } else { "" }) };
        // a quiet day says what's next
        let next = f.ev.iter().filter(|x| x.d > d).min_by_key(|x| x.d).map(|x| {
            let big = f.ev.iter().filter(|y| y.d == x.d).max_by(|a, b| a.amt.abs().partial_cmp(&b.amt.abs()).unwrap()).unwrap();
            format!(" Next: {}, {}.", title(big), time::fmt_d(x.d))
        }).unwrap_or_default();
        days.push(json!({ "name": name, "v": round(bal), "text": amt(bal), "note": if evs.is_empty() { format!("Nothing comes in or goes out.{}", next) } else { String::new() },
            "items": evs.iter().map(|x| json!({ "title": title(x), "text": amt_s(x.amt, "plus"), "in": x.amt > 0.0, "card": x.card })).collect::<Vec<_>>() }));
    }
    (now, days, paydays)
}

/// The Safe to spend card: the figure, the line under it, the chart and the tiles.
fn hero(e: &Engine, h: &Hero) -> Value {
    let c = &h.chart;
    let start = h.f.as_ref().map(|f| f.b.bal).unwrap_or(0.0);
    let (now, chart_days, pay_at) = chart_days(e, h);
    let mut tiles = vec![
        json!({ "label": "A day", "value": amt(h.tiles.rest.per_day), "sub": format!("for {}", plural(h.tiles.rest.days as i64, "day")) }),
        json!({ "label": "Next month", "value": amt(h.tiles.next.total), "sub": format!("{} a day", amt(h.tiles.next.per_day)) }),
    ];
    if let Some(u) = &h.tiles.usual { tiles.push(json!({ "label": "Usual month", "value": amt(u.total), "sub": format!("{} a day", amt(u.per_day)) })); }
    let waiting = if !e.data_in { "Loading your figures…".to_string() }
        else if h.state == "noinc" { "Set your monthly take-home pay to see what's safe to spend.".to_string() }
        else { format!("Enter what your {} app shows once. After that, alerts keep it up to date.", e.bank_names()) };
    json!({
        "state": h.state, "ok": h.state == "ok",
        "value": round(h.tiles.rest.total), "text": amt(h.tiles.rest.total),
        "line": if h.state == "ok" { h.line.clone() } else { waiting }, "tone": h.tone,
        "explain": h.explain, "rows": h.rows.iter().map(hero_row).collect::<Vec<_>>(), "fixes": h.fixes.iter().map(hero_row).collect::<Vec<_>>(),
        "tiles": if h.state == "ok" { tiles } else { vec![] },
        "chart": if c.pts.is_empty() || h.state != "ok" { Value::Null } else { json!({
            "from": c.from, "to": c.to, "start": round(start), "buffer": round(c.buffer),
            "pts": c.pts.iter().map(|p| json!([p.0, round(p.1)])).collect::<Vec<_>>(),
            "low": [c.low.0, round(c.low.1)], "lowText": amt(c.low.1), "lowDay": time::fmt(c.low.0),
            "paydays": c.paydays, "now": now, "days": chart_days, "payAt": pay_at, "lowAt": time::days(c.from, c.low.0),
            "end": time::fmt(time::add_days(c.to, -1)) }) },
    })
}

/// Today: Safe to spend, what needs you, where you stand, spent today and what's coming up.
pub fn today(e: &mut Engine) -> Value {
    e.resolve_payments();
    let cards = e.all_cards();
    let h = e.hero_model(&cards);
    let net = e.net_model(&cards);
    let att = e.attention(&cards, &h, net.as_ref());
    let td = e.today();
    let tx: Vec<_> = e.tx_for(Some(&time::ym_of(td)), false).into_iter().filter(|x| x.t.day == time::date(td)).collect();
    let spent = e.spend_of(&tx).spend;
    let n_today = tx.iter().filter(|x| x.t.out() && x.t.counted).count();
    let days = e.coming_up(&cards, h.f.as_ref());
    json!({
        "date": time::fmt_long(td),
        "hero": hero(e, &h),
        "attention": att.iter().map(attn).collect::<Vec<_>>(),
        "stand": match &net {
            Some(n) => json!({ "value": amt(n.now), "tone": if n.now < 0.0 { "alert" } else { "" }, "sub": "after every card" }),
            None => json!({ "value": "—", "tone": "", "sub": "set your bank balance" }),
        },
        "spent": { "value": amt(spent), "sub": if n_today > 0 { plural(n_today as i64, "payment") } else { "nothing yet".to_string() } },
        "bank": bank_panel(e),
        "comingUp": days.iter().map(|g| json!({
            "left": day_name(td, g.d), "right": if g.n == 0 { time::fmt(g.d) } else { in_days(g.n) },
            "items": g.items.iter().map(|x| cal(g, x)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    })
}

/// Today's bank panel: the total in your bank accounts and each bank with when it was last checked; it opens "Your
/// bank balances". Empty when no bank is set up.
fn bank_panel(e: &Engine) -> Value {
    if e.banks.is_empty() { return json!(null); }
    let checks = e.balance_checks();
    let total = e.bank_balance().map(|b| b.bal);
    json!({
        "total": total.map(amt).unwrap_or_else(|| "—".to_string()),
        "rows": checks.iter().map(|c| {
            let a = e.account_balance(&c.key);
            let days = if a.since != 0.0 { ((e.now() as f64 - a.since) / 86_400_000.0).floor() as i64 } else { 0 };
            let detail = if !c.set { "not set · counts as ₹0".to_string() }
                else if c.checked_today { "checked today".to_string() }
                else if a.since == 0.0 { "from your alerts".to_string() }
                else { format!("checked {} ago{}", plural(days.max(1), "day"), if a.n == 0 { " · no alerts since" } else { "" }) };
            json!({ "key": c.key, "name": c.name, "value": c.now, "detail": detail,
                "tone": if !c.warn.is_empty() || days >= 30 { "warn" } else { "" } })
        }).collect::<Vec<_>>(),
    })
}

/// A screen by name ("today", "widget"), as JSON.
/* ---------------- Spending ---------------- */

/// The ring's pieces: what the categories add up to, six pieces at most (the smallest go together as "Other").
fn ring(cats: &[(String, f64)]) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = cats.iter().filter(|c| c.1 > 0.0).cloned().collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    if v.len() > 6 {
        let rest: f64 = v[5..].iter().map(|x| x.1).sum();
        let other_in_rest = v[5..].iter().any(|x| x.0 == "Other");
        v.truncate(5);
        match v.iter_mut().find(|x| x.0 == "Other") { Some(o) if !other_in_rest => o.1 += rest, _ => v.push(("Other".into(), rest)) }
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    }
    v
}
fn pay_row(e: &Engine, x: &Row) -> Value {
    json!({ "id": x.t.id, "title": nice(&x.t.desc).0, "detail": format!("{} · {}", time::fmt(x.t.ts), e.acct_name(&x.t.account)), "text": amt(x.t.amt) })
}
fn month_label(ym: &str, yr: &str) -> String {
    if ym.get(0..4) == Some(yr) { ym_short(ym) } else { format!("{} {}", ym_short(ym), ym.get(2..4).unwrap_or("")) }
}

/// Spending for a month ("" or a month that isn't there = the latest): the months to pick from, the ring and its total,
/// the month in three figures, the categories (each with its payments), where it went, and six months as bars.
pub fn spend(e: &mut Engine, want: &str) -> Value {
    e.resolve_payments();
    let months = e.months();
    let ym = if months.iter().any(|m| m == want) { want.to_string() } else { months.first().cloned().unwrap_or_else(|| time::ym_of(e.now())) };
    let s = e.spend_model(&ym);
    let yr = time::year(e.now()).to_string();
    let name = time::ym_name(&ym).split(' ').next().unwrap_or("").to_string();
    let prev = time::ym_name(&s.prev_ym).split(' ').next().unwrap_or("").to_string();
    let pieces = ring(&s.cats.iter().map(|c| (c.name.clone(), c.amt)).collect::<Vec<_>>());
    let tot = pieces.iter().map(|p| p.1).sum::<f64>().max(1.0);
    let max_cat = s.cats.first().map(|c| c.amt).unwrap_or(1.0).max(1.0);
    // limits are for the month you're in
    let limits = if s.is_cur { e.limit_rows(&ym) } else { vec![] };
    let counted: Vec<&Row> = s.tx.iter().filter(|x| x.t.out() && x.t.counted).collect();
    let cats: Vec<Value> = s.cats.iter().map(|c| {
        let mut items: Vec<&&Row> = counted.iter().filter(|x| x.t.cat == c.name).collect();
        items.sort_by(|a, b| b.t.amt.partial_cmp(&a.t.amt).unwrap_or(std::cmp::Ordering::Equal));
        let n = items.len();
        json!({ "name": c.name, "text": amt(c.amt), "pct": format!("{}%", round(c.pct) as i64), "bar": c.amt / max_cat, "limit": limits.iter().find(|l| l.cat == c.name).map(|l| json!({ "text": l.words(), "tone": l.tone(), "share": (l.pct() / 100.0).min(1.0) })),
            "n": plural(n as i64, "payment"), "items": items.iter().take(5).map(|x| pay_row(e, x)).collect::<Vec<_>>(),
            "more": if n > 5 { format!("{} more", n - 5) } else { String::new() } })
    }).collect();
    let mut back = vec![];
    if s.card_refunds >= 0.5 { back.push(json!({ "icon": "Refunds", "title": "Refunds back to cards", "detail": "taken off the total", "text": amt(-s.card_refunds) })); }
    if s.paybacks >= 0.5 { back.push(json!({ "icon": "Paid back", "title": "Paid back by friends", "detail": "taken off the total", "text": amt(-s.paybacks) })); }
    // the six months: the latest six with the month you picked lit; only a month older than those moves the window
    let (win, win_avg) = {
        let latest = months.first().cloned().unwrap_or_else(|| ym.clone());
        let base = if latest != ym { e.spend_model(&latest) } else { s.clone() };
        if base.six.iter().any(|x| x.ym == ym) { (base.six.iter().cloned().map(|mut x| { x.cur = x.ym == ym; x }).collect::<Vec<_>>(), base.avg) } else { (s.six.clone(), s.avg) }
    };
    let vs = s.vs.map(|v| json!({ "pct": format!("{}%", round(v.abs()) as i64), "up": v > 0.5, "down": v < -0.5 }));
    json!({
        "ym": ym, "name": name, "empty": s.cats.is_empty(),
        "months": months.iter().take(12).map(|k| json!({ "ym": k, "label": month_label(k, &yr) })).collect::<Vec<_>>(),
        "total": round(s.spend), "totalText": amt(s.spend),
        "ring": pieces.iter().map(|p| json!({ "name": p.0, "share": p.1 / tot, "short": short_cat(&p.0) })).collect::<Vec<_>>(),
        "perDay": { "text": amt(s.per_day), "sub": if s.is_cur { format!("over {}", plural(s.up_to as i64, "day")) } else { format!("in {}", name) } },
        "biggest": s.biggest.as_ref().map(|b| json!({ "id": b.t.id, "text": amt(b.t.amt), "sub": nice(&b.t.desc).0 })),
        "vs": { "label": format!("vs {}", take(&prev, 3)), "pill": vs, "sub": if s.is_cur { format!("by the {}", time::ordinal(s.up_to)) } else { "whole month".to_string() } },
        "cats": cats, "back": back, "canLimit": s.is_cur, "limits": limits.len(),
        "payees": s.payees.iter().map(|p| json!({ "name": nice(&p.name).0, "cat": p.cat, "detail": format!("{} · {}", plural(p.n as i64, "payment"), p.cat), "text": amt(p.amt) })).collect::<Vec<_>>(),
        "six": { "bars": win.iter().map(|b| json!({ "ym": b.ym, "label": ym_short(&b.ym), "amt": round(b.amt), "text": compact(b.amt), "cur": b.cur })).collect::<Vec<_>>(),
                 "avg": win_avg.map(round), "avgText": win_avg.map(amt) },
    })
}
/// A category's name short enough for a label on the ring.
fn short_cat(c: &str) -> String {
    match c { "Food & dining" => "Food", "Bills & subscriptions" => "Bills", "Transfers to people" => "People", "Cash & transfers" => "Cash",
        "Moved to goals" => "Goals", "Planned payment" => "Planned", "UPI — payee unknown" => "UPI", c => c }.to_string()
}

/* ---------------- Add a payment ---------------- */

/// The kinds of money in on a card.
pub const CARD_IN: [(&str, &str); 3] = [("Card payment", "Bill payment"), ("Refunds", "Refund"), ("Other income", "Cashback or other")];

/// The add sheet's choices: categories, what you paid with or got money into, the kinds of money in, and the days.
pub fn add_form(e: &mut Engine) -> Value {
    let t = e.today();
    let banks: Vec<Value> = e.banks.iter().map(|b| json!({ "key": b.key, "label": format!("{} (UPI)", b.name), "full": b.full })).collect();
    let cards: Vec<Value> = e.open_groups(None).into_iter().map(|k| json!({ "key": k, "label": e.card_short(&k) })).collect();
    let pair = |v: &[(&str, &str)]| v.iter().map(|(k, l)| json!({ "key": k, "label": l })).collect::<Vec<_>>();
    json!({
        "today": time::iso(t), "yesterday": time::iso(time::add_days(t, -1)), "todayMs": t,
        "cats": CATS.iter().filter(|c| !not_spending(c) && !c.contains("unknown")).collect::<Vec<_>>(),
        "banks": banks, "cards": cards, "inPick": pair(&IN_PICK), "cardIn": pair(&CARD_IN),
    })
}

/// Adds a payment (the website's add sheet, rust/app/src/txsheets.rs AddSheet). `a`: {dir: "out" | "in", amount, desc,
/// cat, acct (paid with), into (received in), kind (what money in is), date (yyyy-mm-dd)}. {toast} or {error, field}.
pub fn add(e: &mut Engine, a: &Value) -> Value {
    let g = |k: &str| a.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let (value, kind, into, d) = (g("amount"), g("kind"), g("into"), g("date"));
    let v = parse_float(&value);
    if !(v > 0.0) { return json!({ "error": "Enter the amount", "field": "amount" }); }
    let inn = g("dir") == "in";
    let on_card = e.groups.contains_key(&into);
    // a payment towards a card's bill is a payment to that card, not money in to spend
    if inn && on_card && kind == "Card payment" {
        let owed = |e: &Engine| e.all_cards().into_iter().find(|x| x.key == into).map(|x| x.billed_left).unwrap_or(0.0);
        let was = owed(e) >= 0.5;
        let msg = e.add_payment(&into, &d, &value);
        if !msg.is_empty() { return json!({ "error": msg, "field": "" }); }
        let cn = e.card_short(&into);
        let cleared = was && owed(e) < 0.5;
        return json!({ "toast": if cleared { format!("{} bill paid in full", cn) } else { format!("{} payment to {} recorded", rup(v), cn) } });
    }
    let pick = if on_card { &CARD_IN[..] } else { &IN_PICK[..] };
    let words = { let w = g("desc").trim().to_string(); if !w.is_empty() || !inn { w } else {
        pick.iter().find(|q| q.0 == kind).map(|q| if q.0 == "Other income" && on_card { "Cashback" } else { q.1 }).unwrap_or("Money in").to_string() } };
    if words.is_empty() { return json!({ "error": "Say what it was for", "field": "desc" }); }
    let msg = if inn { e.add_manual(&words, &value, &kind, &d, &into, "in") } else { e.add_manual(&words, &value, &g("cat"), &d, &g("acct"), "") };
    if !msg.is_empty() { return json!({ "error": msg, "field": "" }); }
    json!({ "toast": if inn { format!("Added {} in", rup(v)) } else { format!("Added {}", rup(v)) } })
}

fn key(args: &Value) -> String { args.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string() }

pub fn screen(e: &mut Engine, name: &str, args: &Value) -> Value {
    match name {
        "today" => today(e),
        "spend" => spend(e, args.get("ym").and_then(|v| v.as_str()).unwrap_or("")),
        "addForm" => add_form(e),
        "limits" => json!({ "about": money_core::engine::ABOUT_LIMITS, "rows": e.limit_choices().iter().map(|c| json!({ "cat": c.cat, "detail": c.words(),
            "limit": c.limit.map(|l| format!("{}", round(l) as i64)).unwrap_or_default(), "hint": c.usual.filter(|u| *u >= 1.0).map(|u| group_in(round(u) as u64)).unwrap_or_default() })).collect::<Vec<_>>() }),
        "cards" => crate::cards::cards(e),
        "card" => crate::cards::card(e, &key(args)),
        "payments" => crate::cards::payments(e, &key(args)),
        "cardForms" => crate::cards::card_forms(e, &key(args)),
        "plan" => crate::plan::plan(e, args),
        "sub" => crate::plan::sub(e, &key(args)),
        "subForm" => crate::plan::sub_form(e, &key(args)),
        "goalMove" => crate::plan::goal_move(e, &key(args)),
        "goalMonth" => crate::plan::goal_month(e, &key(args)),
        "activity" => crate::pages::activity(e, args),
        "rewards" => crate::pages::rewards(e),
        "rewSearch" => crate::pages::rew_search(e, args),
        "rewCard" => crate::pages::rew_card(e, &key(args)),
        "pts" => crate::pages::pts(e, &key(args)),
        "trips" => crate::pages::trips(e),
        "tripCard" => crate::pages::trip_card(e, &key(args)),
        "tripWay" => crate::pages::trip_way(e, &key(args)),
        "places" => crate::pages::places(args.get("q").and_then(|v| v.as_str()).unwrap_or("")),
        "tripForms" => crate::pages::trip_forms(e),
        "settings" => crate::pages::settings(e),
        "rules" => crate::pages::rules(e),
        "balances" => crate::pages::balances(e),
        "csv" => crate::pages::csv(e),
        "tx" => crate::forms::tx(e, &key(args)),
        "addCardForm" => crate::forms::add_card_form(),
        "editCard" => crate::forms::edit_card(e, &key(args)),
        "nextBill" => crate::forms::next_bill_text(e, args),
        "salary" => crate::forms::salary(e),
        "setup" => crate::forms::setup(e, args),
        "net" => crate::forms::net(e),
        "bank" => crate::forms::bank(e),
        "widget" => e.widget_model(),
        "digest" => e.digest_model(),
        _ => json!({ "error": format!("no screen called {}", name) }),
    }
}
