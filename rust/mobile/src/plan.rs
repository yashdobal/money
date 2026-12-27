//! Plan for the phone: the website's Plan page (rust/app/src/plan.rs and subs.rs) worked out as JSON. The salary
//! planner and its sliders, where the salary goes, the next five weeks, goals, EMIs and subscriptions; the phone lays
//! them out. The salary settings (payslip, rule, fixed payments) stay on the web page for now.
use money_core::engine::{sub_payee, Engine, Sub, SUB_EVERY};
use money_core::fmt::{exact_s, money, plural, round};
use money_core::time::{self, Ms};
use serde_json::{json, Value};

use crate::views::{amt, amt_s};

fn cap(t: &str) -> String { let mut c = t.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }
fn pct_of(v: f64, a: f64) -> String { if a > 0.0 { format!("{}%", round(v / a * 100.0) as i64) } else { String::new() } }
fn day_name(today: Ms, d: Ms) -> String {
    match time::days(today, d) { 0 => "Today".into(), 1 => "Tomorrow".into(), -1 => "Yesterday".into(), _ => time::fmt_d(d) }
}

/// "cur", "next" or "" (let it choose): the phone keeps which salary you're looking at, since a reload starts afresh.
pub fn view(e: &mut Engine, a: &Value) {
    let v = a.get("view").and_then(|v| v.as_str()).unwrap_or("");
    // the salaries on offer move along (see `planner`): a pick that has dropped off becomes the nearest one still there
    let v = match (v, old_salary_done(e)) { ("cur", true) => "next", ("after", false) => "next", (v, _) => v };
    if e.plan_view.as_deref().unwrap_or("") != v { e.set_plan_view(v); }
}

/// The salary you got is split and sent (or payday was more than 3 days ago) and its card bills are paid, so Plan looks
/// at the next two.
fn old_salary_done(e: &Engine) -> bool { !e.plan_cycle().upcoming && e.plan_view_auto() == "next" }

/// The whole Plan page.
pub fn plan(e: &mut Engine, a: &Value) -> Value {
    view(e, a);
    json!({
        "planner": planner(e), "flow": flow(e), "calendar": calendar(e), "goals": goals(e), "emis": emis(e), "subs": subs(e), "folds": folds(&e.plan_folds()),
    })
}

/// Each folded section's one line, by section.
pub fn folds(v: &[money_core::engine::Fold]) -> Value { Value::Object(v.iter().map(|f| (f.id.to_string(), json!({ "line": f.line, "tone": f.tone }))).collect()) }

/// The salary planner: the salary and its split, fixed payments, card bills this salary pays, and what's yours to spend.
fn planner(e: &Engine) -> Value {
    let Some(inc) = e.settings.inc.filter(|i| *i != 0.0) else { return json!({ "setUp": true }) };
    let (base, view, fam) = (e.plan_cycle(), e.plan_cycle_view(), e.family_title());
    let next = e.next_cycle(&base); let after = e.next_cycle(&next);
    let is_after = view.p0 == after.p0;
    let mp = e.month_plan(&view);
    let (sal, a, pot) = (&mp.sal, mp.amt, mp.pot());
    let banked = mp.bank.as_ref().map(|b| b.adds.abs() >= 0.5).unwrap_or(false);
    let prev = if is_after { next.p0 } else { base.p0 };
    let ex = &sal.exp;
    let fmt = |d: Option<Ms>| d.map(time::fmt).unwrap_or_default();
    let title = format!("Your {} salary", time::fmt(if sal.in_balance { mp.cyc.p0 } else { sal.credited.unwrap_or(mp.cyc.p0) }));
    let (chip, tone) = if sal.credited.is_some() { ("Credited", "pos") } else if ex.partial && ex.assumed { ("Not confirmed", "warn") } else { ("Estimate", "") };
    let note = if sal.in_balance { format!("No alert for it, but it's in the balance you set on {}. Split it below; Safe to spend follows.", fmt(sal.credited)) }
        else if sal.credited.is_some() { format!("Came in on {}. Split it below; Safe to spend follows.", fmt(sal.credited)) }
        else if ex.partial { if ex.assumed { format!("Depends on your joining date: {} of {} days, as if you join {}.", ex.worked, ex.dim, fmt(ex.join)) } else { format!("You joined on {}, so it covers {} of {} days.", fmt(ex.join), ex.worked, ex.dim) } }
        else { format!("Expected on {}{}", time::fmt(mp.cyc.p0), if view.ahead { ". Plan it now; it takes over on payday." } else { ". Drag it if your payslip says otherwise." }) };
    let sal_max = ((inc.max(mp.def.sal).max(a).max(10000.0) * 1.5) / 5000.0).ceil() * 5000.0;
    let slider = |k: &str, label: &str, kind: &str| {
        let v = match k { "sal" => a, "family" => mp.family, "sip" => mp.sip, _ => mp.ef };
        let def = match k { "sal" => mp.def.sal, "family" => mp.def.family, "sip" => mp.def.sip, _ => mp.def.ef };
        let big = k == "sal";
        let max = if big { sal_max } else { 1000.0_f64.max((a.max(v) / 1000.0).ceil() * 1000.0) };
        let moved = (v - def).abs() >= 1.0;
        let why = match (&mp.split, moved) {
            (Some(sp), false) => if k == "ef" && sp.ef_take >= 0.5 { if v < 0.5 { "paused for the EMI" } else { "less the EMI" } } else if k == "ef" && sp.ef_full { "fund is full" } else if k == "sip" && sp.sav_take >= 0.5 { "after the EMI" } else { "" },
            _ => "",
        };
        let sub = if big { if moved { format!("{}{}", if sal.credited.is_some() { "credited " } else { "estimate " }, money(def)) } else { String::new() } }
            else if moved { format!("{}{}", if mp.rule { "rule " } else { "plan " }, money(def)) } else { why.to_string() };
        json!({ "k": k, "label": label, "kind": kind, "v": round(v), "def": round(def), "max": max, "sub": sub, "pct": if big { String::new() } else { pct_of(v, a) }, "big": big })
    };
    let fixed: Vec<Value> = mp.fixed.iter().map(|p| json!({
        "title": p.name, "detail": format!("{} · comes off first", time::parse_iso(&p.due).map(time::fmt).unwrap_or_default()), "text": amt_s(p.amt, "out"),
    })).collect();
    // with nothing on any card yet, one line says what will be
    let none = mp.cards.iter().all(|c| c.total < 0.5);
    let cards: Vec<Value> = mp.cards.iter().filter(|_| !none).map(|c| { let (line, of) = c.lines(false); json!({
        "title": c.name, "detail": line, "text": amt_s(c.amt, "out"), "of": of, "soft": c.amt < 0.5,
    }) }).collect();
    let yours_sub = if mp.spend < 0.0 { if mp.cards_total >= 1.0 { "card bills and the split are more than you have".to_string() } else { "the split is more than you have".into() } }
        else if pot > 0.0 { format!("{} of the {}{}", pct_of(mp.spend, pot), if banked { "salary and your bank balance" } else { "salary" }, if mp.cards_total >= 1.0 { ", after card bills" } else { "" }) } else { String::new() };
    let parts: Vec<Value> = [("EMI".to_string(), mp.fixed_total, "emi"), (fam.clone(), mp.family, "family"), ("SIP".into(), mp.sip, "sip"),
        ("Emergency".into(), mp.ef, "ef"), ("Cards".into(), mp.cards_total, "card"), ("Yours".into(), mp.spend.max(0.0), "yours")]
        .into_iter().filter(|x| x.1 >= 1.0).map(|(n, v, k)| json!({ "name": n, "v": round(v), "kind": k, "pct": pct_of(v, pot) })).collect();
    json!({
        "setUp": false, "title": title, "chip": chip, "tone": tone, "note": note,
        // two salaries to plan. The one you got goes once it's sent and its card bills are paid; the one after next takes
        // its place, for what you'll spend after the next payday (not offered before the first salary)
        "views": if base.upcoming { Value::Null } else { {
            let opt = |v: &str, l: &str, c: &money_core::engine::Cyc| json!({ "value": v, "label": format!("{} · {}", l, time::fmt(c.p0)) });
            if old_salary_done(e) { json!([opt("next", "Next", &next), opt("after", "Then", &after)]) } else { json!([opt("cur", "This month", &base), opt("next", "Next", &next)]) }
        } },
        "view": if is_after { "after" } else if view.ahead { "next" } else { "cur" },
        "salary": slider("sal", "Salary", "ink"),
        "fixed": fixed, "left": if mp.fixed.is_empty() && !banked { Value::Null } else { Value::from(amt(pot - mp.fixed_total)) },
        // your bank balance, part of what this salary's plan shares out
        "bank": mp.bank_lines(false).into_iter().map(|(t, d, v)| json!({ "title": t, "detail": d, "text": amt(v), "out": v < 0.0 })).collect::<Vec<_>>(),
        "sliders": [slider("family", &fam, "family"), slider("sip", "SIP", "sip"), slider("ef", "Emergency fund", "ef")],
        "cards": cards, "cardsTotal": amt(-mp.cards_total), "cardsNote": if mp.cards.is_empty() { String::new() } else { mp.cards_note(prev) },
        "yours": { "text": amt(mp.spend), "over": mp.spend < 0.0, "sub": yours_sub, "parts": parts },
        "edited": mp.edited, "reset": if mp.rule { "Back to your rule" } else { "Back to the plan" },
    })
}

/// Where the salary goes, stream by stream (the phone draws the ribbons).
fn flow(e: &Engine) -> Value {
    if e.settings.inc.filter(|i| *i != 0.0).is_none() { return Value::Null }
    let mp = e.month_plan(&e.plan_cycle_view());
    let a = mp.pot();
    let banked = mp.bank.as_ref().map(|b| b.adds >= 0.5).unwrap_or(false);
    let parts: Vec<(String, f64, &str)> = vec![("EMI".to_string(), mp.fixed_total, "emi"), (e.family_title(), mp.family, "family"), ("SIP".into(), mp.sip, "sip"),
        ("Emergency fund".into(), mp.ef, "ef"), ("Card bills".into(), mp.cards_total, "card"), ("Yours to spend".into(), mp.spend.max(0.0), "yours")]
        .into_iter().filter(|x| x.1 >= 1.0).collect();
    if parts.is_empty() || !(a > 0.0) { return Value::Null }
    let total = a.max(parts.iter().map(|x| x.1).sum());
    json!({
        "lead": format!("Your {} salary{}, stream by stream. Tap one to pick it out.", time::fmt(mp.cyc.p0), if banked { " and the money in your bank" } else { "" }),
        "total": round(total),
        "parts": parts.iter().map(|(n, v, k)| json!({ "name": n, "v": round(*v), "kind": k, "text": amt(*v), "pct": format!("{}%", round(v / total * 100.0) as i64) })).collect::<Vec<_>>(),
    })
}

/// The next five weeks from this Monday, each day with its dots and what happens on it.
fn calendar(e: &Engine) -> Value {
    let today = e.today();
    let start = time::add_days(today, -((time::dow(today) + 6) % 7));
    let cards = e.all_cards();
    let h = e.hero_model(&cards);
    let ev = e.calendar_events(&cards, h.f.as_ref());
    let days: Vec<Value> = (0..35).map(|i| {
        let d = time::add_days(start, i);
        let k = time::iso(d);
        let list: Vec<_> = ev.iter().filter(|x| time::iso(x.d) == k).collect();
        let mut dots: Vec<String> = vec![];
        for x in &list { if x.dot != "stmt" && !dots.contains(&x.dot) { dots.push(x.dot.clone()); } }
        json!({
            "iso": k, "n": time::date(d), "month": if time::date(d) == 1 { money_core::fmt::ym_short(&time::ym_of(d)) } else { String::new() },
            "today": d == today, "past": d < today, "dots": dots,
            "head": day_name(today, d), "date": time::fmt(d),
            "label": format!("{}{}", time::fmt_d(d), if list.is_empty() { String::new() } else { format!(", {}", plural(list.len() as i64, "item")) }),
            "items": list.iter().map(|x| json!({
                "dot": x.dot, "title": x.title, "detail": x.detail, "soft": x.soft,
                "text": x.amt.map(|a| if x.soft { amt(a.abs()) } else { amt_s(a, "plus") }),
                "tone": if x.soft { "soft" } else if x.dot == "in" { "pos" } else { "" },
            })).collect::<Vec<_>>(),
        })
    }).collect();
    json!({ "today": time::iso(today), "days": days })
}

/// Goals: each one's ring, what's planned and moved this month, next month, and the last few moves.
fn goals(e: &Engine) -> Value {
    let list = e.goal_plan(&e.pay_cycle());
    let ef = e.rule.ef;
    let rows: Vec<Value> = list.into_iter().map(|p| {
        let g = &p.g;
        let by_emi = !p.emis.is_empty();
        let detail = if by_emi { if p.done { "all instalments due by now".to_string() } else { p.next_emi.as_ref().map(|n| format!("next {} on {}", money(n.amt), time::parse_iso(&n.due).map(time::fmt).unwrap_or_default())).unwrap_or_default() } }
            else if p.by_rule { format!("{}% of each salary, until full", round(ef * 100.0) as i64) }
            else { format!("by {}{}", p.due.map(time::fmt_y).unwrap_or_default(), if p.done { String::new() } else { format!(" · {} left", plural(p.months_left as i64, "month")) }) };
        let line = if by_emi { String::new() } else if p.done { "Reached.".into() }
            else { format!("This month {} {}, {} moved{}", money(p.funded), if p.mine { "(your amount)" } else { "planned" }, money(p.moved_now),
                if p.short >= 1.0 { format!(" · {} short", money(p.short)) } else { String::new() }) };
        let next = match (p.next, p.next_skip) {
            (Some(n), Some(skip)) => {
                let left = (p.funded - p.moved_now).max(0.0);
                let extra = p.moved_now - p.funded;
                if left >= 1.0 { format!("Next month {}, or {} if this month's {} isn't moved.", money(n), money(skip), money(left)) }
                else if extra >= 1.0 { format!("Next month {}: less, since you moved {} more than planned.", money(n), money(extra)) }
                else if p.short >= 1.0 { format!("Next month {}, with this month's {} short shared over the months left.", money(n), money(p.short)) }
                else { format!("Next month {}.", money(n)) }
            }
            _ => String::new(),
        };
        let mut recent: Vec<_> = e.contribs.iter().filter(|c| c.goal == g.id).cloned().collect();
        recent.sort_by(|a, b| b.date.cmp(&a.date));
        recent.truncate(3);
        let prio = ["", "high", "medium", "low"].get(if g.prio == 0.0 { 2 } else { g.prio as usize }).copied().unwrap_or("");
        json!({
            "id": g.id, "name": cap(&g.name), "badge": if by_emi { "EMI" } else if g.prio != 0.0 && !p.by_rule { prio } else { "" },
            "detail": detail, "pct": p.pct.clamp(0.0, 100.0), "tone": if p.done { "pos" } else if p.short >= 1.0 { "warn" } else { "" },
            "saved": amt(p.saved), "of": format!("of {}", amt(g.target)), "line": line, "short": p.short >= 1.0, "next": next,
            "canMove": !p.done && !by_emi,
            // your own amount for this month (goals with a date; the emergency fund goes by your rule)
            "canSet": !p.done && !by_emi && !p.by_rule, "mine": p.mine,
            "recent": recent.iter().map(|c| json!({
                "id": c.id, "title": format!("{} {}", time::parse_iso(&c.date).map(time::fmt).unwrap_or_default(), &c.date[0..4.min(c.date.len())]),
                "detail": format!("moved to {}", g.name), "text": amt(c.amt),
            })).collect::<Vec<_>>(),
        })
    }).collect();
    json!({ "list": rows })
}

/// EMIs: what each is and where it's paid from, how far along, and the next date.
fn emis(e: &Engine) -> Value {
    Value::Array(e.emi_model().into_iter().map(|x| {
        let done = x.done >= x.tenure;
        json!({
            "name": x.name, "card": x.on == "card",
            "sub": format!("{} · {} of {} paid{}", if x.on == "card" { format!("on {}", x.r#where) } else { format!("from {}", x.r#where) }, x.done, x.tenure,
                if done { String::new() } else { format!(" · {} left", money(x.left)) }),
            "text": amt(x.per),
            "pill": if done { "All paid".to_string() } else { x.next.as_ref().map(|n| format!("Next {}", time::fmt(n.d))).unwrap_or_else(|| format!("{} of {}", x.done, x.tenure)) },
            "progress": if x.tenure > 0 { x.done as f64 / x.tenure as f64 } else { 0.0 },
        })
    }).collect())
}

/// A payee's letter and colour (the same every time for the same payee).
fn letter(name: &str) -> (String, usize) {
    let h = name.to_lowercase().bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    (name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default(), h as usize % 8)
}
fn next_text(s: &Sub) -> (String, &'static str) {
    match s.next_in {
        n if n < 0 => (format!("Late · {}", time::fmt(s.next)), "warn"),
        0 => ("Today".into(), ""),
        1 => ("Tomorrow".into(), ""),
        _ => (time::fmt(s.next), ""),
    }
}
fn sub_row(x: &Sub) -> Value {
    let (l, hue) = letter(&x.name);
    let (next, tone) = next_text(x);
    json!({ "key": x.key, "name": x.name, "letter": l, "hue": hue, "detail": format!("Every {} · {}{}", x.every, x.on, if x.mine { " · added by you" } else { "" }),
        "text": amt(x.amt), "next": next, "tone": tone })
}

/// Subscriptions: a month and a year, each one and when it charges next, and the ones you took off the list.
fn subs(e: &Engine) -> Value {
    let s = e.subs_model();
    json!({
        "monthly": amt(s.monthly), "yearly": amt(s.yearly), "count": plural(s.list.len() as i64, "subscription"),
        "list": s.list.iter().map(sub_row).collect::<Vec<_>>(), "hidden": s.hidden.iter().map(sub_row).collect::<Vec<_>>(),
    })
}

/// One subscription's sheet.
pub fn sub(e: &Engine, k: &str) -> Value {
    let s = e.subs_model();
    let Some(x) = s.list.iter().chain(s.hidden.iter()).find(|x| x.key == k).cloned() else { return json!({ "gone": true }) };
    let hidden = s.hidden.iter().any(|h| h.key == k);
    let pill = match x.next_in { n if n < 0 => format!("Was due {}", time::fmt(x.next)), 0 => "Charges today".into(), 1 => "Charges tomorrow".into(), _ => format!("Next {}", time::fmt(x.next)) };
    let total: f64 = x.charges.iter().map(|c| c.1).sum();
    let (l, hue) = letter(&x.name);
    let note = if x.mine {
        if x.charges.is_empty() { "Added by you. No charges with this name found yet; they show here once Money sees them.".to_string() } else { "Added by you. The charges are the ones with this name at about this price.".into() }
    } else {
        format!("Found from the pattern: the same payee, about the same amount, {}. Paid {}{}.{}", match x.every { "month" => "every month".to_string(), e => format!("every {}", e) },
            if x.card.is_some() { "on " } else { "from " }, x.on, if x.auto { " By auto-debit." } else { "" })
    };
    json!({
        "key": x.key, "name": x.name, "letter": l, "hue": hue, "line": format!("Every {} · {}", x.every, x.on), "text": amt(x.amt),
        "pill": pill, "late": x.next_in < 0,
        "change": x.was.map(|w| format!("{} from {} on {}", if x.amt > w { "Went up" } else { "Went down" }, amt(w), x.since.map(time::fmt).unwrap_or_default())),
        "monthly": amt(x.monthly), "yearly": amt(x.monthly * 12.0), "paid": amt(total),
        "lateNote": if x.next_in < 0 { Value::from(format!("The charge due {} hasn't shown up yet. If you cancelled it, take it off the list; if it's still on, it may just be late.", time::fmt(x.next))) } else { Value::Null },
        "charges": x.charges.iter().map(|(d, a)| json!({ "title": format!("{} {}", time::fmt(*d), time::year(*d)), "text": exact_s(*a, "") })).collect::<Vec<_>>(),
        "note": note, "q": sub_payee(&x.name),
        // what you can do with it: yours (edit, remove), taken off (put back), found (edit as yours, take off)
        "mine": if x.mine { Value::from(x.key.trim_start_matches("mine|")) } else { Value::Null }, "hidden": hidden,
    })
}

/// The add or edit form for a subscription: "" (new), "<id>" (one you added), "found:<key>" (one Money found).
pub fn sub_form(e: &Engine, arg: &str) -> Value {
    let today = time::iso(e.today());
    let mut on: Vec<Value> = e.open_groups(None).into_iter().map(|g| { let n = e.card_short(&g); json!({ "value": g, "label": n }) }).collect();
    on.push(json!({ "value": "bank", "label": "Bank account" }));
    on.push(json!({ "value": "other", "label": "Other" }));
    let first_on = on.first().and_then(|o| o["value"].as_str()).unwrap_or("bank").to_string();
    let start: Option<(Option<String>, String, f64, String, String, String)> = if let Some(k) = arg.strip_prefix("found:") {
        e.subs_model().list.into_iter().find(|x| x.key == k).map(|x| (None, x.name, x.amt, x.every.to_string(), time::iso(x.next), x.card.unwrap_or_else(|| "bank".into())))
    } else if !arg.is_empty() {
        e.my_subs().into_iter().find(|m| m.id == arg).map(|m| (Some(m.id), m.name, m.amt, m.every, time::iso(m.first), m.on))
    } else { None };
    let found = arg.starts_with("found:");
    let editing = start.as_ref().map(|s| s.0.is_some()).unwrap_or(false);
    json!({
        "title": if editing || found { "Edit subscription" } else { "Add a subscription" },
        "button": if editing || found { "Save" } else { "Add subscription" },
        "found": found, "id": start.as_ref().and_then(|s| s.0.clone()),
        "name": start.as_ref().map(|s| s.1.clone()).unwrap_or_default(),
        "amount": start.as_ref().map(|s| format!("{}", round(s.2 * 100.0) / 100.0)).unwrap_or_default(),
        "every": start.as_ref().map(|s| s.3.clone()).unwrap_or_else(|| "month".into()),
        "first": start.as_ref().map(|s| s.4.clone()).unwrap_or(today.clone()),
        "on": start.as_ref().map(|s| s.5.clone()).unwrap_or(first_on),
        "everies": SUB_EVERY.iter().map(|x| json!({ "value": x.0, "label": cap(&format!("every {}", x.0)) })).collect::<Vec<_>>(),
        "ons": on, "today": today,
    })
}

/// Moving money to a goal: its name and this month's amount still to move.
pub fn goal_move(e: &Engine, gid: &str) -> Value {
    let today = time::iso(e.today());
    match e.goal_plan(&e.pay_cycle()).into_iter().find(|x| x.g.id == gid) {
        Some(p) => json!({ "id": gid, "name": p.g.name, "amount": format!("{}", round((p.funded - p.moved_now).max(0.0)) as i64), "today": today }),
        None => json!({ "gone": true, "today": today }),
    }
}

/// A goal's amount for this month (it runs from the 1st): what the plan suggests, what you set, and what the months after
/// it then ask for. The phone works out "then from next month" as you type, from still/moved/after.
pub fn goal_month(e: &Engine, gid: &str) -> Value {
    let Some(p) = e.goal_plan(&e.pay_cycle()).into_iter().find(|x| x.g.id == gid && !x.by_rule && x.emis.is_empty()) else { return json!({ "gone": true }) };
    let gm = e.goal_month();
    let month = time::ym_name(&time::ym_of(gm)).split(' ').next().unwrap_or("").to_string();
    let next_month = time::ym_name(&time::ym_add(&time::ym_of(gm), 1)).split(' ').next().unwrap_or("").to_string();
    let after = (p.months_left - 1).max(0);
    let by = p.due.map(time::fmt_y).unwrap_or_default();
    let note = if after == 0 { format!("{} is this goal's last month: {} reaches it by {}.", month, money(p.need), by) }
        else { format!("{} keeps {} on track for {}. Move less and the rest is shared over the {} after {}; move more and they ask for less.",
            money(p.need), p.g.name, by, plural(after as i64, "month"), month) };
    json!({
        "id": gid, "name": p.g.name, "month": month, "nextMonth": next_month,
        "amount": format!("{}", round(p.funded) as i64), "suggested": round(p.need), "suggestedText": money(p.need), "mine": p.mine,
        "moved": round(p.moved_now), "movedText": if p.moved_now >= 1.0 { format!("{} moved so far in {}.", money(p.moved_now), month) } else { String::new() },
        "still": round((p.g.target - p.saved).max(0.0)), "after": after, "note": note,
    })
}

/// Plan's changes. None: not one of these.
pub fn act(e: &mut Engine, name: &str, a: &Value) -> Option<Value> {
    let g = |k: &str| a.get(k).map(|v| match v { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() }).unwrap_or_default();
    let err = |m: String| Some(json!({ "error": m, "field": "" }));
    Some(match name {
        // a slider or the amount beside it (the phone sends the save only once your finger lifts)
        "plan" => {
            view(e, a);
            let v = a.get("v").and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
            if !v.is_finite() { return err("Enter an amount in rupees.".into()); }
            let k = g("k");
            if !["sal", "family", "sip", "ef"].contains(&k.as_str()) { return err(format!("no slider called {}", k)); }
            e.set_plan(&k, v);
            json!({ "toast": "" })
        }
        "planReset" => { view(e, a); e.reset_plan(); json!({ "toast": "Back to the plan" }) }
        "addGoal" => {
            let m = e.add_goal(&g("name"), &g("target"), &g("start"), &g("date"), &g("prio"));
            if !m.is_empty() { return err(m); }
            json!({ "toast": "Goal added" })
        }
        "delGoal" => { e.del_goal(&g("id")); json!({ "toast": "Goal removed" }) }
        "move" => {
            let id = g("goal");
            let was = e.goal_plan(&e.pay_cycle()).into_iter().find(|x| x.g.id == id).map(|x| !x.done).unwrap_or(false);
            let m = e.add_contrib(&id, &g("amount"), &g("date"));
            if !m.is_empty() { return err(m); }
            match e.goal_plan(&e.pay_cycle()).into_iter().find(|x| x.g.id == id) {
                Some(q) if q.done && was => json!({ "toast": format!("{}: goal reached", q.g.name) }),
                _ => json!({ "toast": "Moved" }),
            }
        }
        "delMove" => { e.del_contrib(&g("id")); json!({ "toast": "Move removed" }) }
        // how much you'll move to a goal this month ("" goes back to the plan's own amount)
        "setGoalMonth" => {
            let id = g("id");
            let amount = g("amount");
            let m = e.set_goal_month(&id, &amount);
            if !m.is_empty() { return err(m); }
            let month = time::ym_name(&time::ym_of(e.goal_month())).split(' ').next().unwrap_or("").to_string();
            match e.goal_plan(&e.pay_cycle()).into_iter().find(|x| x.g.id == id) {
                Some(q) if amount.trim().is_empty() => json!({ "toast": format!("Back to the plan's {}", money(q.funded)) }),
                Some(q) => json!({ "toast": format!("{}: {} for {}", month, money(q.funded), q.g.name) }),
                None => json!({ "toast": "Saved" }),
            }
        }
        "saveSub" => {
            let id = g("id");
            let m = e.save_sub(if id.is_empty() { None } else { Some(id.as_str()) }, &g("name"), &g("amount"), &g("every"), &g("first"), &g("on"));
            if !m.is_empty() { return err(m); }
            json!({ "toast": if id.is_empty() && !a.get("found").and_then(|v| v.as_bool()).unwrap_or(false) { "Subscription added" } else { "Subscription saved" } })
        }
        "delSub" => { e.del_sub(&g("id")); json!({ "toast": "Subscription removed" }) }
        "hideSub" => {
            let hide = a.get("hide").and_then(|v| v.as_bool()).unwrap_or(true);
            e.hide_sub(&g("key"), hide);
            json!({ "toast": if hide { "Taken off the list" } else { "Back on the list" } })
        }
        _ => return None,
    })
}
