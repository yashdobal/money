//! The sheets for one transaction: edit it (category, a payee rule, spent for someone else, paid back, a note), mark a
//! card payment reversed or refunded (and undo it), and add a payment the alerts missed.

use crate::kit::*;
use crate::state::*;
use dioxus::prelude::*;
use money_core::engine::{not_spending, Edit, Engine, CATS, IN_PICK};
use money_core::time;

const NOT_SPEND_PICK: [&str; 4] = ["Cash & transfers", "Investments", "Money in", "Refunds"];
const IN_CATS: [&str; 7] = ["Salary", "Money in", "Refunds", "Cash & transfers", "Investments", "Other income", "Other"];
fn spend_cats() -> Vec<&'static str> { CATS.iter().copied().filter(|c| !not_spending(c)).collect() }
fn close() { *SHEET.write() = None; }
fn fail(msg: String) { toast(msg, "alert"); }

/// "Tue 2 Dec 2026 · 6:53 pm"
fn when_of(x: &money_core::engine::Row) -> String {
    let d = { let (y, m) = time::ym_parts(&x.t.ym); time::local(y, m - 1, x.t.day) };
    let c = if x.untimed { String::new() } else { Engine::clock_of(x.t.ts) };
    format!("{} {}{}", time::fmt_d(d), x.t.ym.get(0..4).unwrap_or(""), if c.is_empty() { String::new() } else { format!(" · {}", c) })
}

/// Where a transaction came from: added by you, an SMS, or a bank email (with a link to open it in Gmail).
fn source_line(x: &money_core::engine::Row) -> Element {
    let id = x.t.id.as_str();
    let gmail = id.len() >= 12 && id.len() <= 20 && id.chars().all(|c| c.is_ascii_hexdigit());
    if x.man { return rsx! { div { class: "tx-src", "Added by you in the app" } }; }
    if x.t.sms { return rsx! { div { class: "tx-src", "From a bank SMS" } }; }
    if gmail {
        let url = format!("https://mail.google.com/mail/u/0/#all/{}", id);
        return rsx! { div { class: "tx-src", "From a bank email · " a { href: "{url}", target: "_blank", rel: "noopener", "open it" } } };
    }
    rsx! { div { class: "tx-src", "Saved as {id}" } }
}

#[component]
pub fn TxSheet(id: String) -> Element {
    let _ = VER();
    let x = eng(|e| e.all_tx().into_iter().find(|t| t.t.id == id));
    let Some(x) = x else { return rsx! { Note { "This transaction isn't here any more." } } };
    if x.reversed || x.t.refund_of.is_some() { return rsx! { RevSheet { id: id.clone() } }; }
    let (t, n, rule, notes_ok, data_in) = eng(|e| {
        let t = e.tx.iter().find(|y| y.id == id).cloned();
        let rule = t.as_ref().and_then(|t| e.rule_for(&t.desc));
        (t, e.note_of(&id).cloned().unwrap_or_default(), rule, e.notes_ok, e.data_in)
    });
    let is_pay = x.t.cat == "Card payment";
    // a payment from your bank: spending, a card bill, or money to your family
    let (fam_item, fam_title, fam_set, fam_always) = eng(|e| (e.family_item(), e.family_title(), !e.family.is_empty(), e.family_payee(&id)));
    let bank_out = x.t.kind == "bank" && x.t.dir != "in" && !x.man;
    let was = if is_pay { "card" } else if x.planned.as_deref() == Some(fam_item.as_str()) { "family" } else { "spend" };
    let mut what = use_signal(|| was.to_string());
    let mut fam_all = use_signal(move || fam_always);
    let rule_on = rule.as_ref().map(|r| r.1 == x.t.cat).unwrap_or(false);
    let x0 = x.clone();
    let mut cat = use_signal(|| x0.t.cat.clone());
    let mut card = use_signal(|| x0.pay_card.clone().unwrap_or_default());
    let mut always = use_signal(|| rule_on);
    let mut other = use_signal(|| n.for_someone_else);
    let mut back = use_signal(|| x0.paid_back);
    let (bf0, back_cards) = { let i = x0.t.id.clone(); eng(|e| (e.back_for(&i), e.back_cards(&i).iter().map(|k| opt(k, &e.card_short(k))).collect::<Vec<_>>())) };
    let mut back_for = use_signal(|| bf0);
    let n0 = n.note.clone();
    let mut note = use_signal(|| n0.clone());
    let mut fold = use_signal(|| NOT_SPEND_PICK.contains(&x0.t.cat.as_str()));
    let inn = x.t.dir == "in";
    let rev = if !x.man && x.t.kind == "card" && !inn { eng(|e| e.rev_info(&id)) } else { None };
    let cats: Vec<&str> = if inn { IN_CATS.to_vec() } else { spend_cats().into_iter().filter(|c| !c.contains("unknown") || *c == x.t.cat).collect() };
    let (title, extra) = nice(&x.t.desc);
    let payee = if title.chars().count() > 30 { format!("{}…", money_core::fmt::take(&title, 28)) } else { title.clone() };
    let groups: Vec<Opt> = eng(|e| e.group_order.iter().filter(|k| e.is_open(k, Some(x.t.ts)) || Some((*k).clone()) == x.pay_card).map(|k| opt(k, &e.card_short(k))).collect());
    let has_t = t.is_some();
    let (sid, xs) = (id.clone(), x.clone());
    let save = move |_| {
        let w = what();
        if w == "card" {
            let c = card();
            if c.is_empty() { return fail("Pick the card it paid.".into()); }
            if was == "family" { act(|e| e.set_family_tx(&sid, false, false)); }
            if Some(c.clone()) != xs.pay_card || !is_pay { act(|e| e.assign_payment(&sid, &c)); }
            close(); toast("Saved as a card bill payment", ""); return;
        }
        if w == "family" {
            act(|e| e.set_family_tx(&sid, true, fam_all()));
            close(); toast("Saved as money to your family", ""); return;
        }
        if was == "card" { act(|e| e.not_card_payment(&sid)); close(); toast("Saved", ""); return; }
        if was == "family" { act(|e| e.set_family_tx(&sid, false, false)); }
        let e = Edit { category: cat(), always: has_t && always(), rule_was: rule_on, for_other: other(), paid_back: back(), back_for: back_for(), note: if notes_ok { note() } else { n0.clone() } };
        let msg = act(|en| en.save_edit(&sid, &e));
        if !msg.is_empty() { return fail(msg); }
        close(); toast("Saved", "");
    };
    let did = id.clone();
    rsx! {
        div { class: "tx-head",
            CatIc { cat: x.t.cat.clone(), big: true }
            div { class: "grow",
                div { class: if inn { "tx-amt t-pos" } else { "tx-amt" }, {shown(&exact_s(x.t.amt, if inn { "in" } else { "out" }))} }
                div { class: "tx-when", "{when_of(&x)} · {x.t.account}" }
            }
        }
        div { class: "tx-payee", "{title}" }
        if !extra.is_empty() { div { class: "tx-when", "{extra}" } }
        {source_line(&x)}
        if bank_out {
            SubHead { text: "What was it?" }
            Chips { value: what(), onchange: move |v| what.set(v),
                options: { let mut o = vec![opt("spend", "Spending"), opt("card", "A card bill")]; if fam_set { o.push(opt("family", &format!("Money to {}", fam_title.to_lowercase()))); } o } }
        }
        if what() == "family" {
            div { style: "margin-top:12px",
                SwRow { title: format!("Always for {}", payee), detail: format!("every payment to them counts towards {}'s share, not your spending", fam_title.to_lowercase()), on: fam_all(), onchange: move |v| fam_all.set(v) }
            }
        } else if what() == "card" || (is_pay && !bank_out) {
            SubHead { text: "Which card did this pay?" }
            Chips { value: card(), onchange: move |v| card.set(v), options: if bank_out { groups } else { groups.into_iter().chain(std::iter::once(opt("none", "Not a card payment"))).collect::<Vec<_>>() } }
            if x.pay_confirmed { Note { "A confirmation email already says which card; pick only if it's wrong." } }
        } else {
            SubHead { text: "Category" }
            div { class: "chips",
                for c in cats.into_iter() {
                    Chip { key: "{c}", label: c, on: c == cat(), icon: cat_icon(c), hue: cat_hue(c), onclick: move |_| cat.set(c.to_string()) }
                }
                if !inn { Chip { label: "Not spending", dashed: true, icon: "down", onclick: move |_| fold.set(!fold()) } }
                if fold() && !inn {
                    for c in NOT_SPEND_PICK.into_iter() {
                        Chip { key: "n{c}", label: c, on: c == cat(), icon: cat_icon(c), hue: cat_hue(c), onclick: move |_| cat.set(c.to_string()) }
                    }
                }
            }
            if has_t {
                div { style: "margin-top:12px",
                    SwRow { title: format!("Always use this for {}", payee), detail: "saves a payee rule, for past and future payments", on: always(), onchange: move |v| always.set(v) }
                }
            }
        }
        if notes_ok && !inn && what() == "spend" { SwRow { title: "Spent for someone else", detail: "not your spending, and on a card bill it's left out of what you have to pay", on: other(), onchange: move |v| other.set(v) } }
        if has_t && inn && x.t.kind == "bank" { SwRow { title: "A friend paying me back", detail: "comes off your spending, like a refund", on: back(), onchange: move |v| back.set(v) } }
        // which spending it was for: a card's bill (it's then kept for that bill), or anything else (it's yours)
        if !back_cards.is_empty() && (if x.man { cat() == "Paid back" } else { inn && back() }) {
            SubHead { text: "What was it for?" }
            Chips { value: back_for(), onchange: move |v| back_for.set(v), options: std::iter::once(opt("", "Something else")).chain(back_cards.iter().cloned()).collect::<Vec<_>>() }
            Note { if back_for().is_empty() { "It's yours to spend. Pick a card only if it was for something on its bill." } else { "Kept for that card's bill, so it isn't counted as yours to spend." } }
        }
        if notes_ok { Field { label: "Note", value: note(), oninput: move |v| note.set(v), multiline: true, placeholder: "Anything to remember about it" } }
        if !notes_ok && data_in { Note { "Notes and \"spent for someone else\" need one database update first (see Settings)." } }
        if let Some(r) = rev { Reverse { id: id.clone(), account: x.t.account.clone(), amt: x.t.amt, on: r.on.clone(), billed: r.billed, matched: r.matched.as_ref().map(|m| (m.amt, m.ts)) } }
        div { class: "actions",
            if x.man { button { class: "btn b-ghost big danger", onclick: move |_| { act(|e| e.del_manual(&did)); close(); toast("Deleted", ""); }, "Delete" } }
            button { class: "btn b-solid big", onclick: save, "Save" }
        }
    }
}

/// A card payment that was reversed or refunded: mark it (or undo the mark). Before its bill closed it's dropped from
/// everything; after, the money comes back to the card today, off the next bill.
#[component]
fn Reverse(id: String, account: String, amt: f64, on: Option<String>, billed: bool, matched: Option<(f64, i64)>) -> Element {
    let (uid, mid, acc) = (id.clone(), id.clone(), account.clone());
    if let Some(on) = on {
        return rsx! {
            div { class: "rev-box",
                div { class: "rev-t", "Refunded · {time::parse_iso(&on).map(time::fmt).unwrap_or_default()}" }
                p { class: "rev-d", style: "color:var(--ink2);margin:2px 0 0", "It stays on the bill it was on, and {shown(&exact_s(amt, \"\"))} comes off your next {account} bill. It no longer counts as spending or earns points." }
                div { style: "margin-top:10px",
                    button { class: "btn b-ghost small", onclick: move |_| { act(|e| e.unreverse(&uid)); toast("Back as a normal payment", ""); }, "Undo: not refunded" }
                }
            }
        };
    }
    let mark = move |_| {
        let msg = act(|e| e.reverse(&mid));
        if !msg.is_empty() { return fail(msg); }
        close();
        toast_undo(if billed { format!("Marked as refunded: it comes off your next {} bill", acc) } else { "Marked as reversed: off the bill, your spending and points".to_string() }, "", Some(mid.clone()));
    };
    rsx! {
        div { style: "margin-top:16px",
            SubHead { text: "Reversed or refunded?" }
            if let Some((a, ts)) = matched { Note { {format!("A {} refund came back to this card on {}. If that was for this payment, it's already taken off and there's nothing to do.", shown(&exact_s(a, "")), time::fmt(ts))} } }
            button { class: "rev-mark", aria_label: "This payment was reversed or refunded", onclick: mark,
                div { class: "ic ic-alert", style: "width:34px;height:34px;border-radius:10px", Icon { name: "undo".to_string(), size: 18.0 } }
                div { class: "grow",
                    div { class: "rev-t t-alert", "This payment was reversed or refunded" }
                    div { class: "rev-d", if billed { "Its bill has closed, so the money comes off your next bill instead" } else { "Takes it off the card bill, your spending and points" } }
                }
            }
        }
    }
}

/// A reversed payment, or the refund you marked for one: what it means, and the way back.
#[component]
fn RevSheet(id: String) -> Element {
    let _ = VER();
    let x = eng(|e| e.all_tx().into_iter().find(|t| t.t.id == id));
    let Some(x) = x else { return rsx! {} };
    let orig = x.t.refund_of.as_ref().and_then(|o| eng(|e| e.all_tx().into_iter().find(|t| &t.t.id == o)));
    let (title, _) = nice(&orig.as_ref().map(|o| o.t.desc.clone()).unwrap_or(x.t.desc.clone()));
    let inn = x.t.dir == "in";
    let back_id = x.t.refund_of.clone().unwrap_or(x.t.id.clone());
    let text = if x.reversed {
        "You marked this payment as reversed, so it's left out of the card bill, your spending, Safe to spend and points. It stays here so you can undo it.".to_string()
    } else {
        format!("The refund you marked for this payment{}. It comes off the {} bill after it, as a refund email would.", orig.as_ref().map(|o| format!(" ({})", time::fmt(o.t.ts))).unwrap_or_default(), x.t.account)
    };
    rsx! {
        div { class: "tx-head",
            div { class: if x.reversed { "ic big ic-alert" } else { "ic big ic-info" }, Icon { name: "undo".to_string(), size: 22.0 } }
            div { class: "grow",
                div { class: if x.reversed { "tx-amt r-val gone" } else if inn { "tx-amt t-pos" } else { "tx-amt" }, {shown(&exact_s(x.t.amt, if inn { "in" } else { "out" }))} }
                div { class: "tx-when", "{when_of(&x)} · {x.t.account}" }
            }
        }
        div { class: "tx-payee", "{title}" }
        div { class: "out-line", "{text}" }
        div { class: "actions",
            button { class: "btn b-ghost big", onclick: move |_| { act(|e| e.unreverse(&back_id)); close(); toast("Back as a normal payment", ""); },
                if x.reversed { "It wasn't reversed" } else { "It wasn't refunded" } }
        }
    }
}

/// A payment from an SMS, before the bank's email (sms.rs).
#[component]
pub fn SmsSheet(id: String) -> Element {
    let _ = VER();
    let Some(x) = crate::sms::find(&id) else {
        return rsx! { h2 { class: "sheet-t", "From an SMS" } Note { "The bank's email has come in for this one, so it's in Activity now." } };
    };
    let counting = crate::sms::counting();
    let inn = x.dir == "in";
    let when = format!("{} · {}", time::fmt_d(x.ts), Engine::clock_of(x.ts));
    let (title, _) = nice(&x.desc);
    let (d1, d2) = (id.clone(), id.clone());
    rsx! {
        div { class: "tx-head",
            CatIc { cat: if inn { "Money in".to_string() } else { "Other".to_string() }, big: true }
            div { class: "grow",
                div { class: if inn { "tx-amt t-pos" } else { "tx-amt" }, {shown(&exact_s(x.amt, if inn { "in" } else { "out" }))} }
                div { class: "tx-when", "{when} · {x.account}" }
            }
        }
        div { class: "tx-payee", "{title}" }
        div { class: "tx-src", "From a bank SMS" }
        Note { {if counting { "It already counts in your figures (\"Count them straight away\" is on). When the bank's email for it comes in, the email takes its place, so it never counts twice." }
            else { "It shows here straight away; the bank's email usually follows within the hour, and then it counts in your figures. If no email ever comes for it (some banks don't send one), add it yourself." }} }
        p { class: "sms-body", "{x.body}" }
        div { class: "actions",
            button { class: "btn b-ghost big", onclick: move |_| { crate::sms::dismiss(&d1); close(); toast("Hidden", ""); }, "Not mine" }
            if !counting { button { class: "btn b-solid big", onclick: move |_| *SHEET.write() = Some(format!("add:{}", d2)), "Add it now" } }
        }
    }
}

/// Money in on a card: a bill payment from somewhere the emails don't cover (a payment, not spending), a refund, or
/// cashback (both come off what the card owes and off your spending).
const CARD_IN: [(&str, &str); 3] = [("Card payment", "Bill payment"), ("Refunds", "Refund"), ("Other income", "Cashback or other")];

/// Add money the alerts missed: out (a payment) or in (salary, from someone, paid back, a refund; on a card, a bill
/// payment, a refund or cashback). `sms`: filled in from that SMS payment (which then drops away).
#[component]
pub fn AddSheet(#[props(default)] sms: String) -> Element {
    let _ = VER();
    let pre = if sms.is_empty() { None } else { crate::sms::find(&sms) };
    let (today, yest, banks, groups) = eng(|e| {
        let t = e.today();
        (time::iso(t), time::iso(time::add_days(t, -1)), e.banks.iter().map(|b| (b.key.clone(), b.name.clone(), b.full.clone())).collect::<Vec<_>>(),
         e.open_groups(None).into_iter().map(|k| (k.clone(), e.card_short(&k))).collect::<Vec<_>>())
    });
    let first_bank = banks.first().map(|b| b.0.clone()).unwrap_or("cash".into());
    let pre_acct = pre.as_ref().and_then(|p| p.acct_key.clone());
    let pre_in = pre_acct.clone().filter(|k| banks.iter().any(|b| &b.0 == k) || groups.iter().any(|g| &g.0 == k));
    let second = pre_in.unwrap_or_else(|| if banks.len() > 1 { banks[1].0.clone() } else { first_bank.clone() });
    let card_keys: Vec<String> = groups.iter().map(|g| g.0.clone()).collect();
    let on_card = { let k = card_keys.clone(); move |v: &str| k.iter().any(|g| g == v) };
    let card0 = on_card(&second);
    let p0 = pre.clone();
    let mut dir = use_signal(move || p0.as_ref().map(|p| p.dir.clone()).unwrap_or_else(|| "out".to_string()));
    let p1 = pre.clone();
    let mut value = use_signal(move || p1.as_ref().map(|p| format!("{}", p.amt)).unwrap_or_default());
    let p2 = pre.clone();
    let mut desc = use_signal(move || p2.as_ref().map(|p| p.desc.clone()).unwrap_or_default());
    let mut cat = use_signal(|| "Food & dining".to_string());
    let fb = pre_acct.unwrap_or_else(|| first_bank.clone());
    let mut acct = use_signal(move || fb.clone());
    let mut kind = use_signal(move || if card0 { "Card payment" } else { "Salary" }.to_string());
    let mut into = use_signal(move || second.clone());
    let pre_day = pre.as_ref().map(|p| time::iso(p.ts));
    let pd = pre_day.clone();
    let (t0, y1) = (today.clone(), yest.clone());
    let mut when = use_signal(move || match &pd { Some(d) if *d != t0 => if *d == y1 { "yest".to_string() } else { "pick".to_string() }, _ => "today".to_string() });
    let y0 = pre_day.unwrap_or_else(|| yest.clone());
    let mut date = use_signal(move || y0.clone());
    let from_sms = sms.clone();
    let mut err = use_signal(|| (String::new(), String::new()));
    let ph = |k: &str| match k { "Salary" => "Salary from work", "Money in" => "Who sent it", "Paid back" => "A friend, for dinner", "Refunds" => "A shop's refund", _ => "What it's for" };
    let card_in = on_card(&into());
    let bill = card_in && kind() == "Card payment";
    let accts: Vec<Opt> = banks.iter().map(|b| opt(&b.0, &format!("{} (UPI)", b.1))).chain(groups.iter().map(|g| opt(&g.0, &g.1))).chain(std::iter::once(opt("cash", "Cash"))).collect();
    let intos: Vec<Opt> = banks.iter().map(|b| opt(&b.0, &b.2)).chain(groups.iter().map(|g| opt(&g.0, &g.1))).chain(std::iter::once(opt("cash", "Cash"))).collect();
    let card_name = groups.iter().find(|g| g.0 == into()).map(|g| g.1.clone()).unwrap_or_default();
    let (td, yd) = (today.clone(), yest.clone());
    let (cn, oc) = (card_name.clone(), on_card.clone());
    let save = move |_| {
        let v = money_core::engine::parse_float(&value());
        if !(v > 0.0) { err.set(("Enter the amount".into(), String::new())); return; }
        let inn = dir() == "in";
        let d = match when().as_str() { "today" => td.clone(), "yest" => yd.clone(), _ => date() };
        // a payment towards a card's bill is a payment to that card, not money in to spend
        if inn && oc(&into()) && kind() == "Card payment" {
            let g = into();
            let owed = |e: &money_core::Engine| e.all_cards().into_iter().find(|x| x.key == g).map(|x| x.billed_left).unwrap_or(0.0);
            let was = eng(|e| owed(e)) >= 0.5;
            let msg = act(|e| e.add_payment(&g, &d, &value()));
            if !msg.is_empty() { return fail(msg); }
            if !from_sms.is_empty() { crate::sms::dismiss(&from_sms); }
            let cleared = was && eng(|e| owed(e)) < 0.5;
            close();
            toast(if cleared { format!("{} bill paid in full", cn) } else { format!("{} payment to {} recorded", rup(v), cn) }, "");
            return;
        }
        let pick = if oc(&into()) { &CARD_IN[..] } else { &IN_PICK[..] };
        let words = { let w = desc().trim().to_string(); if !w.is_empty() || !inn { w } else { pick.iter().find(|q| q.0 == kind()).map(|q| if q.0 == "Other income" && oc(&into()) { "Cashback" } else { q.1 }).unwrap_or("Money in").to_string() } };
        if words.is_empty() { err.set((String::new(), "Say what it was for".into())); return; }
        let msg = if inn { act(|e| e.add_manual(&words, &value(), &kind(), &d, &into(), "in")) } else { act(|e| e.add_manual(&words, &value(), &cat(), &d, &acct(), "")) };
        if !msg.is_empty() { return fail(msg); }
        if !from_sms.is_empty() { crate::sms::dismiss(&from_sms); }
        close();
        toast(if inn { format!("Added {} in", rup(v)) } else { format!("Added {}", rup(v)) }, "");
    };
    let oc2 = on_card.clone();
    let inn = dir() == "in";
    rsx! {
        h2 { class: "sheet-t", "Add a payment" }
        Seg { full: true, value: dir(), onchange: move |v| dir.set(v), options: vec![opt("out", "Money out"), opt("in", "Money in")] }
        Field { big: true, prefix: "₹", value: value(), numeric: true, placeholder: "0", label: "Amount (₹)", error: err().0, oninput: move |t| { value.set(t); err.set(Default::default()); } }
        if !(inn && bill) {
            Field { label: if inn { "From / what for" } else { "What for" }, value: desc(), placeholder: if inn { if card_in && kind() == "Other income" { "Cashback" } else { ph(&kind()) } } else { "Auto to office" }, error: err().1,
                oninput: move |t| { desc.set(t); err.set(Default::default()); } }
        }
        if !inn {
            SubHead { text: "Category" }
            Chips { value: cat(), onchange: move |v| cat.set(v), options: spend_cats().into_iter().filter(|c| !c.contains("unknown")).map(cat_opt).collect::<Vec<_>>() }
            SubHead { text: "Paid with" }
            Chips { value: acct(), onchange: move |v| acct.set(v), options: accts }
        } else {
            SubHead { text: "Received in" }
            Chips { value: into(), onchange: move |v: String| {
                // the kinds differ for a card: keep the one picked when it fits, else the first that does
                let (now_card, k) = (oc2(&v), kind());
                if now_card && !CARD_IN.iter().any(|q| q.0 == k) { kind.set("Card payment".into()); }
                if !now_card && !IN_PICK.iter().any(|q| q.0 == k) { kind.set("Salary".into()); }
                into.set(v);
            }, options: intos }
            SubHead { text: "What is it" }
            Chips { value: kind(), onchange: move |v| kind.set(v), options: (if card_in { &CARD_IN[..] } else { &IN_PICK[..] }).iter().map(|(v, l)| Opt { v: v.to_string(), label: l.to_string(), icon: cat_icon(v), hue: cat_hue(v).into() }).collect::<Vec<_>>() }
            if bill { Note { "A payment towards the {card_name} bill, from somewhere these emails don't cover. A payment from your bank account is found by itself." } }
            else if card_in { Note { "Money back on {card_name} comes off what the card owes, and off your spending." } }
            else { Note { "A salary added here counts as that month's salary, and money into a bank goes into its balance." } }
        }
        SubHead { text: "When" }
        Chips { value: when(), onchange: move |v| when.set(v), options: vec![opt("today", "Today"), opt("yest", "Yesterday"), opt("pick", "Pick a date")] }
        if when() == "pick" { Field { label: "Date", kind: "date", value: date(), max: today.clone(), oninput: move |v| date.set(v) } }
        div { class: "actions", button { class: "btn b-solid big", onclick: save, Icon { name: "plus".to_string(), size: 20.0 } span { style: "margin-left:6px", if bill && inn { "Record payment" } else if inn { "Add money in" } else { "Add payment" } } } }
    }
}
