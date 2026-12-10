//! Subscriptions (on Plan): the charges that come back on a schedule, found from the pattern of your transactions
//! (core engine/subs.rs), what they come to a month and a year, and when each charges next; and one subscription's sheet.

use crate::kit::*;
use crate::state::*;
use dioxus::prelude::*;
use money_core::engine::{sub_payee, Sub, SUB_EVERY};
use money_core::time;

/// A letter in a colour of its own, the same every time for the same payee.
#[component]
pub fn SubIc(name: String, #[props(default)] big: bool) -> Element {
    const HUES: [&str; 8] = ["#E8483A", "#3B7BFF", "#16A34A", "#A35CF6", "#F39C12", "#0EA5B7", "#EC4899", "#4F6BED"];
    let h = name.to_lowercase().bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let letter = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    rsx! { div { class: if big { "ic hue big sub-ic" } else { "ic hue sub-ic" }, style: "--hue:{HUES[h as usize % HUES.len()]}", "{letter}" } }
}

/// "Every month", "Every 28 days".
pub fn every_text(s: &Sub) -> String { format!("Every {}", s.every) }

/// When it charges next, short: "Today", "Tomorrow", "7 Dec", "Late · 4 Dec".
fn next_text(s: &Sub) -> (String, &'static str) {
    match s.next_in {
        n if n < 0 => (format!("Late · {}", time::fmt(s.next)), "warn"),
        0 => ("Today".into(), ""),
        1 => ("Tomorrow".into(), ""),
        _ => (time::fmt(s.next), ""),
    }
}

#[component]
pub fn Subscriptions() -> Element {
    let _ = ver_quiet();
    let s = eng(|e| e.subs_model());
    let mut show_hidden = use_signal(|| false);
    let n = s.list.len();
    rsx! {
        Panel { title: "Subscriptions", i: 5,
            right: if n > 0 { Some(rsx! { span { class: "panel-count", {plural(n as i64, "subscription")} } }) } else { None },
            if s.list.is_empty() {
                Note { "None found yet. Money spots a subscription on its own once the same charge comes back on a schedule: every month, 28 days, 3 months or a year. Or add one yourself." }
            } else {
                div { class: "subs-sum",
                    div { class: "ss-m", b { {shown(&amt(s.monthly))} } span { "a month" } }
                    div { class: "ss-y", b { {shown(&amt(s.yearly))} } span { "a year" } }
                }
                div { class: "rows",
                    for x in s.list.iter().cloned() {
                        {
                            let (next, tone) = next_text(&x);
                            let k = x.key.clone();
                            rsx! {
                                Row { key: "{x.key}", icon: rsx! { SubIc { name: x.name.clone() } }, title: x.name.clone(),
                                    detail: format!("{} · {}{}", every_text(&x), x.on, if x.mine { " · added by you" } else { "" }), value: amt(x.amt), sub: next, tone: tone.to_string(),
                                    onclick: move |_| *SHEET.write() = Some(format!("sub:{}", k)) }
                            }
                        }
                    }
                }
            }
            button { class: "addrow", onclick: move |_| *SHEET.write() = Some("addsub".into()), Icon { name: "plus".to_string() } span { "Add a subscription" } }
            if !s.hidden.is_empty() {
                button { class: "subs-more", onclick: move |_| show_hidden.set(!show_hidden()),
                    if show_hidden() { "Hide the ones you took off" } else { {format!("Taken off the list ({})", s.hidden.len())} } }
                if show_hidden() {
                    div { class: "rows",
                        for x in s.hidden.iter().cloned() {
                            {
                                let k = x.key.clone();
                                rsx! {
                                    Row { key: "{x.key}", soft: true, icon: rsx! { SubIc { name: x.name.clone() } }, title: x.name.clone(), detail: format!("{} · {}", every_text(&x), x.on),
                                        value: "Put back".to_string(), tone: "info",
                                        onclick: move |_| { act(|e| e.hide_sub(&k, false)); toast("Back on the list", ""); } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One subscription: the price, when it charges next, what it comes to a month and a year, every charge so far.
#[component]
pub fn SubSheet(k: String) -> Element {
    let _ = VER();
    let s = eng(|e| e.subs_model());
    let Some(x) = s.list.iter().chain(s.hidden.iter()).find(|x| x.key == k).cloned() else {
        return rsx! { h2 { class: "sheet-t", "Subscription" } Note { "This one isn't charging any more, so it's off the list." } };
    };
    let hidden = s.hidden.iter().any(|h| h.key == k);
    let (next, tone) = next_text(&x);
    let pill = match x.next_in { n if n < 0 => format!("Was due {}", time::fmt(x.next)), 0 => "Charges today".into(), 1 => "Charges tomorrow".into(), _ => format!("Next {}", time::fmt(x.next)) };
    let _ = next;
    let total: f64 = x.charges.iter().map(|c| c.1).sum();
    let change = x.was.map(|w| format!("{} from {} on {}", if x.amt > w { "Went up" } else { "Went down" }, amt(w), x.since.map(time::fmt).unwrap_or_default()));
    let q = sub_payee(&x.name);
    let (k1, k2) = (k.clone(), k.clone());
    rsx! {
        h2 { class: "sheet-t", "{x.name}" }
        section { class: "cs-block",
            div { class: "sub-top",
                SubIc { name: x.name.clone(), big: true }
                div { class: "cs-l", {format!("{} · {}", every_text(&x), x.on)} }
            }
            div { class: "cs-fig-row",
                span { class: "cs-fig", {shown(&amt(x.amt))} }
                span { class: if tone == "warn" { "pillt b-warn" } else { "pillt" }, "{pill}" }
            }
            if let Some(c) = change { p { class: "sub-change", {shown(&c)} } }
            div { class: "duo",
                div { span { "A month" } b { {shown(&amt(x.monthly))} } }
                div { span { "A year" } b { {shown(&amt(x.monthly * 12.0))} } }
                div { span { "Paid so far" } b { {shown(&amt(total))} } }
            }
        }
        if x.next_in < 0 {
            Note { tone: "warn", "The charge due {time::fmt(x.next)} hasn't shown up yet. If you cancelled it, take it off the list; if it's still on, it may just be late." }
        }
        SubHead { text: format!("Charges ({})", x.charges.len()) }
        div { class: "rows plain",
            for (i, (d, a)) in x.charges.iter().cloned().enumerate() {
                Row { key: "{i}", title: format!("{} {}", time::fmt(d), time::year(d)), value: crate::kit::exact_s(a, "") }
            }
        }
        if x.mine {
            Note { if x.charges.is_empty() { "Added by you. No charges with this name found yet; they show here once Money sees them." } else { "Added by you. The charges are the ones with this name at about this price." } }
        } else {
            Note { {format!("Found from the pattern: the same payee, about the same amount, {}. Paid {}{}.", match x.every { "month" => "every month".to_string(), e => format!("every {}", e) },
                if x.card.is_some() { "on " } else { "from " }, x.on)} if x.auto { " By auto-debit." } }
        }
        div { class: "cs-acts",
            button { class: "btn b-ghost", onclick: move |_| show_activity(ActParams { q: q.clone(), ..Default::default() }), "Transactions" }
            if x.mine {
                button { class: "btn b-ghost", onclick: { let id = x.key.trim_start_matches("mine|").to_string(); move |_| *SHEET.write() = Some(format!("addsub:{}", id)) }, "Edit" }
                button { class: "btn b-ghost danger", onclick: { let id = x.key.trim_start_matches("mine|").to_string(); move |_| { act(|e| e.del_sub(&id)); *SHEET.write() = None; toast("Subscription removed", ""); } }, "Remove" }
            } else if hidden {
                button { class: "btn b-ghost", onclick: move |_| { act(|e| e.hide_sub(&k1, false)); toast("Back on the list", ""); }, "Put back on the list" }
            } else {
                button { class: "btn b-ghost", onclick: { let id = k.clone(); move |_| *SHEET.write() = Some(format!("addsub:found:{}", id)) }, "Edit" }
                button { class: "btn b-ghost", onclick: move |_| { act(|e| e.hide_sub(&k2, true)); *SHEET.write() = None; toast("Taken off the list", ""); }, "Take off the list" }
            }
        }
    }
}

/// Add a subscription yourself, or change one: "" (new), "<id>" (one you added), "found:<key>" (one Money found, saved
/// as yours with what you change; Money's own then gives way to it).
#[component]
pub fn AddSubSheet(arg: String) -> Element {
    let (cards, today, start) = eng(|e| {
        let cards: Vec<(String, String)> = e.open_groups(None).into_iter().map(|g| { let n = e.card_short(&g); (g, n) }).collect();
        let today = time::iso(e.today());
        let start: Option<(Option<String>, String, f64, String, String, String)> = if let Some(k) = arg.strip_prefix("found:") {
            e.subs_model().list.into_iter().find(|x| x.key == k).map(|x| (None, x.name, x.amt, x.every.to_string(), time::iso(x.next), x.card.unwrap_or_else(|| "bank".into())))
        } else if !arg.is_empty() {
            e.my_subs().into_iter().find(|m| m.id == arg).map(|m| (Some(m.id), m.name, m.amt, m.every, time::iso(m.first), m.on))
        } else { None };
        (cards, today, start)
    });
    let editing = start.as_ref().map(|s| s.0.is_some()).unwrap_or(false);
    let found = arg.starts_with("found:");
    let st = start.clone();
    let mut name = use_signal(|| st.as_ref().map(|s| s.1.clone()).unwrap_or_default());
    let st = start.clone();
    let mut amount = use_signal(|| st.as_ref().map(|s| format!("{}", s.2)).unwrap_or_default());
    let st = start.clone();
    let mut every = use_signal(|| st.as_ref().map(|s| s.3.clone()).unwrap_or_else(|| "month".into()));
    let st = start.clone();
    let mut first = use_signal(move || st.as_ref().map(|s| s.4.clone()).unwrap_or(today.clone()));
    let st = start.clone();
    let first_card = cards.first().map(|c| c.0.clone()).unwrap_or_else(|| "bank".into());
    let mut on = use_signal(move || st.as_ref().map(|s| s.5.clone()).unwrap_or(first_card.clone()));
    let mut err = use_signal(String::new);
    let id = start.as_ref().and_then(|s| s.0.clone());
    let mut opts: Vec<Opt> = cards.iter().map(|(g, n)| opt(g, n)).collect();
    opts.push(opt("bank", "Bank account"));
    opts.push(opt("other", "Other"));
    let id2 = id.clone();
    let save = move |_| {
        let m = act(|e| e.save_sub(id2.as_deref(), &name(), &amount(), &every(), &first(), &on()));
        if !m.is_empty() { err.set(m); return; }
        *SHEET.write() = None;
        toast(if editing || found { "Subscription saved" } else { "Subscription added" }, "");
    };
    rsx! {
        h2 { class: "sheet-t", if editing || found { "Edit subscription" } else { "Add a subscription" } }
        if found { Note { "Save it with the right price or date and it becomes one of yours; Money's own guess then steps aside." } }
        Field { label: "Name", value: name(), placeholder: "Netflix", oninput: move |t| { name.set(t); err.set(String::new()); } }
        Field { label: "What it charges (₹)", value: amount(), numeric: true, placeholder: "649", oninput: move |t| { amount.set(t); err.set(String::new()); } }
        div { class: "f-label", style: "margin-top:14px", "How often" }
        Chips { small: true, value: every(), options: SUB_EVERY.iter().map(|e| opt(e.0, &cap(&format!("every {}", e.0)))).collect::<Vec<_>>(), onchange: move |v: String| every.set(v) }
        Field { label: "Next charge", kind: "date", value: first(), oninput: move |t| { first.set(t); err.set(String::new()); } }
        div { class: "f-label", style: "margin-top:14px", "Paid from" }
        Chips { small: true, value: on(), options: opts, onchange: move |v: String| on.set(v) }
        if !err().is_empty() { p { class: "f-err", "{err}" } }
        div { class: "actions",
            if let Some(i) = id.clone() { button { class: "btn b-ghost big", onclick: move |_| { act(|e| e.del_sub(&i)); *SHEET.write() = None; toast("Subscription removed", ""); }, "Remove" } }
            button { class: "btn b-solid big", onclick: save, if editing || found { "Save" } else { "Add subscription" } }
        }
    }
}
