//! What each native screen shows, worked out by the engine and handed to the Android app as JSON. The app only lays
//! these out: every figure and every sentence comes from here, so the app and the website always agree.
use money_core::engine::{Attn, CalEv, DayGroup, Hero, HeroRow};
use money_core::fmt::{group_in, plural, round};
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

/// The Safe to spend card: the figure, the line under it, the chart and the tiles.
fn hero(e: &Engine, h: &Hero) -> Value {
    let c = &h.chart;
    let start = h.f.as_ref().map(|f| f.b.bal).unwrap_or(0.0);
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
            "paydays": c.paydays }) },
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
        "comingUp": days.iter().map(|g| json!({
            "left": day_name(td, g.d), "right": if g.n == 0 { time::fmt(g.d) } else { in_days(g.n) },
            "items": g.items.iter().map(|x| cal(g, x)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    })
}

/// A screen by name ("today", "widget"), as JSON.
pub fn screen(e: &mut Engine, name: &str, _args: &Value) -> Value {
    match name {
        "today" => today(e),
        "widget" => e.widget_model(),
        "digest" => e.digest_model(),
        _ => json!({ "error": format!("no screen called {}", name) }),
    }
}
