//! The last forms for the phone: a transaction's details (category, rule, notes, a card bill, money to family, reversed
//! or refunded), adding and editing a card, salary & fixed payments, your banks and cards (and bringing in a setup),
//! and "Where you stand" with the bank balance history. The website's sheets (rust/app/src/txsheets.rs, cards.rs,
//! plan.rs, settings.rs, sheets.rs) worked out as JSON with the same words; the phone lays them out.
use money_core::engine::rulebook::rulebook;
use money_core::engine::{jnum, not_spending, parse_float, CardEdit, Edit, Engine, Row as Tx, CATS};
use money_core::fmt::{exact_s, money, nice, round};
use money_core::time::{self, Ms};
use serde_json::{json, Value};

use crate::views::{amt, rup};

/// An amount with its sign, as the website shows it: "out" −, "in" +, "plus" by its sign.
fn amt_s(n: f64, sign: &str) -> String {
    let v = n.abs();
    let sg = match sign {
        "out" => if v >= 0.5 { "−" } else { "" },
        "in" => if v >= 0.5 { "+" } else { "" },
        "plus" => if n < 0.0 && v >= 0.5 { "−" } else if v >= 0.5 { "+" } else { "" },
        _ => if n < 0.0 && v >= 0.5 { "−" } else { "" },
    };
    format!("{}{}", sg, rup(v))
}

fn s(a: &Value, k: &str) -> String { a.get(k).map(|v| match v { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() }).unwrap_or_default() }
fn b(a: &Value, k: &str) -> bool { a.get(k).and_then(|v| v.as_bool()).unwrap_or(false) }
fn opt(v: &str, l: &str) -> Value { json!({ "value": v, "label": l }) }
fn row(title: impl Into<String>, detail: impl Into<String>, text: impl Into<String>, tone: &str) -> Value {
    json!({ "title": title.into(), "detail": detail.into(), "text": text.into(), "tone": tone })
}
fn digits(t: &str, n: usize) -> String { t.chars().filter(|c| c.is_ascii_digit()).take(n).collect() }

/* ================= a transaction ================= */

const NOT_SPEND_PICK: [&str; 4] = ["Cash & transfers", "Investments", "Money in", "Refunds"];
const IN_CATS: [&str; 7] = ["Salary", "Money in", "Refunds", "Cash & transfers", "Investments", "Other income", "Other"];

/// "Tue 2 Dec 2026 · 6:53 pm"
fn when_of(x: &Tx) -> String {
    let d = { let (y, m) = time::ym_parts(&x.t.ym); time::local(y, m - 1, x.t.day) };
    let c = if x.untimed { String::new() } else { Engine::clock_of(x.t.ts) };
    format!("{} {}{}", time::fmt_d(d), x.t.ym.get(0..4).unwrap_or(""), if c.is_empty() { String::new() } else { format!(" · {}", c) })
}
fn find(e: &Engine, id: &str) -> Option<Tx> { e.all_tx().into_iter().find(|t| t.t.id == id) }

/// One transaction's sheet: what it is, and everything you can change about it.
pub fn tx(e: &Engine, id: &str) -> Value {
    let Some(x) = find(e, id) else { return json!({ "gone": true }) };
    let inn = x.t.dir == "in";
    let head = |title: &str| json!({ "cat": x.t.cat, "amount": exact_s(x.t.amt, if inn { "in" } else { "out" }), "tone": if inn { "pos" } else { "" },
        "when": format!("{} · {}", when_of(&x), x.t.account), "title": title });
    // a reversed payment, or the refund you marked for one: what it means, and the way back
    if x.reversed || x.t.refund_of.is_some() {
        let orig = x.t.refund_of.as_ref().and_then(|o| find(e, o));
        let (title, _) = nice(&orig.as_ref().map(|o| o.t.desc.clone()).unwrap_or(x.t.desc.clone()));
        let text = if x.reversed {
            "You marked this payment as reversed, so it's left out of the card bill, your spending, Safe to spend and points. It stays here so you can undo it.".to_string()
        } else {
            format!("The refund you marked for this payment{}. It comes off the {} bill after it, as a refund email would.", orig.as_ref().map(|o| format!(" ({})", time::fmt(o.t.ts))).unwrap_or_default(), x.t.account)
        };
        return json!({ "id": id, "mode": "rev", "head": head(&title), "gone": x.reversed, "text": text,
            "back": x.t.refund_of.clone().unwrap_or(x.t.id.clone()), "button": if x.reversed { "It wasn't reversed" } else { "It wasn't refunded" } });
    }
    let t = e.tx.iter().find(|y| y.id == id).cloned();
    let rule = t.as_ref().and_then(|t| e.rule_for(&t.desc));
    let n = e.note_of(id).cloned().unwrap_or_default();
    let is_pay = x.t.cat == "Card payment";
    let fam_item = e.family_item();
    let fam_title = e.family_title();
    let bank_out = x.t.kind == "bank" && x.t.dir != "in" && !x.man;
    let was = if is_pay { "card" } else if x.planned.as_deref() == Some(fam_item.as_str()) { "family" } else { "spend" };
    let rule_on = rule.as_ref().map(|r| r.1 == x.t.cat).unwrap_or(false);
    let (title, extra) = nice(&x.t.desc);
    let payee = if title.chars().count() > 30 { format!("{}…", money_core::fmt::take(&title, 28)) } else { title.clone() };
    let mut whats = vec![opt("spend", "Spending"), opt("card", "A card bill")];
    if !e.family.is_empty() { whats.push(opt("family", &format!("Money to {}", fam_title.to_lowercase()))); }
    let mut groups: Vec<Value> = e.group_order.iter().filter(|k| e.is_open(k, Some(x.t.ts)) || Some((*k).clone()) == x.pay_card).map(|k| opt(k, &e.card_short(k))).collect();
    if x.pay_other.is_some() || e.pay_info.ask.contains_key(id) { groups.push(opt("other", "A card not in Money")); }
    if !bank_out { groups.push(opt("none", "Not a card payment")); }
    let cats: Vec<Value> = if inn { IN_CATS.iter().map(|c| opt(c, c)).collect() }
        else { CATS.iter().filter(|c| !not_spending(c) && (!c.contains("unknown") || **c == x.t.cat)).map(|c| opt(c, c)).collect() };
    let rid = x.t.id.as_str();
    let gmail = rid.len() >= 12 && rid.len() <= 20 && rid.chars().all(|c| c.is_ascii_hexdigit());
    let source = if x.man { "Added by you in the app".to_string() } else if x.t.sms { "From a bank SMS".into() } else if gmail { "From a bank email".into() } else { format!("Saved as {}", rid) };
    let rev = if !x.man && x.t.kind == "card" && !inn { e.rev_info(id) } else { None };
    let rev = rev.map(|r| match r.on {
        Some(on) => json!({ "on": true, "title": format!("Refunded · {}", time::parse_iso(&on).map(time::fmt).unwrap_or_default()),
            "text": format!("It stays on the bill it was on, and {} comes off your next {} bill. It no longer counts as spending or earns points.", exact_s(x.t.amt, ""), x.t.account) }),
        None => json!({ "on": false, "billed": r.billed,
            "matched": r.matched.map(|m| format!("A {} refund came back to this card on {}. If that was for this payment, it's already taken off and there's nothing to do.", exact_s(m.amt, ""), time::fmt(m.ts))),
            "detail": if r.billed { "Its bill has closed, so the money comes off your next bill instead" } else { "Takes it off the card bill, your spending and points" } }),
    });
    json!({
        "id": id, "mode": "edit", "head": head(&title), "extra": extra, "source": source,
        "gmail": if gmail && !x.man && !x.t.sms { format!("https://mail.google.com/mail/u/0/#all/{}", rid) } else { String::new() },
        "inn": inn, "bankOut": bank_out, "isPay": is_pay, "what": was, "whats": whats,
        "famAll": e.family_payee(id), "famAllTitle": format!("Always for {}", payee),
        "famAllDetail": format!("every payment to them counts towards {}'s share, not your spending", fam_title.to_lowercase()),
        "card": x.pay_card.clone().unwrap_or(if x.pay_other.is_some() { "other".to_string() } else { String::new() }), "cards": groups, "payConfirmed": x.pay_confirmed,
        "cat": x.t.cat, "cats": cats, "notSpend": if inn { vec![] } else { NOT_SPEND_PICK.iter().map(|c| opt(c, c)).collect::<Vec<_>>() },
        "folded": NOT_SPEND_PICK.contains(&x.t.cat.as_str()),
        "canRule": t.is_some(), "always": rule_on, "alwaysTitle": format!("Always use this for {}", payee),
        "notesOk": e.notes_ok, "forOther": n.for_someone_else, "canPaidBack": t.is_some() && inn && x.t.kind == "bank", "paidBack": x.paid_back,
        // money paid back: for a card you'd spent on for someone, or (unless you say so) anything else
        "backFor": e.back_for(id), "backCards": std::iter::once(opt("", "Something else")).chain(e.back_cards(id).iter().map(|k| opt(k, &e.card_short(k)))).collect::<Vec<_>>(),
        "note": n.note, "notesNeedUpdate": !e.notes_ok && e.data_in,
        "rev": rev, "canDelete": x.man,
    })
}

/// Saving a transaction's sheet (the website's TxSheet save): a card bill, money to family, or its category and notes.
fn tx_save(e: &mut Engine, a: &Value) -> Value {
    let id = s(a, "id");
    let Some(x) = find(e, &id) else { return json!({ "error": "This transaction isn't here any more.", "field": "" }) };
    let is_pay = x.t.cat == "Card payment";
    let fam_item = e.family_item();
    let was = if is_pay { "card" } else if x.planned.as_deref() == Some(fam_item.as_str()) { "family" } else { "spend" };
    let w = s(a, "what");
    if w == "card" {
        let c = s(a, "card");
        if c.is_empty() { return json!({ "error": "Pick the card it paid.", "field": "card" }); }
        if was == "family" { e.set_family_tx(&id, false, false); }
        if Some(c.clone()) != x.pay_card || !is_pay { e.assign_payment(&id, &c); }
        return json!({ "toast": if c == "none" { "Saved: not a card payment" } else { "Saved as a card bill payment" } });
    }
    if w == "family" {
        e.set_family_tx(&id, true, b(a, "famAll"));
        return json!({ "toast": "Saved as money to your family" });
    }
    if was == "card" { e.not_card_payment(&id); return json!({ "toast": "Saved" }); }
    if was == "family" { e.set_family_tx(&id, false, false); }
    let has_t = e.tx.iter().any(|y| y.id == id);
    let rule_on = e.tx.iter().find(|y| y.id == id).and_then(|t| e.rule_for(&t.desc)).map(|r| r.1 == x.t.cat).unwrap_or(false);
    let n0 = e.note_of(&id).map(|n| n.note.clone()).unwrap_or_default();
    let ed = Edit { category: s(a, "cat"), always: has_t && b(a, "always"), rule_was: rule_on, for_other: b(a, "forOther"), paid_back: b(a, "paidBack"), back_for: s(a, "backFor"),
        note: if e.notes_ok { s(a, "note") } else { n0 } };
    let m = e.save_edit(&id, &ed);
    if !m.is_empty() { return json!({ "error": m, "field": "" }); }
    json!({ "toast": "Saved" })
}

/* ================= cards ================= */

/// The banks you can pick for a new card, and the start of their cards' ids in the rules book.
const BANKS: [(&str, &str); 9] = [("Axis", "axis-"), ("HDFC", "hdfc-"), ("ICICI", "icici-"), ("SBI", "sbi-"), ("HSBC", "hsbc-"), ("Kotak", "kotak-"),
    ("IDFC FIRST", "idfc-"), ("Amex", "amex-"), ("Other", "")];
const NETS: [&str; 5] = ["Visa", "Mastercard", "RuPay", "Amex", "Diners"];
/// The cards the rules book knows for a bank: (id, name).
fn known_cards(prefix: &str) -> Vec<(String, String)> {
    if prefix.is_empty() { return vec![]; }
    let rb = rulebook();
    rb.rew_cards.iter().filter(|c| c.id.starts_with(prefix))
        .map(|c| (c.id.clone(), rb.trip_card(c.trip.as_deref().unwrap_or(&c.id)).map(|t| t.name.clone()).or(c.name.clone()).unwrap_or_else(|| c.id.clone())))
        .collect()
}
fn prefix_of(issuer: &str) -> &'static str {
    BANKS.iter().find(|b| !b.1.is_empty() && issuer.trim().to_lowercase().starts_with(&b.0.to_lowercase())).map(|b| b.1).unwrap_or("")
}

/// Adding a card: the banks, the cards each bank has in the rules book, the networks.
pub fn add_card_form() -> Value {
    let known: serde_json::Map<String, Value> = BANKS.iter().map(|(bk, p)| (bk.to_string(), Value::Array(known_cards(p).iter().map(|(id, n)| opt(id, n)).collect()))).collect();
    json!({ "banks": BANKS.iter().map(|b| opt(b.0, b.0)).collect::<Vec<_>>(), "known": known, "nets": NETS.iter().map(|n| opt(n, n)).collect::<Vec<_>>() })
}

/// The next bill and its due date for a bill day and days to pay, from today: (bill, due).
fn next_bill(today: Ms, stmt_day: i32, due_after: i32) -> (Ms, Ms) {
    let t = time::parts(today);
    let at = |y: i32, m: i32| { let last = time::parts(time::local(y, m + 1, 1) - time::DAY).d; time::local(y, m, stmt_day.min(last)) };
    let this = at(t.y, t.m);
    let bill = if this >= time::sod(today) { this } else if t.m == 11 { at(t.y + 1, 0) } else { at(t.y, t.m + 1) };
    (bill, time::add_days(bill, due_after))
}
/// "Next bill on 15 Dec, due 4 Jan." for a bill day and days to pay as typed (empty when they don't make sense), and
/// the first bill for a new card on that day.
pub fn next_bill_text(e: &Engine, a: &Value) -> Value {
    let sd: i32 = s(a, "stmt").trim().parse().unwrap_or(0);
    let da: i32 = s(a, "due").trim().parse().unwrap_or(0);
    let today = e.today();
    let text = if (1..=31).contains(&sd) && (5..=35).contains(&da) { let (bl, d) = next_bill(today, sd, da); format!("Next bill on {}, due {}.", time::fmt(bl), time::fmt(d)) } else { String::new() };
    json!({ "first": if (1..=31).contains(&sd) { time::iso(next_bill(today, sd, 20).0) } else { String::new() },
        "text": text })
}

/// Editing a card: what it is now, and the choices.
pub fn edit_card(e: &Engine, g: &str) -> Value {
    let Some(c) = e.card_edit_of(g) else { return json!({ "gone": true }) };
    let today = e.today();
    let known = known_cards(prefix_of(&c.issuer));
    let mut cats: Vec<Value> = known.iter().map(|(id, n)| opt(id, n)).collect();
    if !cats.is_empty() || !c.catalog.is_empty() { cats.push(opt("", "Not listed")); }
    if !c.catalog.is_empty() && !known.iter().any(|k| k.0 == c.catalog) { cats.insert(0, opt(&c.catalog, &c.catalog)); }
    let mut nets: Vec<Value> = NETS.iter().map(|n| opt(&n.to_lowercase(), n)).collect();
    if !c.net.is_empty() && !NETS.iter().any(|n| n.to_lowercase() == c.net.to_lowercase()) { nets.push(opt(&c.net.to_lowercase(), &c.net)); }
    json!({
        "g": g, "name": c.name, "issuer": c.issuer, "catalog": c.catalog, "catalogs": if cats.len() > 1 { cats } else { vec![] },
        "stmt": c.stmt_day.to_string(), "due": c.due_after.to_string(), "limit": c.limit.map(|l| format!("{}", l)).unwrap_or_default(),
        "net": c.net.to_lowercase(), "nets": nets, "numbers": c.numbers, "first": c.first_stmt, "hadFirst": !c.first_stmt.is_empty(),
        "firstAuto": !c.first_stmt.is_empty() && c.first_stmt == time::iso(next_bill(today, c.stmt_day, c.due_after).0),
        "closed": c.closed, "closedText": time::parse_iso(&c.closed).map(|d| format!("closed on {}", time::fmt(d))).unwrap_or_default(), "today": time::iso(today),
    })
}

/* ================= salary & fixed payments ================= */

const PCT: [&str; 4] = ["offer.pf", "rule.savings", "rule.ef", "rule.family"];
const DATES: [&str; 4] = ["offer.pfCapFrom", "offer.firstPayday", "rule.from", "rule.billsFrom"];

/// Salary & fixed payments: your pay, the payslip, your split, fixed payments (the website's SalarySheet).
pub fn salary(e: &Engine) -> Value {
    let (take, r, o) = (e.regular_take_home(), e.rule.clone(), e.offer.clone());
    let inc = e.settings.inc.unwrap_or(0.0);
    let spend_pct = 1.0 - r.savings - r.ef - r.family;
    let pf_line = if o.pf_cap < o.pf * o.basic {
        let from = time::parse_iso(&o.pf_cap_from).map(time::fmt).unwrap_or_default();
        format!("{}; {} before)", if o.pf_cap <= 0.0 { format!(" (no PF from {}", from) } else { format!(" (PF {} from {}", money(o.pf_cap), from) }, money(o.pf * o.basic))
    } else { String::new() };
    let c = e.cfg_now();
    let num = |path: &str| -> String {
        let mut it = path.splitn(2, '.');
        let (x, y) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        let v = c.get(x).and_then(|o| o.get(y));
        if DATES.contains(&path) { return v.and_then(|v| v.as_str()).unwrap_or("").to_string(); }
        v.and_then(|v| v.as_f64()).map(|n| if PCT.contains(&path) { format!("{}", round(n * 1000.0) / 10.0) } else { format!("{}", n) }).unwrap_or_default()
    };
    let paths = ["offer.gross", "offer.basic", "offer.pf", "offer.pt", "offer.ptFeb", "offer.pfCap", "offer.pfCapFrom", "offer.allow", "offer.firstPayday", "offer.stipend",
        "rule.from", "rule.savings", "rule.ef", "rule.family", "rule.efCapX", "rule.billsFrom"];
    let values: serde_json::Map<String, Value> = paths.iter().map(|p| (p.to_string(), Value::from(num(p)))).collect();
    let days: Vec<Value> = vec![opt("0", "Last working day"), opt("31", "Last day of the month")].into_iter().chain((1..=30).map(|i| opt(&i.to_string(), &time::ordinal(i)))).collect();
    let fam = e.family_title();
    json!({
        "inc": e.settings.inc.map(|i| format!("{}", i)).unwrap_or_default(), "payDay": e.settings.pay_day.to_string(), "days": days,
        "joined": e.settings.joined, "buffer": format!("{}", e.settings.buffer), "values": values, "family": fam,
        "familyLabel": format!("{} (%)", fam), "familyOn": r.family_on, "familyOnLabel": format!("{} goes on", fam),
        "take": format!("Take-home: {} a month before income tax{}", money(take), pf_line), "useTake": (take - inc).abs() >= 1.0,
        "yours": format!("Yours to spend: {}%{}", round(spend_pct * 1000.0) / 10.0, if spend_pct < 0.0 { " · the shares add up to more than 100%" } else { "" }),
        "yoursTone": if spend_pct < 0.0 { "alert" } else { "" },
        "fixed": e.planned.iter().enumerate().map(|(i, p)| json!({ "i": i, "name": p.name,
            "detail": format!("{} · {}", time::parse_iso(&p.due).map(time::fmt).unwrap_or_default(), if p.from == "savings" { "savings share first" } else { "off the top" }),
            "text": amt_s(p.amt, "out") })).collect::<Vec<_>>(),
        "today": time::iso(e.today()),
    })
}

/* ================= your banks and cards ================= */

/// A setup from a link or pasted text: JSON, or JSON in base64url.
fn decode_setup(t: &str) -> Option<Value> {
    let t = t.trim();
    if t.is_empty() { return None; }
    if let Ok(v) = serde_json::from_str::<Value>(t) { return Some(v); }
    let mut bits: u32 = 0; let mut n = 0; let mut out = Vec::new();
    for c in t.chars() {
        let v = match c { 'A'..='Z' => c as u32 - 65, 'a'..='z' => c as u32 - 71, '0'..='9' => c as u32 + 4, '+' | '-' => 62, '/' | '_' => 63, '=' => break, _ => return None };
        bits = (bits << 6) | v; n += 6;
        if n >= 8 { n -= 8; out.push((bits >> n) as u8); bits &= (1 << n) - 1; }
    }
    serde_json::from_slice(&out).ok()
}
fn list_of(p: &Value) -> Vec<Value> {
    let st = |v: Option<&Value>| v.and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut out: Vec<Value> = p.get("banks").and_then(|b| b.as_array()).cloned().unwrap_or_default().iter()
        .map(|bk| { let f = st(bk.get("full")); json!({ "kind": "bank", "key": st(bk.get("key")), "title": if f.is_empty() { st(bk.get("name")) } else { f }, "detail": "bank account" }) }).collect();
    let re = regex::Regex::new(r"\s*·\d{4}").unwrap();
    if let Some(o) = p.get("groups").and_then(|g| g.as_object()) {
        for (k, g) in o {
            let short = { let x = st(g.get("short")); if x.is_empty() { k.clone() } else { x } };
            let closed = st(g.get("closed"));
            out.push(json!({ "kind": "card", "key": k, "title": re.replace_all(&short, "").to_string(),
                "detail": format!("{}bill on the {}, due {} days later", if closed.is_empty() { String::new() } else { format!("closed {} · ", closed) },
                    time::ordinal(g.get("stmtDay").and_then(|x| x.as_f64()).unwrap_or(1.0) as i32), g.get("dueAfter").and_then(|x| x.as_f64()).filter(|x| *x != 0.0).unwrap_or(20.0) as i32) }));
        }
    }
    out
}
/// Your banks and cards; with `text` (pasted, or a setup link's), what that setup holds instead.
pub fn setup(e: &Engine, a: &Value) -> Value {
    let text = s(a, "text");
    if !text.trim().is_empty() {
        let Some(x) = decode_setup(&text).filter(|x| x.get("profile").map(|p| p.is_object()).unwrap_or(false)) else {
            return json!({ "incoming": true, "bad": "That isn't a Money setup." });
        };
        let plan = x.get("cfg").map(|c| c.get("offer").is_some() || c.get("rule").is_some() || c.get("planned").is_some()).unwrap_or(false);
        let p = &x["profile"];
        let fam = p.get("family").and_then(|f| f.as_str()).unwrap_or("");
        return json!({ "incoming": true, "list": list_of(p), "family": if fam.is_empty() { String::new() } else { format!("Family share goes to {}", fam) },
            "note": format!("This sets your banks and cards{}. It's saved to your account, so your other devices get it too.", if plan { ", and fills in the salary figures you haven't set yet" } else { "" }) });
    }
    let list = list_of(&e.profile);
    json!({ "incoming": false, "list": list, "has": !list_of(&e.profile).is_empty() })
}

/* ================= where you stand ================= */

/// "Where you stand": your bank balance less every card and what this month's salary still has to send.
pub fn net(e: &Engine) -> Value {
    let c = e.all_cards();
    let Some(n) = e.net_model(&c) else { return json!({ "none": "Set your bank balance first." }) };
    let mut rows = vec![row("In the bank", "tracked from alerts", amt(n.b.bal), "")];
    if n.billed >= 0.5 { rows.push(row("Card bills", "billed, not paid yet", amt_s(n.billed, "out"), "")); }
    if n.unbilled >= 0.5 { rows.push(row("Spent on cards since the statement", "on the next bills", amt_s(n.unbilled, "out"), "")); }
    if n.back >= 0.5 { rows.push(row("Back from others", "spent for someone else", amt_s(n.back, "in"), "pos")); }
    for r in n.owe.iter().chain(n.owe_next.iter()) { rows.push(row(format!("Still to send: {}", r.name), "", amt_s(r.left, "out"), "")); }
    let next = n.next.as_ref().map(|x| vec![
        row(format!("Salary {}", time::fmt(x.mp.cyc.p0)), format!("{} · {}", x.status, x.basis), amt_s(x.mp.amt, "in"), "pos"),
        row("Then", "after its split, card bills already counted", amt(x.then), ""),
    ]);
    json!({ "lead": "Your bank balance less every card and what this month's salary still has to send.", "rows": rows,
        "total": amt(n.now), "totalTone": if n.now < 0.0 { "alert" } else { "" }, "next": next })
}

/// The bank balance day by day (the last 120 days) and the salaries, bills and balances you set.
pub fn bank(e: &Engine) -> Value {
    let Some(h) = e.balance_history() else { return json!({ "none": "Set your bank balance first." }) };
    let n = h.pts.len();
    let pts: Vec<Value> = h.pts[n.saturating_sub(120)..].iter().map(|(d, v)| json!([d, round(*v)])).collect();
    let mut marks = h.marks.clone(); marks.sort_by(|a, b| b.d.cmp(&a.d)); marks.truncate(12);
    json!({ "now": amt(h.now), "pts": pts,
        "marks": marks.iter().map(|m| row(m.title.clone(), time::fmt_d(m.d), if m.kind == "set" { amt(m.amt) } else { amt_s(m.amt, "plus") }, if m.kind == "salary" { "pos" } else { "" })).collect::<Vec<_>>() })
}

/* ================= the changes ================= */

pub fn act(e: &mut Engine, name: &str, a: &Value) -> Option<Value> {
    Some(match name {
        "txSave" => tx_save(e, a),
        "delTx" => { e.del_manual(&s(a, "id")); json!({ "toast": "Deleted" }) }
        "reverse" => {
            let id = s(a, "id");
            let billed = e.rev_info(&id).map(|r| r.billed).unwrap_or(false);
            let acct = find(e, &id).map(|x| x.t.account).unwrap_or_default();
            let m = e.reverse(&id);
            if !m.is_empty() { return Some(json!({ "error": m, "field": "" })); }
            json!({ "toast": if billed { format!("Marked as refunded: it comes off your next {} bill", acct) } else { "Marked as reversed: off the bill, your spending and points".to_string() } })
        }
        "unreverse" => { e.unreverse(&s(a, "id")); json!({ "toast": "Back as a normal payment" }) }
        "addCard" => {
            let bank = s(a, "bank");
            let issuer = if bank == "Other" { s(a, "other").trim().to_string() } else { bank };
            let l = s(a, "limit").trim().to_string();
            let limit = if l.is_empty() { None } else { Some(parse_float(&l)) };
            let name = s(a, "name");
            let m = e.add_card(&name, &issuer, &digits(&s(a, "last4"), 4), &s(a, "net"), s(a, "stmt").trim().parse().unwrap_or(0), s(a, "due").trim().parse().unwrap_or(0),
                &s(a, "catalog"), b(a, "isNew"), limit);
            if !m.is_empty() { return Some(json!({ "error": m, "field": "" })); }
            json!({ "toast": format!("{} added", name.trim()) })
        }
        "editCard" => {
            let l = s(a, "limit").trim().to_string();
            let mut numbers: Vec<String> = a.get("numbers").and_then(|n| n.as_array()).map(|n| n.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let more = digits(&s(a, "more"), 4);
            if !more.is_empty() { numbers.push(more); }
            let ed = CardEdit { name: s(a, "name"), issuer: s(a, "issuer"), stmt_day: s(a, "stmt").trim().parse().unwrap_or(0), due_after: s(a, "due").trim().parse().unwrap_or(0),
                net: s(a, "net"), catalog: s(a, "catalog"), limit: if l.is_empty() { None } else { Some(parse_float(&l)) }, first_stmt: s(a, "first"), closed: s(a, "closed"), numbers };
            let m = e.edit_card(&s(a, "g"), &ed);
            if !m.is_empty() { return Some(json!({ "error": m, "field": "" })); }
            json!({ "toast": format!("{} saved", ed.name.trim()) })
        }
        "setSalary" => {
            let (k, v) = (s(a, "k"), s(a, "v"));
            match k.as_str() {
                "inc" | "payDay" | "buffer" | "joined" => e.set_setting(&k, &v),
                "rule.familyOn" => e.set_cfg_field(&k, Value::from(v)),
                p if DATES.contains(&p) => { if !time::is_iso(&v) { return Some(json!({ "error": "Pick a date.", "field": k })); } e.set_cfg_field(p, Value::from(v)) }
                p if p.starts_with("offer.") || p.starts_with("rule.") => {
                    let n = parse_float(&v);
                    if !n.is_finite() || n < 0.0 { return Some(json!({ "error": "Enter a number.", "field": k })); }
                    e.set_cfg_field(p, if PCT.contains(&p) { Value::from(n / 100.0) } else { jnum(n) })
                }
                _ => return Some(json!({ "error": "That can't be set.", "field": k })),
            }
            json!({ "toast": "Saved" })
        }
        "useTakeHome" => { e.use_take_home(); json!({ "toast": "Take-home updated" }) }
        "clearSalary" => { e.reset_cfg(); json!({ "toast": "Cleared" }) }
        "addFixed" => {
            let m = e.add_planned(&s(a, "name"), &s(a, "amount"), &s(a, "due"), &s(a, "n"), &s(a, "from"));
            if !m.is_empty() { return Some(json!({ "error": m, "field": "" })); }
            json!({ "toast": "Added" })
        }
        "delFixed" => { e.del_planned(a.get("i").and_then(|i| i.as_u64()).unwrap_or(u64::MAX) as usize); json!({ "toast": "Removed" }) }
        "importSetup" => {
            let Some(x) = decode_setup(&s(a, "text")) else { return Some(json!({ "error": "That isn't a Money setup.", "field": "" })) };
            let m = e.import_setup(&x);
            if !m.is_empty() { return Some(json!({ "error": m, "field": "" })); }
            json!({ "toast": "Your banks and cards are saved" })
        }
        _ => return None,
    })
}
