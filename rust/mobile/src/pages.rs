//! Activity, Rewards, Trips and Settings for the phone: the website's pages (rust/app/src/activity.rs, rewards.rs,
//! trips.rs, settings.rs) worked out as JSON, with the same words and figures. The phone lays them out.
use money_core::engine::{find_places, km, lead_words, no_award_words, place_ideas, place_note, price_links, worth_words, BookWay, Place, ABOUT_BOOK, ABOUT_CODES};
use money_core::engine::rulebook::{rulebook, RewCard};
use money_core::engine::{add_months, month_name, parse_float, rew_parse, rew_rate_text, Engine, Row as Tx, Spend, TripModel, TripRow, Way, Worth};
use money_core::fmt::{exact_s, locale_in, money, nice, plural, round, ym_short};
use money_core::time::{self, Ms};
use serde_json::{json, Value};

use crate::views::{amt, amt_s};

fn s(a: &Value, k: &str) -> String { a.get(k).map(|v| match v { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() }).unwrap_or_default() }
fn cap(t: &str) -> String { let mut c = t.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }
fn day_name(today: Ms, d: Ms) -> String {
    match time::days(today, d) { 0 => "Today".into(), 1 => "Tomorrow".into(), -1 => "Yesterday".into(), _ => time::fmt_d(d) }
}
fn opt(v: &str, l: &str) -> Value { json!({ "value": v, "label": l }) }
fn kv(k: impl Into<String>, v: impl Into<String>, d: impl Into<String>) -> Value { json!({ "k": k.into(), "v": v.into(), "d": d.into() }) }

/* ================= Activity ================= */

const FILTERS: [(&str, &str); 6] = [("all", "All"), ("out", "Money out"), ("in", "Money in"), ("cards", "Cards"), ("bank", "Bank"), ("edited", "Edited by you")];

/// The transactions for these filters and this search (the website's tx_matches).
fn tx_matches(e: &Engine, a: &Value) -> Vec<Tx> {
    let f = s(a, "f"); let f = if f.is_empty() { "all".to_string() } else { f };
    let (cat, card, acct, m, d) = (s(a, "cat"), s(a, "card"), s(a, "acct"), s(a, "m"), s(a, "d"));
    let q = s(a, "q").trim().to_lowercase();
    let num: String = q.chars().filter(|c| !matches!(c, '₹' | ',') && !c.is_whitespace()).collect();
    let num_ok = !num.is_empty() && { let mut it = num.splitn(2, '.'); let a = it.next().unwrap(); let b = it.next(); !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.map(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit())).unwrap_or(true) };
    let dd = if d.is_empty() { None } else { time::parse_iso(&d) };
    e.all_tx().into_iter().filter(|x| {
        let t = &x.t;
        match f.as_str() {
            "out" if t.dir != "out" => return false,
            "in" if t.dir != "in" => return false,
            "cards" if t.kind != "card" => return false,
            "bank" if t.kind != "bank" || x.man => return false,
            "edited" if !(x.man || x.noted || x.ruled || x.reversed || x.refunded.is_some() || t.refund_of.is_some()) => return false,
            _ => {}
        }
        if !cat.is_empty() && t.cat != cat { return false; }
        if !card.is_empty() && x.card.as_deref() != Some(card.as_str()) { return false; }
        if !acct.is_empty() && t.account != acct { return false; }
        if !m.is_empty() && t.ym != m { return false; }
        if let Some(d) = dd { if !(t.ym == time::ym_of(d) && t.day == time::date(d)) { return false; } }
        if !q.is_empty() {
            let hay = format!("{} {} {} {}", t.desc, t.cat, x.note.clone().unwrap_or_default(), t.account).to_lowercase();
            let amt_hit = num_ok && (format!("{}", round(t.amt) as i64).contains(&num) || format!("{:.2}", t.amt).contains(&num));
            if !hay.contains(&q) && !amt_hit { return false; }
        }
        true
    }).collect()
}
fn acct_short(e: &Engine, x: &Tx) -> String {
    if let Some(c) = &x.card { return e.card_short(c); }
    e.bank_of(&x.t.account).map(|b| b.name.clone()).unwrap_or_else(|| x.t.account.clone())
}
fn flags(e: &Engine, x: &Tx, extra: String) -> (Option<String>, Vec<String>) {
    let paid = if x.t.cat == "Card payment" {
        Some(match (&x.pay_other, &x.pay_card) {
            (Some(o), _) => if o.is_empty() { "a card not in Money".to_string() } else { format!("card ·{} (not tracked)", o) },
            (None, Some(c)) => format!("paid {}{}", e.card_short(c), if x.pay_confirmed { ", confirmed" } else { "" }),
            _ => "which card?".into(),
        })
    } else { None };
    let mut bits = vec![];
    if x.t.sms { bits.push("from SMS".into()); }
    if x.reversed { bits.push("reversed, not counted".into()); }
    else if let Some(r) = &x.refunded { bits.push(format!("refunded {}", time::parse_iso(r).map(time::fmt).unwrap_or_default())); }
    else if x.t.refund_of.is_some() { bits.push("refund you marked".into()); }
    else if x.for_other { bits.push("for someone else".into()); }
    else if x.paid_back { bits.push("comes off spending".into()); }
    else if !x.t.counted && x.t.dir == "out" { bits.push("not counted".into()); }
    if !extra.is_empty() { bits.push(extra); }
    if let Some(n) = &x.note { bits.push(format!("“{}”", n)); }
    (paid, bits)
}
/// One transaction as a row (also used by the Rewards card sheet's spends).
pub fn tx_row(e: &Engine, x: &Tx) -> Value {
    let (title, extra) = nice(&x.t.desc);
    let (paid, more) = flags(e, x, extra);
    let mut bits = vec![acct_short(e, x)];
    bits.push(paid.unwrap_or_else(|| x.t.cat.clone()));
    bits.extend(more);
    let inn = x.t.dir == "in";
    json!({
        "id": x.t.id, "sms": x.t.sms, "title": title, "detail": bits.join(" · "), "text": amt_s(x.t.amt, if inn { "plus" } else { "" }),
        "tone": if inn { "pos" } else { "" }, "clock": if x.untimed { String::new() } else { Engine::clock_of(x.t.ts) },
        "uncounted": !(x.t.counted || inn), "cat": if inn && x.t.cat == "Money in" { "Money in".to_string() } else { x.t.cat.clone() },
    })
}

/// Activity: the filters, what's narrowing the list, and the transactions a day at a time (`limit` of them).
pub fn activity(e: &Engine, a: &Value) -> Value {
    let list = tx_matches(e, a);
    let n = list.len();
    let limit = a.get("limit").and_then(|v| v.as_u64()).unwrap_or(60) as usize;
    let today = e.today();
    let mut days: Vec<Value> = vec![];
    let mut i = 0;
    while i < n.min(limit) {
        let x = &list[i];
        let (ym, day) = (x.t.ym.clone(), x.t.day);
        let same: Vec<Tx> = list.iter().filter(|t| t.t.ym == ym && t.t.day == day).cloned().collect();
        let shown: Vec<Value> = list[i..n.min(limit)].iter().take_while(|t| t.t.ym == ym && t.t.day == day).map(|t| tx_row(e, t)).collect();
        i += shown.len();
        let d = { let (y, m) = time::ym_parts(&ym); time::local(y, m - 1, day) };
        let total = e.spend_of(&same).spend;
        days.push(json!({
            "key": format!("{}-{}", ym, day),
            "head": format!("{}{}", day_name(today, d), if time::days(d, today).abs() > 1 { String::new() } else { format!(" · {}", time::fmt(d)) }),
            "right": if total >= 0.5 { format!("{} spent", amt(total)) } else { String::new() },
            "rows": shown,
        }));
    }
    let mut active: Vec<Value> = vec![];
    let (cat, card, acct, m, d) = (s(a, "cat"), s(a, "card"), s(a, "acct"), s(a, "m"), s(a, "d"));
    if !cat.is_empty() { active.push(json!({ "k": "cat", "label": cat })); }
    // under Cards, a second line of chips: your cards. The one picked is lit there, so it isn't an active chip as well
    let cards = if s(a, "f") == "cards" { e.activity_cards() } else { vec![] };
    if !card.is_empty() && !cards.iter().any(|c| c.0 == card) { active.push(json!({ "k": "card", "label": e.card_short(&card) })); }
    if !acct.is_empty() { active.push(json!({ "k": "acct", "label": acct })); }
    if !m.is_empty() { active.push(json!({ "k": "m", "label": time::ym_name(&m) })); }
    if !d.is_empty() { active.push(json!({ "k": "d", "label": time::parse_iso(&d).map(|d| day_name(today, d)).unwrap_or_default() })); }
    let more = n.saturating_sub(limit);
    json!({
        "filters": FILTERS.iter().map(|(v, l)| opt(v, l)).collect::<Vec<_>>(),
        "cards": if cards.is_empty() { vec![] } else { std::iter::once(opt("", "All cards")).chain(cards.iter().map(|(g, n)| opt(g, n))).collect() },
        "active": active, "n": n, "days": days,
        "more": if more > 0 { Value::from(format!("Show {} more of {}", more.min(120), n)) } else { Value::Null },
        "empty": if e.data_in { "Nothing matches." } else { "Loading…" },
    })
}

/* ================= Rewards ================= */

fn rs(v: f64) -> String { if v > 0.0 && v < 10.0 { format!("₹{}", locale_in(round(v * 10.0) / 10.0)) } else { format!("₹{}", locale_in(round(v))) } }
fn pct(v: f64, amt: f64) -> String { if amt > 0.0 { format!("{}%", locale_in(round(v / amt * 1000.0) / 10.0)) } else { String::new() } }
fn pts_of(n: f64) -> String { locale_in(round(n)) }
fn earn_text(card: &RewCard, n: f64) -> String { match card.unit.as_str() { "points" => format!("{} pts", pts_of(n)), "cashback" => rs(n), u => format!("{} {}", pts_of(n), u) } }
fn partner_name(p: &str) -> &str { match p { "ai" => "Air India", "kf" => "KrisFlyer", "accor" => "Accor", p => p } }
fn partner_long(p: &str) -> &str { match p { "ai" => "Air India Maharaja Club", "kf" => "Singapore Airlines KrisFlyer", "accor" => "Accor Live Limitless", p => p } }
fn worth_sub(card: &RewCard, w: &Worth) -> String {
    if card.unit == "cashback" { return String::new(); }
    format!("≈ {}{}", rs(w.best), match &w.partner { Some(p) if w.miles > w.cash => format!(" as {} points", partner_name(p)), _ => String::new() })
}
const PORTALS: [(&str, &str); 4] = [("smartbuy", "HDFC SmartBuy"), ("traveledge", "Axis Travel EDGE"), ("hsbcapp", "HSBC Travel with Points"), ("amazonpay", "Amazon Pay")];
fn place_name(id: &str) -> String {
    PORTALS.iter().find(|p| p.0 == id).map(|p| p.1.to_string()).or_else(|| rulebook().shop(id).map(|s| s.name.clone())).unwrap_or_else(|| id.to_string())
}
fn not_text(not: &[String]) -> Option<String> {
    if not.is_empty() { return None; }
    let all = ["smartbuy", "traveledge", "hsbcapp", "makemytrip", "cleartrip", "goibibo"].iter().all(|id| not.iter().any(|x| x == id));
    if all { return Some("booked direct (no portal or travel site)".into()); }
    Some(format!("not on {}", not.iter().map(|x| place_name(x)).collect::<Vec<_>>().join(" or ")))
}
fn shop_name(id: &Option<String>) -> String { id.as_deref().and_then(|i| rulebook().shop(i)).map(|s| s.name.clone()).unwrap_or_default() }
fn unit_of(card: &RewCard) -> String { if card.unit == "points" { "points".into() } else { card.unit.clone() } }
fn way_text(w: Option<&Way>) -> String {
    let Some(w) = w else { return String::new() };
    if w.route == "card" {
        let wh = if w.at.is_some() { format!("Pay at {} with this card", shop_name(&w.at)) } else { "Pay with this card".into() };
        return if !w.label.is_empty() && w.label != "On the card" { format!("{} · {}", wh, w.label) } else { wh };
    }
    format!("{}{}", w.how, if w.at.is_some() && !w.route.contains("voucher") && w.route != "amazonpay" { format!(" ({})", shop_name(&w.at)) } else { String::new() })
}
fn cap_short(n: &str) -> String { if n.chars().count() > 26 { format!("{}…", money_core::fmt::take(n, 24).trim()) } else { n.to_string() } }

/// Rewards: this month's earnings, points and miles, what was left on the table, your next card, milestones and how
/// it counts. The search is its own screen (rewSearch).
pub fn rewards(e: &Engine) -> Value {
    let m = e.rewards_model();
    let month_name_now = time::MONFULL[time::month(e.now()) as usize];
    // this month
    let rows: Vec<_> = m.month.iter().filter(|h| h.card.is_some()).collect();
    let unknown: Vec<String> = m.month.iter().filter(|h| h.card.is_none()).map(|h| h.short.clone()).collect();
    let total: f64 = rows.iter().map(|h| h.worth.as_ref().map(|w| w.best).unwrap_or(0.0)).sum();
    let spends: usize = rows.iter().map(|h| h.n).sum();
    let month = if rows.is_empty() { Value::Null } else { json!({
        "title": format!("Earned this month · {}", month_name_now),
        "note": if spends > 0 { format!("From {} the app has seen, worth about {} in all. Tap a card to see every spend and how it earned.", plural(spends as i64, "card spend"), rs(total)) } else { "No card spending yet this month.".into() },
        "rows": rows.iter().map(|h| { let card = h.card.unwrap();
            json!({ "g": h.g, "title": h.short,
                "detail": format!("{}{}", if h.n > 0 { format!("{} · {}", plural(h.n as i64, "spend"), rs(h.spent)) } else { "nothing yet".into() },
                    h.full.as_ref().map(|f| format!(" · {} cap {}% used", cap_short(&f.name), round(f.used / f.max * 100.0) as i64)).unwrap_or_default()),
                "text": earn_text(card, h.pts), "sub": if card.unit == "cashback" { "cashback".to_string() } else { worth_sub(card, h.worth.as_ref().unwrap()) }, "soft": h.n == 0 }) }).collect::<Vec<_>>(),
        "unknown": if unknown.is_empty() { Value::Null } else { Value::from(format!("Not worked out (their rules aren't in the app yet): {}.", unknown.join(", "))) },
    }) };
    // points and miles
    let w = e.wallet_model();
    let wallet = if w.cards.is_empty() && w.cashback.is_empty() { Value::Null } else { json!({
        "worth": if w.cards.is_empty() { Value::Null } else { Value::from(rs(w.worth)) },
        "rows": w.cards.iter().map(|c| json!({ "g": c.g, "title": c.short,
            "detail": match c.set { Some((_, at)) => format!("{} · balance from {}", c.unit, time::fmt(at)),
                None => match c.from { Some(f) => format!("{} since {} · add your balance", c.unit, time::fmt(f)), None => format!("{} · add your balance", c.unit) } },
            "text": pts_of(c.total), "sub": worth_sub(c.card, &c.worth) })).collect::<Vec<_>>(),
        "cash": if w.cashback.is_empty() { Value::Null } else { Value::from(format!("Cashback pays out on its own: {} this year on {}.", rs(w.cash_total), w.cashback.iter().map(|c| c.0.clone()).collect::<Vec<_>>().join(" and "))) },
    }) };
    // left on the table
    let x = &m.missed;
    let missed = if x.n == 0 || x.cards == 0 { Value::Null } else { json!({
        "head": if x.gap >= 1.0 { format!("{} more was possible", rs(x.gap)) } else { "You used your best card every time".into() },
        "line": if x.gap >= 1.0 { "with the cards you already have, paying the way shown below.".to_string() } else { format!("on all {} this month.", plural(x.n as i64, "spend")) },
        "share": if x.could > 0.0 { (x.got / x.could).min(1.0) } else { 1.0 }, "gap": x.gap >= 1.0,
        "got": format!("You earned {}", rs(x.got)), "could": format!("Best possible {}", rs(x.could)),
        "tips": x.tips.iter().map(|t| {
            let got = t.from.iter().map(|f| match f.card { Some(c) => format!("{} on {}", earn_text(c, f.pts), f.short), None => "nothing (paid by bank or UPI)".into() }).collect::<Vec<_>>().join(", ");
            json!({ "title": format!("{}, use {}", if t.kind == "other" { "For other spends".to_string() } else { format!("For {}", t.kind_name.to_lowercase()) }, t.short),
                "detail": format!("It would have earned {} on {} ({}). You got {}.", earn_text(t.card, t.best_pts), plural(t.n as i64, "spend"), rs(t.amt), got),
                "text": format!("+{}", rs(t.gap)) })
        }).collect::<Vec<_>>(),
    }) };
    // your next card
    let nx = &m.next;
    let basis = if nx.basis == "months" { format!("your last {}", plural(nx.n as i64, "full month")) } else { "this month so far".into() };
    let next = json!({
        "note": format!("What each card open to you would earn in a year on {} of spending, counting only the spends where it beats your cards. The ₹ under it is that extra, after the card's yearly fee.", basis),
        "rows": nx.rows.iter().filter(|r| r.net > 0.0).take(4).map(|r| json!({ "title": r.card.name(),
            "detail": format!("{}{}", if r.top.is_empty() { String::new() } else { format!("Wins on {} · ", r.top.join(" and ")) }, if r.waived { "fee waived by the spending".to_string() } else if r.fee != 0.0 { format!("fee {}", rs(r.fee)) } else { "no fee".into() }),
            "text": format!("+{}", earn_text(r.card, if r.card.unit == "cashback" { r.year } else { r.pts_year })),
            "sub": format!("a year · {}{}{}", if r.card.unit == "cashback" && r.fee == 0.0 { "" } else { "≈ " }, rs(r.net), if r.fee != 0.0 && !r.waived { " after fee" } else { "" }) })).collect::<Vec<_>>(),
    });
    let goals: Vec<Value> = m.goals.iter().map(|g| { let left = (g.target - g.done).max(0.0); json!({
        "title": cap(&g.what), "right": if left > 0.0 { format!("{} to go", rs(left)) } else { "Reached".into() }, "done": left <= 0.0,
        "detail": format!("{} · {} of {}{}{}", g.short, rs(g.done), rs(g.target), if g.per == "quarter" { " this quarter" } else { " in the last 12 months" }, if g.add_on { " (the main card's spending counts too)" } else { "" }),
        "pct": (g.done / g.target).clamp(0.0, 1.0) }) }).collect();
    let rb = rulebook();
    let p = &m.prefs;
    json!({
        "folds": crate::plan::folds(&e.rewards_folds(&m)), "month": month, "wallet": wallet, "missed": missed, "next": next, "goals": goals,
        "examples": ["Flight to Tokyo 40k", "Swiggy order 600", "New iPhone 80,000", "Myntra 4,000", "Electricity bill 2,500", "Dinner in Dubai 5,000"],
        "prefs": {
            "prime": p.prime, "ai": round(p.ai * 100.0) / 100.0, "kf": round(p.kf * 100.0) / 100.0,
            "accor": format!("An Accor point is worth {} (2,000 take €40 off a stay). Cards are ranked by the better of cash and miles.", rs(e.rew_partner_value("accor"))),
            "checked": format!("Card rules were checked on {}. Banks change them often, a shop can be filed under a different kind of spending than you'd expect, and SmartBuy's daily brand deals aren't included. This is arithmetic to plan with, not financial advice.", time::parse_iso(&rb.rew_checked).map(time::fmt_y).unwrap_or_default()),
        },
    })
}

/// "Which card for…?": your words read the app's own way (with any part you changed), the best card, your cards for it
/// and the cards that would do better.
pub fn rew_search(e: &Engine, a: &Value) -> Value {
    let rb = rulebook();
    let q = s(a, "q");
    let mut sp: Spend = rew_parse(&q);
    if let Some(k) = a.get("kind").and_then(|v| v.as_str()).filter(|k| rb.kinds.iter().any(|x| x.id == *k)) { sp.kind = k.into(); }
    if let Some(v) = a.get("shop") { if v.is_null() || v.as_str() == Some("") { if a.get("shop").is_some() { sp.shop = None; } } else if let Some(x) = v.as_str().filter(|x| rb.shop(x).is_some()) { sp.shop = Some(x.into()); } }
    if let Some(v) = a.get("amt") { sp.amt = v.as_f64().filter(|x| *x > 0.0); }
    if let Some(b) = a.get("online").and_then(|v| v.as_bool()) { sp.online = b; }
    if let Some(b) = a.get("intl").and_then(|v| v.as_bool()) { sp.intl = b; }
    let res = e.rew_search(&sp);
    let sp = &res.sp;
    let understood: Vec<String> = [Some(rb.kind(&sp.kind).name.clone()), sp.shop.as_ref().map(|_| format!("at {}", shop_name(&sp.shop))),
        Some(match sp.amt { Some(a) if a > 0.0 => rs(a), _ => format!("{} (no amount given)", rs(1000.0)) }),
        Some(if sp.intl { "in a foreign currency".into() } else if sp.online { "online".into() } else { "in a shop".into() }), not_text(&sp.not)].into_iter().flatten().collect();
    let kind = rb.kind(&sp.kind).name.clone();
    let am = sp.amt.unwrap_or(1000.0);
    // the answer
    let answer = (|| -> Value {
        let top = res.top.clone();
        if let Some(t) = &top { if let Some(b) = &t.best { if !(b.net > 0.004) && b.fee.is_some() && b.worth.best > 0.0 {
            let mut p = vec![format!("{} earns {} but its {}% foreign-currency markup is {}.", t.short, rs(b.worth.best), t.card.fx.unwrap_or(0.0), rs(b.fee.unwrap_or(0.0)))];
            if let Some(bt) = &res.better { p.push(format!("{} would come out {} ahead.", bt.card.name(), rs(bt.best.as_ref().unwrap().net))); }
            return json!({ "title": "Best card", "head": "Every card of yours costs more than it earns here", "lines": p });
        } } }
        if top.as_ref().map(|t| !(t.best.as_ref().map(|b| b.net).unwrap_or(0.0) > 0.004)).unwrap_or(true) {
            let why = top.as_ref().and_then(|t| t.best.as_ref()).and_then(|b| b.notes.first().cloned()).unwrap_or_else(|| format!("{} earns nothing on the cards you hold.", kind));
            let mut p = vec![why];
            if let Some(bt) = &res.better { p.push(format!("{} would earn {} on it.", bt.card.name(), rs(bt.best.as_ref().unwrap().worth.best))); }
            return json!({ "title": "Best card", "head": "None of your cards earns on this", "lines": p });
        }
        let t = top.unwrap(); let w = t.best.clone().unwrap(); let card = t.card; let both = card.unit == "points";
        let mut notes = vec![];
        if w.capped { notes.push("Part of this is over a monthly cap, so it earns less than the full rate (what you've already used this month is counted).".to_string()); }
        notes.extend(w.notes.iter().cloned());
        if let Some(f) = w.fee { notes.push(format!("The bank's {}% foreign-currency markup ({}) is taken off.", card.fx.unwrap_or(0.0), rs(f))); }
        if t.add_on { notes.push("Yours is an add-on card: the points land with the main cardholder.".into()); }
        if let Some(n) = &card.note { notes.push(n.clone()); }
        if !res.typed_amt { notes.push("No amount given, so this is for ₹1,000.".into()); }
        let runner = res.runner.as_ref().map(|r| { let b = r.best.as_ref().unwrap(); let wt = way_text(Some(b));
            format!("Next best: {}, {}{}{}", r.short, earn_text(r.card, b.pts), if r.card.unit == "cashback" { String::new() } else { format!(" (≈ {})", rs(b.net)) },
                if wt == "Pay with this card" { String::new() } else { format!(" · {}", wt.trim_start_matches("Pay with this card · ")) }) });
        let tiles = if both { json!([
            kv("As cash", rs(w.worth.cash), card.cash.as_ref().map(|c| c.how.clone()).unwrap_or_default()),
            kv("As miles", if w.worth.partner.is_some() { rs(w.worth.miles) } else { "—".to_string() }, match &w.worth.partner { Some(p) => format!("{} pts → {}", pts_of(w.pts), partner_name(p)), None => "no airline partner".into() }),
        ]) } else { json!([kv(cap(&unit_of(card)), rs(w.worth.cash), card.cash.as_ref().map(|c| c.how.clone()).unwrap_or_default())]) };
        json!({
            "title": format!("Best card · {}", kind.to_lowercase()), "card": t.short, "way": way_text(Some(&w)),
            "fig": if both { pts_of(w.pts) } else { rs(w.net) },
            "figSub": if both { format!("points · ≈ {} ({}) on {}", rs(w.net), pct(w.net, am), rs(am)) } else { format!("{} back on {}", pct(w.net, am), rs(am)) },
            "tiles": tiles, "rate": if both { Value::from(format!("At {} points per ₹100", round(w.rate * 100.0) / 100.0)) } else { Value::Null },
            "runner": runner, "notes": notes,
        })
    })();
    let yours: Vec<Value> = if res.yours.len() < 2 && res.unknown.is_empty() { vec![] } else { res.yours.iter().map(|y| {
        let b = y.best.as_ref(); let ok = b.map(|b| b.net > 0.0).unwrap_or(false);
        json!({ "title": y.short, "detail": way_text(b), "text": if ok { earn_text(y.card, b.unwrap().pts) } else { "—".to_string() },
            "sub": if ok { if y.card.unit == "cashback" { pct(b.unwrap().net, am) } else { format!("≈ {}", rs(b.unwrap().net)) } } else { "earns nothing".to_string() }, "soft": !ok })
    }).collect() };
    let mine = res.top.as_ref().and_then(|t| t.best.as_ref()).map(|b| b.net).unwrap_or(0.0);
    let could: Vec<Value> = res.could.iter().filter(|x| x.best.as_ref().map(|b| b.net > mine + 0.5).unwrap_or(false)).take(3).map(|x| { let b = x.best.as_ref().unwrap();
        json!({ "title": x.card.name(), "badge": format!("+{}", rs(b.net - mine)), "detail": way_text(Some(b)), "text": earn_text(x.card, b.pts),
            "sub": if x.card.unit == "cashback" { pct(b.net, am) } else { format!("≈ {}", rs(b.net)) } }) }).collect();
    let inc = &res.income;
    let from = inc.from.clone().unwrap_or_default();
    json!({
        "understood": understood.join(" · "),
        "sp": { "kind": sp.kind, "shop": sp.shop, "amt": sp.amt, "online": sp.online, "intl": sp.intl },
        "kinds": rb.kinds.iter().map(|k| opt(&k.id, &k.name)).collect::<Vec<_>>(),
        "shops": std::iter::once(opt("", "No particular shop")).chain(rb.shops.iter().filter(|s| s.id != "smartbuy").map(|s| opt(&s.id, &s.name))).collect::<Vec<_>>(),
        "answer": answer, "yours": yours,
        "unknown": if res.unknown.is_empty() { Value::Null } else { Value::from(format!("Not counted (their rules aren't in the app yet): {}.", res.unknown.iter().map(|h| h.short.clone()).collect::<Vec<_>>().join(", "))) },
        "could": could,
        "couldNote": format!("{}. Cards that don't publish one are counted too. The bank still decides each application.", if inc.amt.is_some() { format!("Cards whose published income bar is within {}", if from == "you" { "the income you set" } else { "your salary (gross, for a year)" }) } else { "Your income isn't set, so every open card is counted".into() }),
        "income": if from.is_empty() { "Set your income" } else { "Change the income used" },
    })
}

/// One card this month: every spend, how it earned, and its caps.
pub fn rew_card(e: &Engine, g: &str) -> Value {
    let Some(h) = e.rew_month().into_iter().find(|x| x.g == g).filter(|h| h.card.is_some()) else { return json!({ "gone": true }) };
    let card = h.card.unwrap();
    let eff = if h.spent > 0.0 { h.pts / h.spent * 100.0 } else { 0.0 };
    let mut notes = vec![];
    if h.add_on { notes.push("Yours is an add-on card: the points land with the main cardholder.".to_string()); }
    if let Some(n) = &card.note { notes.push(n.clone()); }
    notes.push("Worked out from the card's published rules and the spends the app has seen. Your statement has the final number.".into());
    let worth = h.worth.clone().unwrap_or_default();
    json!({
        "title": format!("{} this month", h.short), "when": format!("{} so far", time::MONFULL[time::month(e.now()) as usize]),
        "fig": earn_text(card, h.pts),
        "line": if card.unit == "cashback" { card.cash.as_ref().map(|c| cap(&c.how)).unwrap_or_default() } else { format!("{}{}", worth_sub(card, &worth), card.cash.as_ref().map(|c| format!(" · cash value {} {}", rs(worth.cash), c.how)).unwrap_or_default()) },
        "minis": [kv("Spent on it", rs(h.spent), plural(h.n as i64, "spend")), kv("Earned on average", if h.n > 0 { rew_rate_text(card, eff) } else { "—".into() }, "across every spend")],
        "ways": h.ways.iter().map(|w| json!({ "none": w.none, "title": if w.none { if w.why.is_empty() { "Earns nothing".to_string() } else { w.why.clone() } } else { w.text.clone() },
            "detail": format!("{} · {}", plural(w.n as i64, "spend"), rs(w.amt)), "text": if w.none { "0".to_string() } else { earn_text(card, w.pts) } })).collect::<Vec<_>>(),
        "caps": h.caps.iter().filter(|c| c.per != "quarter" && (c.used > 0.0 || c.name.contains("bonus"))).map(|c| { let p = (c.used / c.max).min(1.0); json!({
            "title": c.name, "right": format!("{} of {}", pts_of(c.used), pts_of(c.max)), "pct": p, "hot": p >= 0.9,
            "detail": format!("{} a {}{}", if c.on == "extra" { "bonus points" } else { "points" }, if c.per == "cycle" { "statement" } else { "month" }, if p >= 1.0 { " · full: more spending here earns less" } else { "" }) }) }).collect::<Vec<_>>(),
        "items": h.items.iter().map(|x| { let ok = x.pts > 0.0; json!({ "id": x.id, "ok": ok, "title": nice(&x.desc).0,
            "detail": format!("{} · {}{}{}", time::fmt(x.ts), if ok { x.how.clone() } else if x.why.is_empty() { "earns nothing".into() } else { x.why.clone() }, if x.capped { " · over a cap" } else { "" }, if x.for_other { " · for someone else" } else { "" }),
            "text": if ok { format!("+{}", earn_text(card, x.pts)) } else { "0".to_string() }, "sub": rs(x.amt) }) }).collect::<Vec<_>>(),
        "notes": notes,
    })
}

/// One card's points: the balance, what they're worth, where they move.
pub fn pts(e: &Engine, g: &str) -> Value {
    let Some(c) = e.wallet_model().cards.into_iter().find(|x| x.g == g) else { return json!({ "gone": true }) };
    let values: Vec<f64> = c.to.iter().map(|t| e.rew_partner_value(&t.0)).collect();
    let unit = c.unit.clone();
    let mut to: Vec<Value> = c.to.iter().enumerate().map(|(i, (p, r, got))| json!({ "title": partner_long(p),
        "detail": if *r == 1.0 { "1:1".to_string() } else { format!("{} {} make 1 {} point", locale_in(*r), unit, partner_name(p)) },
        "text": pts_of(*got), "sub": rs(c.total / r * values.get(i).copied().unwrap_or(0.0)) })).collect();
    if !c.to.is_empty() { if let Some(cash) = c.card.cash.as_ref() { to.push(json!({ "title": "As cash", "detail": cap(&cash.how), "text": rs(c.worth.cash), "sub": "" })); } }
    let mut notes = vec![];
    if c.add_on { notes.push(("", "Yours is an add-on card: the points land with the main cardholder, so read the balance in their app.".to_string())); }
    if let Some(m) = c.expire { notes.push(("warn", format!("{} expire {} months after they're earned, so move or use the oldest first.", cap(&unit), m as i64))); }
    notes.push(("", "Earned since is worked out from the card's published rules and the charges the app has seen. Banks add points when the statement is made, so their app can be a little behind.".into()));
    json!({
        "g": g, "title": c.short, "unit": cap(&unit), "fig": pts_of(c.total), "pill": worth_sub(c.card, &c.worth),
        "line": match c.set { Some((n, at)) => format!("{} in the bank's app on {}, and about {} earned since.", pts_of(n), time::fmt(at), pts_of(c.since)),
            None => format!("Earned on the {} the app has seen{}. What you had before isn't in here: type in the balance from the bank's app.", plural(c.n as i64, "charge"), c.from.map(|f| format!(" since {}", time::fmt(f))).unwrap_or_default()) },
        "field": if c.set.is_some() { format!("New balance from the bank's app ({})", unit) } else { format!("Balance in the bank's app ({})", unit) },
        "has": c.set.is_some(), "to": to,
        "notes": notes.into_iter().map(|(t, n)| json!({ "tone": t, "text": n })).collect::<Vec<_>>(),
    })
}

/* ================= Trips ================= */

fn tpts(n: f64) -> String { locale_in(round(n)) }
fn span(m: i32) -> String { if m < 12 { plural(m as i64, "month") } else if m % 12 != 0 { format!("{} yr {} mo", m / 12, m % 12) } else { plural((m / 12) as i64, "year") } }
fn lakh(n: f64) -> String { format!("₹{}L", locale_in(round(n / 10000.0) / 10.0)) }
fn people(n: i32) -> String { format!("{} {}", n, if n == 1 { "person" } else { "people" }) }
fn trip_where(m: &TripModel) -> String { let n = &m.need; format!("{} to {} · {} · {} · {}", n.from.name, n.to.name, people(n.people), plural(n.nights as i64, "night"), if n.cabin == "j" { "Business" } else { "Economy" }) }
fn trip_ratio(r: f64) -> String { if r == 1.0 { "1 for 1".into() } else if r.fract() == 0.0 { format!("{} make 1", r) } else { format!("{} make 2", r * 2.0) } }
fn trip_rate(r: f64) -> String { format!("{}", round(r * 100.0) / 100.0) }
fn trip_kind_name(k: &str) -> &str { match k { "fuel" => "fuel", "utilities" => "bills", "rent" => "rent", "insurance" => "insurance", "education" => "school fees", "govt" => "taxes", "wallets" => "wallet loads", "jewellery" => "jewellery", k => k } }
fn badge_of(x: &TripRow, invite: bool) -> &'static str { if x.owned { "Yours" } else if invite && x.card.status != "open" { "Invite only" } else { "" } }

fn place_row(p: &Place) -> Value { json!({ "id": p.id, "name": p.name, "sub": p.sub(), "air": place_note(p) }) }
/// The place search: what fits what you typed, or a few ideas before you type.
pub fn places(q: &str) -> Value {
    let rows = if q.trim().is_empty() { place_ideas() } else { find_places(q, 12) };
    json!({ "rows": rows.into_iter().map(place_row).collect::<Vec<_>>(), "ideas": q.trim().is_empty() })
}
fn way_row(w: &BookWay, what: &str) -> Value {
    json!({ "id": w.id, "kind": w.kind, "icon": w.icon(what), "title": w.title, "line": w.line, "pay": if w.pay > 0.0 { money(w.pay) } else { "Free".into() }, "save": w.save_words(), "code": w.code })
}
/// One way to book, step by step ("flight|points:ai:hsbc-travelone").
pub fn trip_way(e: &Engine, key: &str) -> Value {
    let (what, id) = key.split_once('|').unwrap_or(("", ""));
    let m = e.trip_model();
    let Some(b) = e.trip_book(&m).into_iter().find(|b| b.what == what) else { return json!({ "gone": true }) };
    let Some(w) = b.way(id) else { return json!({ "gone": true }) };
    let later = b.later.iter().any(|x| x.id == id);
    json!({ "title": w.title, "where": trip_where(&m), "steps": w.steps, "notes": w.notes, "code": w.code, "later": later,
        "sums": w.sums(b.price).into_iter().map(|(k, v, d)| kv(k, v, d)).collect::<Vec<_>>(), "price": b.price_words(&m.need) })
}

/// Trips: from where to where, the best way to book it, the points programmes there, and the best cards for them.
pub fn trips(e: &Engine) -> Value {
    let rb = rulebook();
    let m = e.trip_model();
    let books = e.trip_book(&m);
    let (p, n) = (&m.plan, &m.need);
    let now = e.now();
    let (lname, lunit) = lead_words(n);
    let touched = e.overrides.get("trip").and_then(|t| t.as_object()).map(|o| !o.is_empty()).unwrap_or(false);
    let inc_from = m.income.from.clone().unwrap_or_default();
    let basis = if p.spend.is_some() || p.travel.is_some() { "the figures you typed".to_string() } else if m.prof.basis == "months" { format!("your last {}", plural(m.prof.n as i64, "full month")) } else if m.prof.basis == "month" { "this month so far".into() } else { String::new() };
    let (flink, hlink) = price_links(n);
    let sys = e.trip_systems(&m);
    let sys_rows = |what: &str| sys.iter().filter(|s| s.what == what).map(|s| {
        let yours: Vec<String> = s.feeds.iter().filter(|f| f.2).map(|f| format!("{} ({})", f.0, trip_ratio(f.1))).collect();
        let others: Vec<String> = s.feeds.iter().filter(|f| !f.2).take(3).map(|f| format!("{} ({})", f.0, trip_ratio(f.1))).collect();
        json!({ "id": s.id, "title": s.name, "price": s.price, "line": s.line, "worth": s.worth.map(worth_words).unwrap_or_default(), "rate": s.rate, "sure": s.sure,
            "yours": if yours.is_empty() { Value::Null } else { Value::from(format!("Your cards: {}", yours.join(", "))) },
            "others": if yours.is_empty() && !others.is_empty() { Value::from(format!("Cards that move there: {}", others.join(", "))) } else { Value::Null } })
    }).collect::<Vec<_>>();
    json!({
        "trip": {
            "touched": touched, "from": place_row(n.from), "to": place_row(n.to), "km": if km(n.from, n.to) >= 1.0 { format!("{} km", tpts(km(n.from, n.to))) } else { String::new() },
            "stay": p.stay, "tiers": rb.hotel_tier.iter().enumerate().map(|(i, t)| opt(&i.to_string(), &cap(t))).collect::<Vec<_>>(), "hotel": p.hotel.to_string(),
            "nightSub": if n.typed { format!("your price · usually {}", money(n.usual)) } else if n.rough { "our rough guess · type yours".into() } else { format!("the usual {} price in {}", rb.hotel_tier[n.tier], n.to.country()) },
            "night": if n.typed { p.night.map(|v| format!("{}", round(v) as i64)).unwrap_or_default() } else { String::new() }, "usual": money(n.usual),
            "fare": p.fare.map(|v| format!("{}", round(v) as i64)).unwrap_or_default(), "fareUsual": money(n.fare_usual),
            "fareSub": if n.fare_typed { format!("your price · our guess was {}", money(n.fare_usual)) } else { "our rough guess · type the fare you see".into() },
            "flightLink": flink, "hotelLink": hlink, "flies": km(n.from, n.to) >= 200.0,
            "cabins": rb.cabins.iter().map(|(i, nm)| opt(i, nm)).collect::<Vec<_>>(), "cabin": p.cabin,
            "nights": p.nights, "people": p.people,
            "months": std::iter::once(opt("", "No date yet")).chain((0..48).map(|i| { let d = add_months(now, 1 + i); opt(&time::ym_of(d), &month_name(d)) })).collect::<Vec<_>>(),
            "when": p.when,
        },
        "goal": e.trip_goal(&m, &books).map(|t| json!({ "title": t.title(), "line": t.words(), "button": t.button(), "on": t.on.is_some() })),
        "book": books.iter().map(|b| json!({
            "what": b.what, "title": b.title(), "price": money(b.price), "priceSub": b.price_words(n), "typed": b.typed,
            "best": b.ways.first().map(|w| way_row(w, b.what)), "ways": b.ways.iter().skip(1).map(|w| way_row(w, b.what)).collect::<Vec<_>>(),
            "later": b.later.iter().map(|w| way_row(w, b.what)).collect::<Vec<_>>(), "soon": b.soon.iter().map(|w| way_row(w, b.what)).collect::<Vec<_>>(), "tip": b.tip,
            "get": b.get.as_ref().map(|g| json!({ "title": g.1, "line": format!("would save about {} more on this. Its fee is {} a year.", money(g.2), money(g.3)) })),
        })).collect::<Vec<_>>(),
        "warn": if n.no_business { Value::from("There's no business-class price in points for this route, so everything here is worked out in economy.") } else { Value::Null },
        "about": format!("{} {}", ABOUT_BOOK, ABOUT_CODES),
        "systems": { "flight": sys_rows("flight"), "hotel": sys_rows("hotel"), "none": no_award_words(n) },
        "best": {
            "title": if n.lead().is_empty() { "Best cards".to_string() } else { format!("Best cards for {}", lname) },
            "airs": if n.airs.len() > 1 { n.airs.iter().map(|a| opt(&a.id, &rb.airline(&a.id).short)).collect::<Vec<_>>() } else { vec![] }, "air": n.airline, "preferred": n.preferred,
            "note": if n.lead().is_empty() { "Turn the hotel on above to rank the cards by hotel points.".to_string() } else { format!("Best conversion first: the {} {} that ₹100 of everyday spending turns into.", lname, lunit) },
            "rows": m.best.iter().map(|x| { let done = x.run.as_ref().map(|r| r.months.is_some()).unwrap_or(false);
                json!({ "id": x.card.id, "title": x.card.name, "badge": badge_of(x, true),
                    "detail": format!("{}{}", trip_ratio(x.ratio.unwrap_or(1.0)), if done { let sp = x.run.as_ref().unwrap().spend; format!(" · {}", if sp != 0.0 { format!("{} to spend", lakh(sp)) } else { "you have the points".into() }) } else { String::new() }),
                    "text": trip_rate(x.rate), "sub": "per ₹100" }) }).collect::<Vec<_>>(),
            "off": if m.off.is_empty() || n.lead().is_empty() { Value::Null } else { Value::from(format!("Not listed because their points don't move to {}: {}.", lname, m.off.iter().map(|x| x.card.name.clone()).collect::<Vec<_>>().join(", "))) },
        },
        "get": if n.lead().is_empty() { Value::Null } else { json!({
            "rows": m.get.iter().map(|x| json!({ "id": x.card.id, "title": x.card.name, "badge": badge_of(x, false) })).collect::<Vec<_>>(),
            "empty": format!("None of the cards that move to {} is open to you on the income this goes by.", lname),
            "note": format!("{} The bank still decides each application.", match inc_from.as_str() { "salary" => "Going by your salary, in the same order as above.", "you" => "Going by the income you set, in the same order as above.", _ => "Your income isn't set, so every card open to apply is listed." }),
            "income": if inc_from.is_empty() { "Set your income" } else { "Change the income used" },
        }) },
        "foot": {
            "spend": if m.known { format!("The spending and time shown for each card use {} a month of card spending ({}).", money(m.mix.earning), basis) } else { format!("The spending shown for each card uses {} a month until you add your own.", money(50000.0)) },
            "checked": format!("Card terms, discount codes and points prices were checked on {}. They change often, seats on points aren't always there, and the bank decides who gets a card. This is arithmetic to plan with, not financial advice.", time::parse_iso(&rb.trips_checked).map(time::fmt_y).unwrap_or_default()),
        },
    })
}

/// One Trips card: what it takes for this trip, at your spending, and the card itself.
pub fn trip_card(e: &Engine, id: &str) -> Value {
    let rb = rulebook();
    let m = e.trip_model();
    let Some(x) = m.all.iter().find(|r| r.card.id == id).cloned() else { return json!({ "gone": true }) };
    let c = x.card.clone(); let n = &m.need; let air = rb.airline(&n.airline);
    let r2 = |v: f64| round(v * 100.0) / 100.0;
    let earn = if c.earn.air == c.earn.base && c.earn.ota == c.earn.base { format!("{} per ₹100 on everything that counts", r2(c.earn.base)) }
        else { format!("{} per ₹100, {} on flights booked with the airline{}", r2(c.earn.base), c.earn.air, if c.earn.ota == c.earn.air { " and on travel sites".to_string() } else { format!(", {} on travel sites", c.earn.ota) }) };
    let moves = [("ai", "Air India"), ("kf", "KrisFlyer"), ("accor", "Accor")].iter().filter_map(|(k, nm)| c.to_of(k).map(|r| format!("{} {}", nm, trip_ratio(r)))).collect::<Vec<_>>().join(" · ");
    let done = x.run.as_ref().map(|r| r.months.is_some()).unwrap_or(false);
    let head = if x.owned { "One of your cards.".to_string() } else if c.status != "open" { c.why.clone().unwrap_or_default() }
        else if !x.can_get { format!("Asks for an income of {} a year, more than the income this goes by.", money(c.income.unwrap_or(0.0))) }
        else { format!("{} The bank still decides each application.", match c.income { Some(i) if i != 0.0 => format!("Asks for an income of {} a year.", money(i)), _ => "The bank doesn't publish an income bar for this card.".into() }) };
    let mut trip: Vec<Value> = vec![];
    if let Some(fl) = &x.fl {
        trip.push(kv("Conversion", format!("{} {} {} per ₹100", trip_rate(x.rate), air.short, air.unit), format!("earns {} per ₹100, {}", r2(c.earn.base), trip_ratio(fl.ratio))));
        trip.push(kv(format!("Flights · {}", air.short), format!("{} {}", tpts(fl.pts), c.pts), format!("{} {}, {}", tpts(fl.miles), air.unit, trip_ratio(fl.ratio))));
    }
    if let Some(ht) = &x.ht { trip.push(kv("Hotel · Accor", format!("{} {}", tpts(ht.pts), c.pts), format!("{} Accor points, {}", tpts(ht.points), trip_ratio(ht.ratio)))); }
    if x.fl.is_none() && x.ratio.is_some() { trip.insert(0, kv("Conversion", format!("{} Accor points per ₹100", trip_rate(x.rate)), format!("earns {} per ₹100", r2(c.earn.base)))); }
    if x.fl.is_some() && x.ht.is_some() { trip.push(kv("Together", format!("{} {}", tpts(x.total), c.pts), "")); }
    if x.owned && x.ratio.is_some() { trip.push(kv("You have", format!("{} · {} to go", tpts(x.have), tpts(x.left)), "")); }
    let run: Vec<Value> = if done { let r = x.run.clone().unwrap(); let mut v = vec![
        kv("Points a month", tpts(r.per_month), ""), kv("Spending it takes", exact_s(r.spend, ""), ""),
        kv("Time", if r.months == Some(0) { "you have the points".to_string() } else if x.far { "more than 20 years".into() } else { format!("{}{}", span(r.months.unwrap()), x.ready.map(|d| format!(" · by {}", month_name(d))).unwrap_or_default()) }, ""),
        kv("Fees on the way", exact_s(r.fees, ""), ""),
    ];
        if r.bonus != 0.0 { v.push(kv("Bonus points counted", tpts(r.bonus), "")); }
        if let (Some(wd), Some(pace), Some(av)) = (m.when_date, x.pace, m.avail) { if av >= 1 && r.months != Some(0) { v.push(kv(format!("To fly in {}", month_name(wd)), format!("{} a month", exact_s(pace, "")), "")); } }
        v } else { vec![] };
    let mut card: Vec<Value> = vec![
        kv("Yearly fee", format!("{} + GST", money(c.fee)), c.waive.filter(|w| *w != 0.0).map(|w| format!("waived at {} a year", lakh(w))).unwrap_or_default()),
        kv("Earns", earn, ""), kv("Nothing on", c.no.iter().map(|k| trip_kind_name(k).to_string()).collect::<Vec<_>>().join(", "), ""),
    ];
    if let Some(w) = &c.welcome { card.push(kv("Welcome", format!("{} {}", tpts(w.pts), c.pts), if w.spend != 0.0 { format!("after {} in {} days", money(w.spend), w.days) } else { String::new() })); }
    else if let Some(wn) = &c.welcome_note { card.push(kv("Welcome", wn.clone(), "")); }
    for ms in &c.milestones { card.push(kv("Bonus", format!("{} at {}{}", tpts(ms.pts), lakh(ms.at), if ms.per == "quarter" { " in a quarter" } else { " in a year" }), "")); }
    if let Some(r) = c.renewal.filter(|r| *r != 0.0) { card.push(kv("Each renewal", format!("{} {}", tpts(r), c.pts), "")); }
    card.push(kv("Moves to", moves, ""));
    json!({
        "id": id, "title": c.name, "head": head, "where": format!("For {}", trip_where(&m)), "trip": trip, "warn": x.warn,
        "runHead": if m.known { "At your spending".to_string() } else { format!("At {} a month", money(50000.0)) }, "run": run,
        "card": card, "note": c.note, "auto": x.auto, "owned": x.owned, "have": if x.have != 0.0 { format!("{}", x.have) } else { String::new() },
    })
}

/// The income the cards you can get go by, and the month of card spending the time is worked out on.
pub fn trip_forms(e: &Engine) -> Value {
    let m = e.trip_model();
    let inc = e.trip_income(&e.trip_plan());
    let typed = m.plan.spend.is_some() || m.plan.travel.is_some();
    let lead = if typed { "With your own figures. ".to_string() } else if m.prof.basis == "months" { format!("The average of your last {}. ", plural(m.prof.n as i64, "full month")) }
        else if m.prof.basis == "month" { "This month so far, scaled to a full month. ".into() } else { "Nothing to go on yet: type what you spend. ".into() };
    let noearn = if m.mix.noearn >= 1.0 { format!(" {} a month on fuel, bills, rent, insurance, fees and taxes is left out: most cards pay no points on those.", exact_s(m.mix.noearn, "")) } else { String::new() };
    json!({
        "income": inc.amt.map(|a| format!("{}", round(a) as i64)).unwrap_or_default(), "incomeYours": inc.from.as_deref() == Some("you"),
        "everyday": format!("{}", round(m.mix.everyday) as i64), "travel": format!("{}", round(m.mix.travel) as i64), "typed": typed,
        "spendNote": format!("{}Money you send to people isn't counted, because a card can't pay it.{}", lead, noearn),
    })
}

/* ================= Settings ================= */

/// Settings: your data, sync and the account (the phone adds its own: theme, lock, alerts).
pub fn settings(e: &Engine) -> Value {
    let bb = e.bank_balance();
    let banks = e.banks.len(); let groups = e.groups.len(); let rules = e.cat_rules.len();
    let last = e.last_run.map(|t| { let p = time::parts(t); format!("{} · {} {}, {}", e.ago(t), p.d, ym_short(&time::ym_of(t)), Engine::clock_of(t)) }).unwrap_or_else(|| "not yet".into());
    json!({
        "nTx": format!("{}, for a spreadsheet", plural((e.tx.len() + e.manual.len()) as i64, "transaction")),
        "rules": if rules > 0 { plural(rules as i64, "rule") } else { "none yet".to_string() },
        "banks": if banks > 0 || groups > 0 { format!("{} · {}", plural(banks as i64, "bank"), plural(groups as i64, "card account")) } else { "not set yet".to_string() },
        "hasBanks": banks > 0,
        "balances": match &bb { Some(b) => b.parts.iter().map(|p| format!("{}{}", p.name, if p.set { format!(" {}", money(p.bal)) } else { " not set".into() })).collect::<Vec<_>>().join(" · "),
            None => if banks > 0 { format!("{}, not set yet", e.bank_names()) } else { "add your banks first".into() } },
        "lastRead": last,
        "database": if e.notes_ok { "up to date" } else { "one update is needed for notes and payee rules" },
        "engine": money_core::version(),
    })
}
pub fn rules(e: &Engine) -> Value {
    json!({ "rules": e.cat_rules.iter().map(|(k, v)| json!({ "pattern": k, "cat": v })).collect::<Vec<_>>() })
}
pub fn balances(e: &Engine) -> Value {
    json!({ "parts": e.balance_checks().iter().map(|c| json!({ "key": c.key, "name": c.name, "set": c.set, "now": c.now, "from": c.from,
        "moved": if c.set { c.moved.clone() } else { String::new() }, "warn": c.warn, "checkedToday": c.checked_today,
        "label": if c.set { "New balance, if it's different (₹)".to_string() } else { format!("Balance in the {} app (₹)", c.name) },
        "hint": format!("What the {} app shows", c.name) })).collect::<Vec<_>>() })
}
pub fn csv(e: &Engine) -> Value { json!({ "name": format!("money-{}.csv", time::iso(e.today())), "text": e.csv_text() }) }

/* ================= the changes ================= */

pub fn act(e: &mut Engine, name: &str, a: &Value) -> Option<Value> {
    let err = |m: String, f: &str| Some(json!({ "error": m, "field": f }));
    Some(match name {
        "setRew" => { let v = a.get("v").cloned().filter(|v| !v.is_null()); e.set_rew(&s(a, "k"), v); json!({ "toast": "" }) }
        "ptsBalance" => {
            let k = format!("pts|{}", s(a, "g"));
            if s(a, "amount").is_empty() { e.set_override(&k, None); json!({ "toast": "Balance removed" }) } else {
                let n = parse_float(&s(a, "amount"));
                if !(n >= 0.0) || n > 1e9 { return err("Enter the balance as a number, like 12500.".into(), "amount"); }
                let today = time::iso(e.today());
                e.set_override(&k, Some(json!({ "n": round(n), "at": today })));
                json!({ "toast": "Balance saved" })
            }
        }
        "setTrip" => { e.set_trip(&s(a, "k"), a.get("v").cloned().unwrap_or(Value::Null)); json!({ "toast": "" }) }
        "tripGoal" => match e.save_trip_goal() { Ok(t) => json!({ "toast": t }), Err(m) => json!({ "error": m }) },
        "setLimits" => {
            let all: Vec<(String, String)> = a.get("all").and_then(|v| v.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            let m = e.set_limits(&all);
            if m.is_empty() { json!({ "toast": "Limits saved" }) } else { json!({ "error": m }) }
        }
        "resetTrip" => { e.reset_trip(); json!({ "toast": "Started again" }) }
        "tripCard" => {
            let id = s(a, "id");
            let auto = e.trip_model().all.iter().find(|r| r.card.id == id).map(|r| r.auto).unwrap_or(false);
            let mine = !auto && a.get("mine").and_then(|v| v.as_bool()).unwrap_or(false);
            let p = parse_float(&s(a, "have")); let p = if p.is_finite() { round(p).max(0.0) } else { 0.0 };
            e.set_trip_card(&id, mine, if mine || auto { p } else { 0.0 });
            json!({ "toast": "Saved" })
        }
        "tripIncome" => {
            let n = parse_float(&s(a, "amount"));
            e.set_trip("income", if n > 0.0 { Value::from(round(n) as i64) } else { Value::Null });
            json!({ "toast": "Saved" })
        }
        "tripSpend" => {
            let m = e.trip_model();
            if a.get("real").and_then(|v| v.as_bool()).unwrap_or(false) { e.set_trip("spend", Value::Null); e.set_trip("travel", Value::Null); return Some(json!({ "toast": "Using your real spending" })); }
            let (x, y) = (s(a, "everyday"), s(a, "travel"));
            let (xv, yv) = (parse_float(&x), parse_float(&y));
            if !x.trim().is_empty() && xv.is_finite() && round(xv) != round(m.mix.everyday) { e.set_trip("spend", Value::from(round(xv) as i64)); }
            if !y.trim().is_empty() && yv.is_finite() && round(yv) != round(m.mix.travel) { e.set_trip("travel", Value::from(round(yv) as i64)); }
            json!({ "toast": "Saved" })
        }
        "delRule" => { e.del_rule(&s(a, "pattern")); json!({ "toast": "Rule removed" }) }
        "confirmBalance" => {
            let k = s(a, "key");
            let m = e.confirm_balance(&k);
            if !m.is_empty() { return err(m, &k); }
            let name = e.banks.iter().find(|b| b.key == k).map(|b| b.name.clone()).unwrap_or_default();
            json!({ "toast": format!("{} balance checked", name) })
        }
        "setBalances" => {
            let vals = a.get("values").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            let filled: Vec<(String, String)> = vals.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").trim().to_string())).filter(|x| !x.1.is_empty()).collect();
            if filled.is_empty() { return err("Enter at least one balance.".into(), ""); }
            for (k, v) in &filled { let m = e.set_balance(v, k); if !m.is_empty() { return err(m, k); } }
            let name = e.banks.iter().find(|b| b.key == filled[0].0).map(|b| b.name.clone()).unwrap_or_default();
            json!({ "toast": if filled.len() > 1 { "Balances set".to_string() } else { format!("{} balance set", name) } })
        }
        _ => return None,
    })
}
