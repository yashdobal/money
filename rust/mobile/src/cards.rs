//! Cards & bills for the phone: the website's Cards page (rust/app/src/cards.rs) worked out as JSON. The phone lays it
//! out; the figures, words and rules (where a bill stands, the card's colours, the best card today) are the same.
use money_core::engine::wallet::{carrying, face_map, float_days, limit_of, standing, FACES};
use money_core::engine::{CardState, Engine};
use money_core::fmt::{exact_s, plural, round};
use money_core::time::{self, Ms, DAY};
use serde_json::{json, Value};

use crate::views::amt;

fn when_due(d: i32) -> String {
    match d { d if d < 0 => format!("{} late", plural(-d as i64, "day")), 0 => "due today".into(), 1 => "due tomorrow".into(), d => format!("due in {} days", d) }
}

/// A card's face: its name and where its bill stands across the top, what's on it, its digits and network, its colours.
fn face(e: &Engine, c: &CardState, faces: &std::collections::HashMap<String, usize>) -> Value {
    let st = standing(c);
    let p = e.profile.get("groups").and_then(|g| g.get(&c.key));
    let i = e.group_order.iter().position(|k| *k == c.key).unwrap_or(0);
    let (g, ink) = FACES[faces.get(&c.key).copied().unwrap_or(i % 8)];
    let net = p.and_then(|p| p.get("net")).map(|v| match v { Value::String(s) => s.to_uppercase(), Value::Null => String::new(), x => x.to_string() }).unwrap_or_default();
    let nums = c.members.iter().filter_map(|m| e.card_cfg.get(m).map(|x| x.last4.clone())).collect::<Vec<_>>().join(" · ");
    let issuer = &c.cfg.issuer;
    json!({
        "key": c.key, "name": c.cfg.short, "short": e.card_short(&c.key),
        "label": if issuer.is_empty() { "On the card".to_string() } else { format!("{} · on the card", issuer) },
        "owed": amt(c.owed), "badge": st.badge.0, "tone": st.badge.1, "nums": nums, "net": net, "colors": g, "ink": ink,
    })
}

/// The Cards page: payments that need their card, bills to pay now, cards not used lately, the summary, the best card
/// to use today, and every card.
pub fn cards(e: &mut Engine) -> Value {
    e.resolve_payments();
    let cards = e.all_cards();
    let today = e.today();
    let now = e.now();
    let faces = face_map(e);
    // payments that left a bank like a card bill, with no email saying which card
    let recent: Vec<_> = e.pay_info.unresolved.iter().filter(|t| t.ts > now - 60 * DAY).collect();
    let unmatched: Vec<Value> = recent[recent.len().saturating_sub(5)..].iter().map(|t| json!({
        "id": t.id, "title": t.desc, "detail": format!("{} {}{}", time::fmt(t.ts), time::year(t.ts), e.pay_info.ask.get(&t.id).map(|n| format!(" · its email says card ·{}", n)).unwrap_or_default()), "text": exact_s(t.amt, ""),
        "choices": e.open_groups(Some(t.ts)).into_iter().map(|k| json!({ "key": k, "label": e.card_short(&k) }))
            .chain(e.pay_info.ask.contains_key(&t.id).then(|| json!({ "key": "other", "label": "A card not in Money" }))).collect::<Vec<_>>(),
    })).collect();
    let mut due: Vec<(&CardState, i32)> = cards.iter().filter(|c| standing(c).owe && c.due_in <= 3).map(|c| (c, c.due_in)).collect();
    due.sort_by_key(|d| d.1);
    let tx = e.all_tx();
    let mut idle: Vec<(String, String, i32)> = vec![];
    for c in &cards {
        if c.pre_first { continue; }
        let last = tx.iter().filter(|x| x.card.as_deref() == Some(c.key.as_str()) && x.t.dir == "out" && x.t.ts > 0).map(|x| x.t.ts).max();
        if let Some(l) = last { let d = time::days(l, today); if (30..3660).contains(&d) { idle.push((c.key.clone(), e.card_short(&c.key), d)); } }
    }
    idle.sort_by(|a, b| b.2.cmp(&a.2));

    // the summary
    let mut owing: Vec<&CardState> = cards.iter().filter(|c| !c.pre_first && c.billed_left >= 0.5).collect();
    owing.sort_by_key(|c| c.due_in);
    let to_pay: f64 = owing.iter().map(|c| c.billed_left).sum();
    let since: f64 = cards.iter().map(|c| c.unbilled_left).sum();
    let lims: Vec<(f64, f64)> = cards.iter().filter_map(|c| limit_of(e, &c.key).map(|l| (c.owed, l))).collect();
    let (used, cap) = (lims.iter().map(|x| x.0).sum::<f64>(), lims.iter().map(|x| x.1).sum::<f64>());
    let pct = if cap > 0.0 { Some(round(used / cap * 100.0) as i64) } else { None };
    let late = owing.iter().find(|c| c.due_in < 0);
    let line = if let Some(l) = late { format!("{} is overdue: pay it first.", e.card_short(&l.key)) }
        else if let Some(n) = owing.first() { format!("Next: {}, {} ({})", e.card_short(&n.key), when_due(n.due_in), time::fmt(n.c.due)) }
        else { "Nothing due until the next statements close.".into() };
    let limit = match pct {
        None => json!({ "value": "Add limits", "tone": "pos", "sub": "to see how much you use", "add": cards.first().map(|c| c.key.clone()) }),
        Some(p) => json!({ "value": format!("{}%", p), "tone": if p <= 30 { "pos" } else if p <= 90 { "warn" } else { "alert" },
            "sub": if lims.len() < cards.len() { "of the cards with a limit" } else { "under 30% is the usual advice" }, "add": null }),
    };
    // the best card today: the one whose bill you'd pay latest
    let mut ok: Vec<(&CardState, i32)> = cards.iter().filter(|c| !carrying(c)).map(|c| (c, float_days(today, c))).collect();
    ok.sort_by(|a, b| b.1.cmp(&a.1));
    let best = if cards.len() > 1 && !ok.is_empty() {
        let (b, d) = ok[0];
        let strip = regex::Regex::new(r" ·\d+$").unwrap();
        json!({ "key": b.key, "name": e.card_short(&b.key), "detail": format!("Spend today, pay by {}: {} days interest-free", time::fmt(b.c.next_due), d),
            "rest": ok[1..].iter().map(|(c, d)| json!({ "key": c.key, "label": format!("{} · {} days", strip.replace(&e.card_short(&c.key), ""), d) })).collect::<Vec<_>>() })
    } else { Value::Null };
    json!({
        "unmatched": unmatched,
        "due": due.iter().map(|(c, d)| json!({ "key": c.key, "name": e.card_short(&c.key), "when": when_due(*d) })).collect::<Vec<_>>(),
        "idle": idle.iter().map(|(k, n, d)| json!({ "key": k, "name": n, "when": format!("{}d ago", d) })).collect::<Vec<_>>(),
        "summary": {
            "head": if owing.is_empty() { "Card bills".to_string() } else { format!("To pay on {}", plural(owing.len() as i64, "bill")) },
            "allPaid": owing.is_empty(), "value": round(to_pay), "text": amt(to_pay), "late": late.is_some(), "line": line,
            "since": amt(since), "limit": limit,
        },
        "best": best,
        "cards": cards.iter().map(|c| face(e, c, &faces)).collect::<Vec<_>>(),
    })
}

/// Everything about one card: its face and back, what's left of the limit (or what's on it), the one line that
/// matters, the billing cycle as a line with today on it, the limit in use, and what's been spent since the bill.
pub fn card(e: &mut Engine, g: &str) -> Value {
    e.resolve_payments();
    let Some(c) = e.all_cards().into_iter().find(|x| x.key == g) else { return json!({ "error": "This card isn't in Money any more." }) };
    let faces = face_map(e);
    let today = e.today();
    let st = standing(&c);
    let lim = limit_of(e, g);
    let used = c.billed_left.max(0.0) + c.unbilled_left.max(0.0);
    let pct = |v: f64, l: f64| (v / l).clamp(0.0, 1.0);
    let top = match lim {
        Some(l) => json!({ "label": "Remaining limit", "text": amt((l - used).max(0.0)), "pill": format!("{}% used", round(used / l * 100.0) as i64), "pillTone": "",
            "bar": pct(used, l).max(0.015), "left": format!("{} used", amt(used)), "right": format!("of {}", amt(l)) }),
        None => json!({ "label": "On the card", "text": amt(c.owed), "pill": st.badge.0, "pillTone": st.badge.1, "bar": null }),
    };

    // the one line that matters
    let mut notes: Vec<Value> = vec![];
    let (head, head_tone, line, line_tone);
    if st.overdue {
        let late_from = time::add_days(st.due, 3);
        head = format!("Pay {} now", amt(c.billed_left)); head_tone = "alert";
        line = format!("It was due {} ({} ago).", time::fmt(st.due), plural(-c.due_in as i64, "day")); line_tone = "alert";
        notes.push(json!({ "tone": "", "text": if time::days(late_from, today) > 0 {
            "It's more than 3 days late, so the bank can now charge a late fee and report it to the credit bureaus. Interest runs from each purchase date until it's paid.".to_string()
        } else {
            format!("Banks can charge a late fee or report it only after 3 days past the due date: pay by {} to avoid both. Paid it from somewhere these emails don't cover? Record it.", time::fmt(late_from))
        } }));
    } else if st.owe {
        head = format!("Pay {} by {}", amt(c.billed_left), time::fmt(st.due)); head_tone = "";
        let left = match c.due_in { 0 => "Due today".to_string(), 1 => "1 day left".into(), d => format!("{} days left", d) };
        let paid = if c.to_billed >= 0.5 { format!(" · {} of {} paid", exact_s(c.to_billed, ""), exact_s(c.billed, "")) } else { String::new() };
        line = format!("{}{}", left, paid); line_tone = if c.due_in <= 1 { "alert" } else if c.due_in <= 5 { "warn" } else { "soft" };
        if c.prev_unpaid >= 0.5 { notes.push(json!({ "tone": "alert", "text": format!("Includes {} still unpaid from the {} bill.", exact_s(c.prev_unpaid, ""), time::fmt(c.c.prev_stmt)) })); }
        if let Some(m) = c.min_due.filter(|m| *m != 0.0) {
            notes.push(json!({ "tone": "soft", "text": format!("Minimum {}. Paying only the minimum keeps the card in good standing, but interest then runs on every purchase and new ones lose their interest-free days.", money_core::fmt::money(m)) }));
        }
    } else {
        head = if c.pre_first { format!("First bill on {}", time::fmt(c.c.next_stmt)) } else if c.billed < 0.5 && c.prev_unpaid < 0.5 { format!("Nothing billed on {}", time::fmt(c.c.stmt)) } else { "Bill paid in full ✓".into() };
        head_tone = if c.pre_first { "" } else { "pos" };
        line = if c.pre_first { format!("Due {}", time::fmt(c.c.next_due)) } else { format!("Next bill {}, due {}", time::fmt(c.c.next_stmt), time::fmt(c.c.next_due)) };
        line_tone = "soft";
        if c.credit > 0.5 { notes.push(json!({ "tone": "pos", "text": format!("{} paid ahead sits as credit on the card.", exact_s(c.credit, "")) })); }
    }

    // the billing cycle as a line: this bill → its due date → the next bill → its due date, with today on it
    let a = c.c.stmt.min(st.due) as f64;
    let b = c.c.next_due as f64;
    let x = |d: Ms| ((d as f64 - a) / (b - a)).clamp(-0.02, 1.02);
    let bill_tone = if c.pre_first { "soft" } else if st.overdue { "alert" } else if st.owe { if c.due_in <= 5 { "warn" } else { "ink" } } else { "pos" };
    let marks = [
        (c.c.stmt, false, if c.pre_first { "Cycle" } else { "Bill" }, ""),
        (st.due, true, if st.owe { "Due" } else { "Was due" }, bill_tone),
        (c.c.next_stmt, false, "Next bill", ""),
        (c.c.next_due, true, "Due", ""),
    ];
    let timeline = json!({
        "marks": marks.iter().map(|(d, top, l, t)| json!({ "x": x(*d), "top": top, "label": l, "date": time::fmt(*d), "tone": t })).collect::<Vec<_>>(),
        "bill": [x(c.c.stmt).min(x(st.due)), x(c.c.stmt).max(x(st.due))], "billTone": bill_tone,
        "next": [x(c.c.next_stmt), x(c.c.next_due).max(x(c.c.next_stmt))],
        "today": x(today).clamp(0.0, 1.0),
        "note": if carrying(&c) { "Today: new spending on this card starts charging interest until the old bill is fully paid.".to_string() }
            else { format!("Today: spend on this card and you pay it by {}, {} days interest-free.", time::fmt(c.c.next_due), float_days(today, &c)) },
    });

    // the limit in use
    let limit_bar = lim.map(|l| {
        let (billed, since) = (c.billed_left.max(0.0), c.unbilled_left.max(0.0));
        let p = round((billed + since) / l * 100.0) as i64;
        json!({ "title": format!("Using {}% of the limit", p), "tone": if p <= 30 { "pos" } else if p <= 90 { "warn" } else { "alert" },
            "word": if p <= 30 { "healthy" } else if p <= 90 { "above 30%" } else { "near the limit" },
            "billed": pct(billed, l), "since": pct(since, l).min(1.0 - pct(billed, l)),
            "legs": [format!("billed, unpaid {}", amt(billed)), format!("since the bill {}", amt(since)), format!("available {}", amt((l - billed - since).max(0.0)))] })
    });

    // what's on the card since the bill, by category (the top four, then everything else)
    let from = if c.pre_first { Ms::MIN } else { c.c.stmt + DAY - 1 };
    let mut by: Vec<(String, f64)> = vec![];
    for x in e.all_tx() {
        if x.card.as_deref() == Some(c.key.as_str()) && x.t.dir == "out" && x.t.ts > from {
            match by.iter_mut().find(|b| b.0 == x.t.cat) { Some(b) => b.1 += x.t.amt, None => by.push((x.t.cat.clone(), x.t.amt)) }
        }
    }
    by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let tot: f64 = by.iter().map(|b| b.1).sum();
    let rest: f64 = by.iter().skip(4).map(|b| b.1).sum();
    let mut parts: Vec<(String, f64)> = by.into_iter().take(4).collect();
    if rest > 0.0 { parts.push(("Everything else".into(), rest)); }
    let cycle = if parts.is_empty() { Value::Null } else { json!({
        "head": if c.pre_first { "Spent so far".to_string() } else { format!("Spent since {}", time::fmt(c.c.stmt)) }, "text": amt(tot),
        "parts": parts.iter().map(|(k, v)| json!({ "name": k, "share": v / tot, "pct": format!("{}%", round(v / tot * 100.0) as i64), "text": amt(*v) })).collect::<Vec<_>>(),
    }) };

    let edit = c.source == "alerts" || c.source == "you";
    let mut back = face(e, &c, &faces);
    back["stmtDay"] = json!(format!("{} of the month", time::ordinal(c.cfg.stmt_day)));
    back["dueDay"] = json!(time::ordinal(time::date(c.c.due)));
    back["limit"] = json!(lim.map(amt).unwrap_or_else(|| "not set".into()));
    json!({
        "key": c.key, "name": e.card_short(g), "face": back, "top": top,
        "toPay": amt(c.billed_left.max(0.0)), "since": amt(c.unbilled_left.max(0.0)),
        "owe": st.owe, "overdue": st.overdue, "canEditBill": edit, "hasOverride": c.has_override, "hasLimit": lim.is_some(),
        "action": { "head": head, "headTone": head_tone, "line": line, "lineTone": line_tone, "notes": notes },
        "timeline": timeline, "limitBar": limit_bar, "cycle": cycle,
        "source": if c.pre_first { String::new() } else { format!("Bill {}.", Engine::source_note(&c)) },
    })
}

/// A card's payments: what's been paid to it and how each was found; a found one you can say was something else, and
/// one you entered you can take off.
pub fn payments(e: &mut Engine, g: &str) -> Value {
    e.resolve_payments();
    let Some(c) = e.all_cards().into_iter().find(|x| x.key == g) else { return json!({ "error": "This card isn't in Money any more." }) };
    let pays = e.card_payments(&c);
    let note = if pays.is_empty() { "No payments to this card found yet. Record one if you paid from somewhere these emails don't cover.".to_string() }
        else if c.billed >= 0.5 { format!("{} paid towards the {} bill.", exact_s(c.to_billed, ""), time::fmt(c.c.stmt)) } else { "Every payment found for this card.".into() };
    json!({
        "name": e.card_short(g), "note": note,
        "rows": pays.into_iter().map(|(p, how, off, bt)| {
            let undo = if p.kind == "inferred" || (p.kind == "confirmed" && p.tx_id.is_some()) { json!({ "act": "notPayment", "id": p.tx_id.clone().unwrap_or_default(), "label": "That bank debit was something else" }) }
                else if p.kind == "manual" { json!({ "act": "delPayment", "id": p.id, "label": "Remove payment" }) } else { Value::Null };
            let soft = !bt.is_empty();
            let detail = [how, off, bt].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            json!({ "title": format!("{} {}", time::fmt(p.ts), time::year(p.ts)), "soft": soft, "detail": detail, "text": exact_s(p.amt, ""), "undo": undo })
        }).collect::<Vec<_>>(),
    })
}

/// What the card's small sheets start with: record a payment, the limit, the statement total.
pub fn card_forms(e: &mut Engine, g: &str) -> Value {
    e.resolve_payments();
    let Some(c) = e.all_cards().into_iter().find(|x| x.key == g) else { return json!({ "error": "This card isn't in Money any more." }) };
    let short = c.cfg.short.clone();
    let lim = limit_of(e, g);
    json!({
        "name": e.card_short(g), "today": time::iso(e.today()),
        "pay": { "note": format!("For {}, if you paid from somewhere these emails don't cover.", short),
                 "amount": if c.billed_left >= 0.5 { format!("{}", round(c.billed_left * 100.0) / 100.0) } else { String::new() } },
        "limit": { "note": format!("The credit limit on {}, from the bank's app or statement. It shows how much of it you're using; banks and credit bureaus look at that, and under 30% is the usual advice.{}", short,
                       if short.to_lowercase().contains("add-on") { " On an add-on card the limit is shared with the main card, so enter the limit you see on yours." } else { "" }),
                   "amount": lim.map(|l| format!("{}", l)).unwrap_or_default(), "has": lim.is_some() },
        "stmt": { "note": format!("Alerts added up to {} for the {} statement. If the bank's statement says otherwise, enter its total due.", exact_s(c.billed_alerts, ""), time::fmt(c.c.stmt)),
                  "amount": if c.has_override { format!("{}", c.billed) } else { String::new() }, "has": c.has_override, "okey": c.okey },
    })
}

/// The card actions (the website's card sheets). `a` names the card ("card") and what's needed for each.
pub fn act(e: &mut Engine, name: &str, a: &Value) -> Option<Value> {
    let g = |k: &str| a.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let card = g("card");
    let short = || e.groups.get(&card).map(|x| x.short.clone()).unwrap_or_default();
    Some(match name {
        "assign" => {
            let (tx, to) = (g("tx"), card.clone());
            if to == "none" { e.not_card_payment(&tx); json!({ "toast": "Marked as not a card payment" }) }
            else if to == "other" { e.assign_payment(&tx, "other"); json!({ "toast": "Marked as a card that isn't in Money" }) }
            else { let n = e.card_short(&to); e.assign_payment(&tx, &to); json!({ "toast": format!("Matched to {}", n) }) }
        }
        "pay" => {
            let sh = short();
            let owed = |e: &Engine| e.all_cards().into_iter().find(|x| x.key == card).map(|x| x.billed_left).unwrap_or(0.0);
            let was = owed(e) >= 0.5;
            let msg = e.add_payment(&card, &g("date"), &g("amount"));
            if !msg.is_empty() { return Some(json!({ "error": msg, "field": "" })); }
            e.resolve_payments();
            json!({ "toast": if was && owed(e) < 0.5 { format!("{} bill paid in full", sh) } else { "Payment recorded".into() } })
        }
        "limit" => {
            let k = format!("limit|{}", card);
            if g("amount").is_empty() { e.set_override(&k, None); json!({ "toast": "Limit removed" }) } else {
                let n = money_core::engine::parse_float(&g("amount"));
                if !(n >= 1000.0) || n > 1e8 { return Some(json!({ "error": "Enter the limit in rupees, like 200000.", "field": "amount" })); }
                e.set_override(&k, Some(Value::from(round(n) as i64)));
                json!({ "toast": "Limit saved" })
            }
        }
        "stmt" => {
            let msg = e.set_statement(&g("okey"), &g("amount"));
            if !msg.is_empty() { return Some(json!({ "error": msg, "field": "amount" })); }
            json!({ "toast": "Saved" })
        }
        "unstmt" => { e.clear_statement(&g("okey")); json!({ "toast": "Using the alerts' total" }) }
        "notPayment" => { e.not_card_payment(&g("id")); json!({ "toast": "That debit no longer counts as a card payment" }) }
        "delPayment" => { e.del_payment(&g("id")); json!({ "toast": "Payment removed" }) }
        _ => return None,
    })
}
