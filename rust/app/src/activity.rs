//! Activity: search, filters, and every transaction, a card for each day. On a laptop: the payments as a table (payee,
//! category, account, amount), with what's in the list (spent, money in, the top categories) beside it.

use crate::kit::*;
use crate::state::*;
use dioxus::prelude::*;
use money_core::engine::{Engine, Row as Tx};
use money_core::time;

const FILTERS: [(&str, &str); 6] = [("all", "All"), ("out", "Money out"), ("in", "Money in"), ("cards", "Cards"), ("bank", "Bank"), ("edited", "Edited by you")];

/// The transactions Activity shows for these filters and this search.
pub fn tx_matches(e: &Engine, p: &ActParams, q: &str) -> Vec<Tx> {
    let f = if p.f.is_empty() { "all" } else { p.f.as_str() };
    let q = q.trim().to_lowercase();
    let num: String = q.chars().filter(|c| !matches!(c, '₹' | ',') && !c.is_whitespace()).collect();
    let num_ok = !num.is_empty() && { let mut it = num.splitn(2, '.'); let a = it.next().unwrap(); let b = it.next(); !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.map(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit())).unwrap_or(true) };
    let dd = if p.d.is_empty() { None } else { time::parse_iso(&p.d) };
    e.all_tx().into_iter().filter(|x| {
        let t = &x.t;
        match f {
            "out" if t.dir != "out" => return false,
            "in" if t.dir != "in" => return false,
            "cards" if t.kind != "card" => return false,
            "bank" if t.kind != "bank" || x.man => return false,
            "edited" if !(x.man || x.noted || x.ruled || x.reversed || x.refunded.is_some() || t.refund_of.is_some()) => return false,
            _ => {}
        }
        if !p.cat.is_empty() && t.cat != p.cat { return false; }
        if !p.card.is_empty() && x.card.as_deref() != Some(p.card.as_str()) { return false; }
        if !p.acct.is_empty() && t.account != p.acct { return false; }
        if !p.m.is_empty() && t.ym != p.m { return false; }
        if let Some(d) = dd { if !(t.ym == time::ym_of(d) && t.day == time::date(d)) { return false; } }
        if !q.is_empty() {
            let hay = format!("{} {} {} {}", t.desc, t.cat, x.note.clone().unwrap_or_default(), t.account).to_lowercase();
            let amt_hit = num_ok && (format!("{}", money_core::fmt::round(t.amt) as i64).contains(&num) || format!("{:.2}", t.amt).contains(&num));
            if !hay.contains(&q) && !amt_hit { return false; }
        }
        true
    }).collect()
}

/// Choose a filter. The card picked under Cards goes when you leave Cards (and no card has bank payments).
fn pick_filter(v: String) {
    let mut a = ACT.write();
    let f = if v == "all" { String::new() } else { v };
    if f != a.f && (a.f == "cards" || f == "bank") { a.card.clear(); }
    a.f = f;
}

/// Under the Cards filter: all your cards, or just one.
#[component]
fn CardPick(cards: Vec<(String, String)>, value: String, onpick: EventHandler<()>) -> Element {
    let options: Vec<Opt> = std::iter::once(opt("", "All cards")).chain(cards.iter().map(|(g, n)| opt(g, n))).collect();
    rsx! { div { class: "act-cards", Chips { scroll: true, small: true, value, options, onchange: move |v: String| { onpick.call(()); ACT.write().card = v; } } } }
}

/// Where a payment was made, short: the card's account, or the bank's name.
pub fn acct_short(e: &Engine, x: &Tx) -> String {
    if let Some(c) = &x.card { return e.card_short(c); }
    e.bank_of(&x.t.account).map(|b| b.name.clone()).unwrap_or_else(|| x.t.account.clone())
}

/// What a row says besides the payee: for a card bill, which card it paid; then anything else about it (from an SMS,
/// reversed, refunded, for someone else, a note …).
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

/// One transaction as a row: payee, where and what, and anything you changed about it.
#[component]
pub fn TxRow(x: Tx) -> Element {
    let _ = VER();
    let (title, extra) = nice(&x.t.desc);
    let (paid, more) = eng(|e| flags(e, &x, extra));
    let mut bits = vec![eng(|e| acct_short(e, &x))];
    bits.push(paid.unwrap_or_else(|| x.t.cat.clone()));
    bits.extend(more);
    let inn = x.t.dir == "in";
    let cat = if inn && x.t.cat == "Money in" { "Money in".to_string() } else { x.t.cat.clone() };
    let id = x.t.id.clone();
    let uncounted = !(x.t.counted || inn);
    rsx! {
        Row { icon: rsx! { CatIc { cat } }, title, detail: bits.join(" · "), value: amt_s(x.t.amt, if inn { "in" } else { "out" }), tone: if inn { "pos".to_string() } else { String::new() },
            sub: if x.untimed { String::new() } else { Engine::clock_of(x.t.ts) }, uncounted, onclick: move |_| *SHEET.write() = Some(format!("{}:{}", if x.t.sms { "sms" } else { "tx" }, id)) }
    }
}

/// One transaction as a table line (a laptop): payee (with its time and anything about it), category, account,
/// amount. Lit while its panel is open.
#[component]
fn TxLine(x: Tx, on: bool) -> Element {
    let _ = VER();
    let (title, extra) = nice(&x.t.desc);
    let (acct, (paid, mut bits)) = eng(|e| (acct_short(e, &x), flags(e, &x, extra)));
    if let Some(p) = paid { bits.insert(0, p); }
    let clock = if x.untimed { String::new() } else { Engine::clock_of(x.t.ts) };
    if !clock.is_empty() { bits.insert(0, clock); }
    let inn = x.t.dir == "in";
    let cat = if inn && x.t.cat == "Money in" { "Money in".to_string() } else { x.t.cat.clone() };
    let hue = cat_hue(&cat);
    let id = x.t.id.clone();
    let uncounted = !(x.t.counted || inn);
    let cls = format!("txt-row{}{}", if on { " on" } else { "" }, if uncounted { " uncounted" } else { "" });
    let detail = bits.join(" · ");
    rsx! {
        button { class: "{cls}", onclick: move |_| *SHEET.write() = Some(format!("{}:{}", if x.t.sms { "sms" } else { "tx" }, id)),
            span { class: "c-payee",
                CatIc { cat: cat.clone() }
                span { class: "p-main", span { class: "p-t", title: "{title}", "{title}" } if !detail.is_empty() { span { class: "p-d", title: "{detail}", "{detail}" } } }
            }
            span { class: "c-cat", i { style: "background:{hue}" } span { "{cat}" } }
            span { class: "c-acct", "{acct}" }
            span { class: if inn { "c-amt t-pos" } else { "c-amt" }, {shown(&amt_s(x.t.amt, if inn { "in" } else { "out" }))} }
        }
    }
}

/// Beside the table: what the list holds (spent, money in) and its biggest categories; a category narrows the list.
#[component]
fn ListSummary(n: usize, spend: f64, inn: f64, cats: Vec<(String, f64)>) -> Element {
    let top = cats.first().map(|c| c.1).unwrap_or(1.0).max(1.0);
    rsx! {
        section { class: "panel k-w list-sum",
            div { class: "panel-head", h2 { "In this list" } div { class: "grow" } span { class: "avg", "{plural(n as i64, \"payment\")}" } }
            div { class: "ls-figs",
                div { span { "Spent" } b { {shown(&amt(spend))} } }
                div { span { "Money in" } b { class: "t-pos", {shown(&amt(inn))} } }
            }
            if !cats.is_empty() {
                h3 { class: "sub-h", "By category" }
                div { class: "ls-cats",
                    for (name, v) in cats.into_iter() {
                        button { key: "{name}", class: "ls-cat", title: "Show only {name}", onclick: { let n = name.clone(); move |_| ACT.write().cat = n.clone() },
                            CatIc { cat: name.clone() }
                            span { class: "grow",
                                span { class: "ls-row", span { class: "ls-n", "{name}" } b { {shown(&amt(v))} } }
                                span { class: "bar", i { style: "width:{v / top * 100.0}%;background:{cat_hue(&name)}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A payment from an SMS, waiting for the bank's email (sms.rs).
#[component]
fn SmsRow(x: crate::sms::Item) -> Element {
    let inn = x.dir == "in";
    let (title, _) = nice(&x.desc);
    let id = x.id.clone();
    rsx! {
        Row { icon: rsx! { CatIc { cat: if inn { "Money in".to_string() } else { "Other".to_string() } } }, title, detail: format!("{} · from SMS", x.account),
            value: amt_s(x.amt, if inn { "in" } else { "out" }), tone: if inn { "pos".to_string() } else { String::new() }, sub: Engine::clock_of(x.ts), uncounted: !inn,
            onclick: move |_| *SHEET.write() = Some(format!("sms:{}", id)) }
    }
}

#[component]
pub fn Activity() -> Element {
    let _ = VER();
    let p = ACT();
    let mut q = use_signal(|| p.q.clone());
    let mut shown = use_signal(|| 60usize);
    let mut seen = use_signal(|| p.seq);
    if p.seq != seen() { seen.set(p.seq); q.set(p.q.clone()); shown.set(60); }
    let list = eng(|e| tx_matches(e, &p, &q()));
    let n = list.len();
    let slice: Vec<Tx> = list.iter().take(shown()).cloned().collect();
    let today = eng(|e| e.today());
    let hidden = HIDDEN();
    // the day headings: the day, and what you spent that day (of what's shown)
    let mut items: Vec<(String, String, Vec<Tx>)> = vec![];
    for x in slice {
        let key = format!("{}-{}", x.t.ym, x.t.day);
        if items.last().map(|i| i.0 != key).unwrap_or(true) { items.push((key, String::new(), vec![])); }
        items.last_mut().unwrap().2.push(x);
    }
    for it in items.iter_mut() {
        let x = &it.2[0];
        let d = { let (y, m) = time::ym_parts(&x.t.ym); time::local(y, m - 1, x.t.day) };
        let same: Vec<Tx> = list.iter().filter(|t| t.t.ym == x.t.ym && t.t.day == x.t.day).cloned().collect();
        let total = eng(|e| e.spend_of(&same).spend);
        let left = format!("{}{}", day_name(today, d), if time::days(d, today).abs() > 1 { String::new() } else { format!(" · {}", time::fmt(d)) });
        let right = if total >= 0.5 { format!("{} spent", if hidden { "••••".into() } else { amt(total) }) } else { String::new() };
        it.1 = format!("{}\u{1}{}", left, right);
    }
    let mut active: Vec<(&'static str, String)> = vec![];
    if !p.cat.is_empty() { active.push(("cat", p.cat.clone())); }
    // under Cards, a second line of chips: your cards. The one picked is lit there, so it isn't an active chip as well
    let cards = if p.f == "cards" { eng(|e| e.activity_cards()) } else { vec![] };
    if !p.card.is_empty() && !cards.iter().any(|c| c.0 == p.card) { active.push(("card", eng(|e| e.card_short(&p.card)))); }
    if !p.acct.is_empty() { active.push(("acct", p.acct.clone())); }
    if !p.m.is_empty() { active.push(("m", time::ym_name(&p.m))); }
    if !p.d.is_empty() { active.push(("d", time::parse_iso(&p.d).map(|d| day_name(today, d)).unwrap_or_default())); }
    let data_in = eng(|e| e.data_in);
    let more = n.saturating_sub(shown());
    // the SMS payments still waiting for their email (when they count straight away they're in the list itself)
    let sms = if !crate::sms::counting() && (p.f.is_empty() || p.f == "out") && q().is_empty() && active.is_empty() { crate::sms::pending() } else { vec![] };
    if WIDE() {
        // what the list holds, for the column beside it
        let (spend, inn, cats) = eng(|e| {
            let spend = e.spend_of(&list).spend;
            let inn: f64 = list.iter().filter(|x| x.t.dir == "in").map(|x| x.t.amt).sum();
            let mut by: Vec<(String, f64)> = vec![];
            for x in list.iter().filter(|x| x.t.out() && x.t.counted) {
                match by.iter_mut().find(|c| c.0 == x.t.cat) { Some(c) => c.1 += x.t.amt, None => by.push((x.t.cat.clone(), x.t.amt)) }
            }
            by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            by.truncate(6);
            (spend, inn, by)
        });
        let sel = SHEET().and_then(|s| s.strip_prefix("tx:").map(String::from)).unwrap_or_default();
        return rsx! {
            div { class: "page wide-act",
                div { class: "act-bar",
                    div { class: "search",
                        Icon { name: "search".to_string(), size: 18.0 }
                        input { r#type: "text", placeholder: "Search payee, category, amount or note", aria_label: "Search transactions", value: "{q}",
                            oninput: move |e| { q.set(e.value()); shown.set(60); } }
                        if !q().is_empty() { button { class: "ib", aria_label: "Clear the search", onclick: move |_| q.set(String::new()), Icon { name: "close".to_string(), size: 16.0 } } }
                        else { kbd { "/" } }
                    }
                    Chips { small: true, value: if p.f.is_empty() { "all".to_string() } else { p.f.clone() },
                        options: FILTERS.iter().map(|(v, l)| opt(v, l)).collect::<Vec<_>>(),
                        onchange: move |v: String| { shown.set(60); pick_filter(v); } }
                }
                if !cards.is_empty() { CardPick { cards, value: p.card.clone(), onpick: move |_| shown.set(60) } }
                if !active.is_empty() {
                    div { class: "active-f",
                        for (k, v) in active.into_iter() {
                            Chip { key: "{k}", small: true, on: true, removable: true, label: v.clone(), onclick: move |_| {
                                shown.set(60);
                                let mut a = ACT.write();
                                match k { "cat" => a.cat.clear(), "card" => a.card.clear(), "acct" => a.acct.clear(), "m" => a.m.clear(), _ => a.d.clear() }
                            } }
                        }
                    }
                }
                div { class: "cols",
                    div { class: "col c8",
                        if !sms.is_empty() {
                            section { class: "panel k-tray",
                                div { class: "rows",
                                    DayHead { left: "From your SMS · waiting for the bank's email".to_string(), right: String::new() }
                                    for x in sms.into_iter() { SmsRow { key: "{x.id}", x } }
                                }
                            }
                        }
                        section { class: "panel k-w txt-panel",
                            if n == 0 {
                                p { class: "note", style: "padding:32px 0;text-align:center", if data_in { "Nothing matches." } else { "Loading…" } }
                            } else {
                                div { class: "txt", role: "table",
                                    div { class: "txt-head", span { class: "c-payee", "Payee" } span { class: "c-cat", "Category" } span { class: "c-acct", "Account" } span { class: "c-amt", "Amount" } }
                                    for (key, head, rows) in items.into_iter() {
                                        div { key: "h{key}", class: "txt-day", span { {head.split('\u{1}').next().unwrap_or("").to_string()} } span { {head.split('\u{1}').nth(1).unwrap_or("").to_string()} } }
                                        for x in rows.into_iter() { TxLine { key: "{x.t.id}", on: x.t.id == sel, x } }
                                    }
                                }
                            }
                            if more > 0 {
                                button { class: "btn b-ghost", style: "width:100%;margin-top:12px", onclick: move |_| shown.set(shown() + 120), "Show {more.min(120)} more of {n}" }
                            }
                        }
                    }
                    div { class: "col c4 stick", ListSummary { n, spend, inn, cats } }
                }
            }
        };
    }
    rsx! {
        div { class: "page one",
            div { class: "search rise", style: "--i:0",
                Icon { name: "search".to_string(), size: 19.0 }
                input { r#type: "text", enterkeyhint: "search", placeholder: "Search payee, category, amount or note", aria_label: "Search transactions", value: "{q}",
                    oninput: move |e| { q.set(e.value()); shown.set(60); } }
                if !q().is_empty() { button { class: "ib", aria_label: "Clear the search", onclick: move |_| q.set(String::new()), Icon { name: "close".to_string(), size: 16.0 } } }
            }
            div { class: "rise", style: "--i:1;margin-bottom:6px",
                Chips { scroll: true, small: true, value: if p.f.is_empty() { "all".to_string() } else { p.f.clone() },
                    options: FILTERS.iter().map(|(v, l)| opt(v, l)).collect::<Vec<_>>(),
                    onchange: move |v: String| { shown.set(60); pick_filter(v); } }
            }
            if !cards.is_empty() { CardPick { cards, value: p.card.clone(), onpick: move |_| shown.set(60) } }
            if !active.is_empty() {
                div { class: "active-f",
                    for (k, v) in active.into_iter() {
                        Chip { key: "{k}", small: true, on: true, removable: true, label: v.clone(), onclick: move |_| {
                            shown.set(60);
                            let mut a = ACT.write();
                            match k { "cat" => a.cat.clear(), "card" => a.card.clear(), "acct" => a.acct.clear(), "m" => a.m.clear(), _ => a.d.clear() }
                        } }
                    }
                }
            }
            if !sms.is_empty() {
                section { class: "panel k-tray rise", style: "--i:2",
                    div { class: "rows",
                        DayHead { left: "From your SMS · waiting for the bank's email".to_string(), right: String::new() }
                        for x in sms.into_iter() { SmsRow { key: "{x.id}", x } }
                    }
                }
            }
            // each day: its date and what you spent above, then its payments together in one card
            div { class: "rise", style: "--i:3",
                if n == 0 {
                    section { class: "panel k-w", p { class: "note", style: "padding:24px 0;text-align:center", if data_in { "Nothing matches." } else { "Loading…" } } }
                } else {
                    for (key, head, rows) in items.into_iter() {
                        div { key: "{key}", class: "daygrp",
                            div { class: "day-h", span { {head.split('\u{1}').next().unwrap_or("").to_string()} } span { {head.split('\u{1}').nth(1).unwrap_or("").to_string()} } }
                            div { class: "day-card", div { class: "rows", for x in rows.into_iter() { TxRow { key: "{x.t.id}", x } } } }
                        }
                    }
                }
                if more > 0 {
                    button { class: "btn b-ghost big", style: "margin-top:4px", onclick: move |_| shown.set(shown() + 120), "Show {more.min(120)} more of {n}" }
                }
            }
        }
    }
}
