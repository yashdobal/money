//! Trips: from any city to any city, the cheapest way to book the flight and the hotel, the points programmes that work
//! there, the best cards for them and the cards you can get; and the sheets for picking a place, one way to book, one
//! card, the income used, the monthly spending and where the numbers come from.

use crate::kit::*;
use crate::state::*;
use dioxus::prelude::*;
use money_core::engine::rulebook::rulebook;
use money_core::engine::{ABOUT_CODES, add_months, find_places, km, lead_words, month_name, no_award_words, parse_float, place_ideas, place_note, price_links, worth_words, Book, BookWay, Place, System, TripModel, TripRow};
use money_core::fmt::{locale_in, money, round};
use money_core::time;
use serde_json::Value;

pub fn pts(n: f64) -> String { locale_in(round(n)) }
pub fn span(m: i32) -> String { if m < 12 { plural(m as i64, "month") } else if m % 12 != 0 { format!("{} yr {} mo", m / 12, m % 12) } else { plural((m / 12) as i64, "year") } }
pub fn lakh(n: f64) -> String { format!("₹{}L", locale_in(round(n / 10000.0) / 10.0)) }
fn people(n: i32) -> String { format!("{} {}", n, if n == 1 { "person" } else { "people" }) }
pub fn trip_where(m: &TripModel) -> String { let n = &m.need; format!("{} to {} · {} · {} · {}", n.from.name, n.to.name, people(n.people), plural(n.nights as i64, "night"), if n.cabin == "j" { "Business" } else { "Economy" }) }
pub fn trip_ratio(r: f64) -> String { if r == 1.0 { "1 for 1".into() } else if r.fract() == 0.0 { format!("{} make 1", r) } else { format!("{} make 2", r * 2.0) } }
pub fn trip_rate(r: f64) -> String { format!("{}", round(r * 100.0) / 100.0) }
fn set_trip(k: &'static str, v: Value) { act(|e| e.set_trip(k, v)); }
fn open(s: String) { *SHEET.write() = Some(s); }

/// A label with a line under it, and something on the right.
#[component]
pub fn Line(label: String, #[props(default)] sub: String, children: Element) -> Element {
    rsx! { div { class: "line", div { class: "grow", div { class: "ln-l", "{label}" } if !sub.is_empty() { div { class: "ln-s", "{sub}" } } } {children} } }
}
/// A rupee amount you can type over. Empty hands back None (use the app's own figure).
#[component]
pub fn Amount(value: Option<f64>, #[props(default)] placeholder: String, label: String, ondone: EventHandler<Option<f64>>, #[props(default)] plain: bool) -> Element {
    let mut text = use_signal(|| None::<String>);
    let shown_v = match text() { Some(t) => t, None => match value { None => String::new(), Some(v) => if HIDDEN() && !plain { "••••".into() } else { money(v) } } };
    let mut done = move || { let t = text().unwrap_or_default(); text.set(None); let v = parse_float(&t); if v.is_finite() { ondone.call(Some(round(v))); } else if t.is_empty() { ondone.call(None); } };
    let mut d2 = done.clone();
    rsx! {
        input { class: "amtf", inputmode: "numeric", aria_label: "{label}", placeholder: "{placeholder}", value: "{shown_v}",
            onfocus: move |_| text.set(Some(value.map(|v| format!("{}", round(v) as i64)).unwrap_or_default())),
            oninput: move |e| text.set(Some(e.value().chars().filter(|c| c.is_ascii_digit() || *c == '.').collect())),
            onblur: move |_| done(), onkeydown: move |e| { if e.key() == Key::Enter { d2() } } }
    }
}
#[component]
fn Q(text: String, #[props(default)] top: bool) -> Element { rsx! { div { class: if top { "q top" } else { "q" }, "{text}" } } }
#[component]
fn Stepper(k: &'static str, label: String, value: i32, max: i32) -> Element {
    rsx! {
        div { class: "stepper",
            span { class: "grow st-l", "{label}" }
            button { class: "st-b", disabled: value <= 1, aria_label: "Fewer {label.to_lowercase()}", onclick: move |_| set_trip(k, Value::from(value - 1)), "−" }
            span { class: "st-v", aria_label: "{label}: {value}", "{value}" }
            button { class: "st-b", disabled: value >= max, aria_label: "More {label.to_lowercase()}", onclick: move |_| set_trip(k, Value::from(value + 1)), "+" }
        }
    }
}
fn badge(text: &str, tone: &str) -> Element { rsx! { span { class: "badge2 b-{tone}", "{text}" } } }

#[component]
pub fn Trips() -> Element {
    let _ = VER();
    let m = eng(|e| e.trip_model());
    let books = eng(|e| e.trip_book(&m)); let sys = eng(|e| e.trip_systems(&m));
    // a laptop: your trip on the left, staying in view while you read how to book it on the right
    if WIDE() {
        return rsx! { div { class: "page wide-trips", div { class: "cols",
            div { class: "col c5 stick", Trip { m: m.clone() } }
            div { class: "col c7", BestWay { m: m.clone(), books } Systems { m: m.clone(), sys } Best { m: m.clone() } Get { m: m.clone() } Foot { m } }
        } } };
    }
    rsx! { div { class: "page", Trip { m: m.clone() } BestWay { m: m.clone(), books } Systems { m: m.clone(), sys } Best { m: m.clone() } Get { m: m.clone() } Foot { m } } }
}

/// How long the longest word of a name is: the ticket sets the city as large as that word fits.
fn longest(name: &str) -> usize { name.split([' ', '\u{ad}']).map(|w| w.chars().count()).max().unwrap_or(1) }
/// One end of the ticket: the city, large; tapping it opens the search.
#[component]
fn End(k: &'static str, label: &'static str, name: String, sub: String) -> Element {
    let shown = name.replace("nanthapuram", "nantha\u{ad}puram"); // where a long name may break
    rsx! {
        button { class: "tk-end", aria_label: "{label} {name}. Change it", onclick: move |_| open(format!("trip-place:{}", k)),
            span { class: "tk-l", "{label}" } span { class: "tk-n", style: "--w:{longest(&shown)}", "{shown}" } span { class: "tk-s", "{sub}" }
        }
    }
}
#[component]
fn Trip(m: TripModel) -> Element {
    let rb = rulebook();
    let (p, n) = (&m.plan, &m.need);
    let mut turns = use_signal(|| 0);
    let now = eng(|e| e.now());
    let months: Vec<(String, String)> = std::iter::once((String::new(), "No date yet".to_string()))
        .chain((0..48).map(|i| { let d = add_months(now, 1 + i); (time::ym_of(d), month_name(d)) })).collect();
    let touched = eng(|e| e.overrides.get("trip").and_then(|t| t.as_object()).map(|o| !o.is_empty()).unwrap_or(false));
    let when = p.when.clone();
    let (flink, hlink) = price_links(n);
    let flies = km(n.from, n.to) >= 200.0;
    rsx! {
        Panel { title: "Your trip", kind: "w", i: 0, right: if touched { Some(rsx! { button { class: "btn b-link", onclick: move |_| act(|e| e.reset_trip()), "Start again" } }) } else { None },
            div { class: "ticket",
                End { k: "from", label: "From", name: n.from.name.clone(), sub: n.from.sub() }
                button { class: "tk-swap", aria_label: "Swap the two cities", onclick: move |_| { turns += 1; set_trip("swap", Value::Bool(true)); }, span { style: "transform:rotate({turns() * 180}deg)", Icon { name: "swap".to_string(), size: 19.0 } } }
                End { k: "to", label: "To", name: n.to.name.clone(), sub: n.to.sub() }
            }
            div { class: "steps", Stepper { k: "people", label: "Travellers", value: p.people, max: 6 } Stepper { k: "nights", label: "Nights", value: p.nights, max: 30 } }
            if flies {
                Q { text: "Flight" }
                Line { label: "Class", Seg { value: p.cabin.clone(), onchange: move |v: String| set_trip("cabin", Value::from(v)), options: rb.cabins.iter().map(|(i, nm)| opt(i, nm)).collect::<Vec<_>>() } }
                Line { label: "Fare for one, there and back", sub: if n.fare_typed { format!("your price · we guessed {}", money(n.fare_usual)) } else { "our rough guess · type yours".to_string() },
                    Amount { plain: true, value: p.fare, placeholder: money(n.fare_usual), label: "Round-trip fare for one person in rupees",
                        ondone: move |v: Option<f64>| set_trip("fare", v.map(Value::from).unwrap_or(Value::Null)) } }
                a { class: "btn b-link see", href: "{flink}", target: "_blank", rel: "noopener", "See today's fares" Icon { name: "chev".to_string(), size: 15.0 } }
            }
            Q { text: "Hotel" }
            Line { label: "I need a hotel", sub: "off: only the flight is worked out",
                Switch { on: p.stay, label: "I need a hotel", onchange: move |v: bool| set_trip("stay", if v { Value::Null } else { Value::Bool(false) }) } }
            if p.stay {
                Line { label: "Type",
                    Seg { value: p.hotel.to_string(), onchange: move |v: String| set_trip("hotel", Value::from(v.parse::<i64>().unwrap_or(1))),
                        options: rb.hotel_tier.iter().enumerate().map(|(i, t)| opt(&i.to_string(), &cap(t))).collect::<Vec<_>>() } }
                Line { label: "A room for a night", sub: if n.typed { format!("your price · usually {}", money(n.usual)) } else if n.rough { "our rough guess · type yours".to_string() } else { format!("the usual {} price in {}", rb.hotel_tier[n.tier], n.to.country()) },
                    Amount { plain: true, value: if n.typed { p.night } else { None }, placeholder: money(n.usual), label: "A room for a night in rupees",
                        ondone: move |v: Option<f64>| set_trip("night", v.map(Value::from).unwrap_or(Value::Null)) } }
                a { class: "btn b-link see", href: "{hlink}", target: "_blank", rel: "noopener", "See today's hotel prices" Icon { name: "chev".to_string(), size: 15.0 } }
            }
            label { class: "fwrap", span { class: "f-label", "When you want to go (if you know)" }
                div { class: "fld", select { onchange: move |e| { let v = e.value(); set_trip("when", if v.is_empty() { Value::Null } else { Value::from(v) }); },
                    for (v, l) in months.into_iter() { option { key: "{v}", value: "{v}", selected: v == when, "{l}" } } } } }
        }
    }
}

/// The answer: for the flight and for the hotel, the cheapest way open to you, then the others.
#[component]
fn BestWay(m: TripModel, books: Vec<Book>) -> Element {
    let n = &m.need;
    let _ = VER();
    let goal = eng(|e| e.trip_goal(&m, &books));
    rsx! {
        section { class: "panel k-d rise", style: "--i:1",
            div { class: "panel-head", h2 { "Best way to book" } button { class: "ib on-dark", aria_label: "About Best way to book", onclick: move |_| open("about-trips".into()), Icon { name: "info".to_string(), size: 18.0 } } }
            div { class: "d-l", "{trip_where(&m)}" }
            if n.no_business { div { class: "warnbox", "There's no business-class price in points for this route, so everything here is worked out in economy." } }
            if books.is_empty() { div { class: "d-soft", "{n.from.name} and {n.to.name} are too close to fly between. Turn on “I need a hotel” to compare ways to book one." } }
            for b in books.into_iter() { OneBook { key: "{b.what}{n.from.id}{n.to.id}", price_sub: b.price_words(n), b } }
            if let Some(t) = goal { SaveUp { t } }
        }
    }
}
/// The trip's cost as a goal on Plan, in one tap.
#[component]
fn SaveUp(t: money_core::engine::TripGoal) -> Element {
    rsx! {
        div { class: "bk saveup",
            div { class: "bk-h", span { class: "bk-k", "{t.title()}" } }
            p { class: "d-p", {masked(&t.words())} }
            div { class: "su-b",
                if !t.button().is_empty() { button { class: "btn b-solid small", onclick: move |_| match act(|e| e.save_trip_goal()) { Ok(m) => { haptic("ok"); toast(m, "pos") }, Err(m) => toast(m, "alert") }, "{t.button()}" } }
                if t.on.is_some() { button { class: "btn b-link", onclick: move |_| { FOLDS.write().insert("goals", true); *TAB.write() = 1; }, "See it on Plan" } }
            }
        }
    }
}
fn way_row(w: &BookWay, what: &'static str) -> Element {
    let key = format!("trip-way:{}|{}", what, w.id);
    rsx! {
        button { key: "{w.id}", class: "row press", onclick: move |_| open(key.clone()),
            div { class: "ic", Icon { name: w.icon(what).to_string() } }
            div { class: "r-main", div { class: "r-title", "{w.title}" } div { class: "r-detail", "{w.line}" } }
            div { class: "r-right", div { class: "r-val", {if w.pay > 0.0 { money(w.pay) } else { "Free".into() }} } div { class: "r-sub", "{w.save_words()}" } }
        }
    }
}
#[component]
fn OneBook(b: Book, price_sub: String) -> Element {
    let mut more = use_signal(|| false);
    let what = b.what;
    let best = b.ways.first().cloned();
    let rest: Vec<BookWay> = b.ways.iter().skip(1).cloned().collect();
    let hid = rest.len() + b.later.len() + b.soon.len();
    rsx! {
        div { class: "bk",
            div { class: "bk-h", span { class: "bk-k", "{b.title()}" } span { class: "bk-p", "{price_sub}" } }
            if let Some(w) = best {
                button { class: "bk-best", onclick: { let k = format!("trip-way:{}|{}", what, w.id); move |_| open(k.clone()) },
                    div { class: "grow",
                        div { class: "d-h", "{w.title}" }
                        div { class: "d-p", "{w.line}" }
                        div { class: "best-fig", span { class: "bf-n", {if w.pay > 0.0 { money(w.pay) } else { "Free".into() }} } if w.pay < b.price { s { class: "bf-s", "{money(b.price)}" } } if !w.line.contains(&w.save_words()) { span { class: "badge2 b-pos", "{w.save_words()}" } } }
                    }
                    span { class: "chev", Icon { name: "chev".to_string(), size: 18.0 } }
                }
            } else {
                div { class: "d-soft", "About {money(b.price)}. None of the cards here saves anything on it: add your cards on the Cards page, or mark one as yours below." }
            }
            if let Some(t) = &b.tip { p { class: "d-p", "{t}" } }
            if let Some(g) = &b.get { p { class: "d-p", b { "{g.1}" } " would save about {money(g.2)} more on this. Its fee is {money(g.3)} a year." } }
            if hid > 0 {
                button { class: "btn b-link bk-more", aria_expanded: "{more()}", onclick: move |_| more.toggle(), if more() { "Hide the other ways" } else { {format!("{} other {}", hid, if hid == 1 { "way" } else { "ways" })} } }
                if more() {
                    div { class: "d-inset rows",
                        for w in rest.iter() { {way_row(w, what)} }
                        if !b.soon.is_empty() { div { class: "bk-later", "If you can wait" } }
                        for w in b.soon.iter() { {way_row(w, what)} }
                        if !b.later.is_empty() { div { class: "bk-later", "If you had more points" } }
                        for w in b.later.iter() { {way_row(w, what)} }
                    }
                }
            }
        }
    }
}

/// The points programmes that work for this route and this place.
#[component]
fn Systems(m: TripModel, sys: Vec<System>) -> Element {
    let none = no_award_words(&m.need);
    let to = m.need.to.name.clone();
    rsx! {
        Panel { title: "Points for {to}", i: 2,
            for (what, head) in [("flight", "Flights"), ("hotel", "Hotels")] {
                if sys.iter().any(|s| s.what == what) || (what == "flight" && none.is_some()) {
                    Q { text: head }
                    div { class: "rows",
                        for x in sys.iter().filter(|s| s.what == what) {
                            div { key: "{x.id}", class: "row sys",
                                div { class: "ic", Icon { name: if what == "flight" { "trips".to_string() } else { "bed".to_string() } } }
                                div { class: "r-main",
                                    div { class: "r-title", "{x.name}" if !x.sure { "  " {badge("Check first", "warn")} } }
                                    div { class: "sys-p", "{x.price}" }
                                    div { class: "r-detail", "{x.line}" }
                                    if let Some(w) = x.worth { div { class: "sys-w", b { "{worth_words(w)}" } " · " span { class: if x.rate == "Good value" { "t-pos" } else { "" }, "{x.rate}" } } }
                                    { feeds(x) }
                                }
                            }
                        }
                    }
                    if what == "flight" { if let Some(t) = &none { Note { "{t}" } } }
                }
            }
            Note { "“Check first” means the figure is an estimate or from a blog, not the programme's own page." }
        }
    }
}
fn feeds(x: &System) -> Element {
    let say = |mine: bool, max: usize| x.feeds.iter().filter(|f| f.2 == mine).take(max).map(|f| format!("{} ({})", f.0, trip_ratio(f.1))).collect::<Vec<_>>().join(", ");
    let yours = say(true, 9); let others = say(false, 3);
    if !yours.is_empty() { rsx! { div { class: "sys-y", "Your cards: {yours}" } } } else if !others.is_empty() { rsx! { div { class: "r-detail", "Cards that move there: {others}" } } } else { rsx! {} }
}

fn named(x: &TripRow, invite: bool) -> Element {
    rsx! { "{x.card.name}" if x.owned { "  " {badge("Yours", "pos")} } else if invite && x.card.status != "open" { "  " {badge("Invite only", "")} } }
}
#[component]
fn Best(m: TripModel) -> Element {
    let rb = rulebook();
    let n = &m.need;
    let (name, unit) = lead_words(n);
    if name.is_empty() { return rsx! {}; }
    let pref = n.preferred.clone();
    rsx! {
        Panel { title: "Best cards for {name}", i: 3,
            if n.airs.len() > 1 { Seg { value: n.airline.clone(), onchange: move |v: String| set_trip("air", if v == pref { Value::Null } else { Value::from(v) }),
                options: n.airs.iter().map(|a| opt(&a.id, &rb.airline(&a.id).short)).collect::<Vec<_>>() } }
            Note { "Best conversion first, whatever your income: the {name} {unit} that ₹100 of everyday spending turns into." }
            div { class: "rows",
                for x in m.best.iter().cloned() {
                    {
                        let done = x.run.as_ref().map(|r| r.months.is_some()).unwrap_or(false);
                        let id = x.card.id.clone();
                        let detail = format!("{}{}", trip_ratio(x.ratio.unwrap_or(1.0)), if done { let s = x.run.as_ref().unwrap().spend; format!(" · {}", if s != 0.0 { format!("{} to spend", lakh(s)) } else { "you have the points".into() }) } else { String::new() });
                        rsx! {
                            button { key: "{x.card.id}", class: "row press", onclick: move |_| *SHEET.write() = Some(format!("tripcard:{}", id)),
                                div { class: "ic", Icon { name: "cards".to_string() } }
                                div { class: "r-main", div { class: "r-title", {named(&x, true)} } div { class: "r-detail", "{detail}" } }
                                div { class: "r-right", div { class: "r-val", "{trip_rate(x.rate)}" } div { class: "r-sub", "per ₹100" } }
                            }
                        }
                    }
                }
            }
            if !m.off.is_empty() { Note { {format!("Not listed because their points don't move to {}: {}.", name, m.off.iter().map(|x| x.card.name.clone()).collect::<Vec<_>>().join(", "))} } }
        }
    }
}
#[component]
fn Get(m: TripModel) -> Element {
    let (name, _) = lead_words(&m.need); let inc = &m.income;
    if name.is_empty() { return rsx! {}; }
    let from = inc.from.clone().unwrap_or_default();
    rsx! {
        Panel { title: "Cards you can get", i: 4,
            if m.get.is_empty() { Note { "None of the cards that move to {name} is open to you on the income this goes by." } } else {
                div { class: "rows",
                    for x in m.get.iter().cloned() {
                        { let id = x.card.id.clone(); rsx! {
                            button { key: "{x.card.id}", class: "row press", onclick: move |_| *SHEET.write() = Some(format!("tripcard:{}", id)),
                                div { class: "ic", Icon { name: "cards".to_string() } }
                                div { class: "r-main", div { class: "r-title", {named(&x, false)} } }
                                span { class: "chev", Icon { name: "chev".to_string(), size: 18.0 } }
                            }
                        } }
                    }
                }
            }
            Note { {format!("{} The bank still decides each application.", match from.as_str() { "salary" => "Going by your salary, in the same order as above.", "you" => "Going by the income you set, in the same order as above.", _ => "Your income isn't set, so every card open to apply is listed." })} }
            button { class: "btn b-link", onclick: move |_| *SHEET.write() = Some("trip-income".into()), if from.is_empty() { "Set your income" } else { "Change the income used" } }
        }
    }
}
#[component]
fn Foot(m: TripModel) -> Element {
    let rb = rulebook();
    let p = &m.plan;
    let basis = if p.spend.is_some() || p.travel.is_some() { "the figures you typed".to_string() } else if m.prof.basis == "months" { format!("your last {}", plural(m.prof.n as i64, "full month")) } else if m.prof.basis == "month" { "this month so far".into() } else { String::new() };
    let checked = time::parse_iso(&rb.trips_checked).map(time::fmt_y).unwrap_or_default();
    rsx! {
        Panel { kind: "w", i: 5,
            Note { if m.known { {format!("The spending and time shown for each card use {} a month of card spending ({}).", if HIDDEN() { "••••".into() } else { money(m.mix.earning) }, basis)} }
                else { {format!("The spending shown for each card uses {} a month until you add your own.", money(50000.0))} } }
            button { class: "btn b-link", style: "margin-bottom:12px", onclick: move |_| *SHEET.write() = Some("trip-spend".into()), "Change the monthly spending" }
            Note { "Card terms, discount codes and points prices were checked on {checked}. They change often, seats on points aren't always there, and the bank decides who gets a card. This is arithmetic to plan with, not financial advice." }
            div { style: "text-align:right", button { class: "btn b-link", onclick: move |_| *SHEET.write() = Some("trip-sources".into()), "Where the numbers come from" } }
        }
    }
}

/* ---------------- the sheets ---------------- */
fn close() { *SHEET.write() = None; }
#[component]
pub fn KV(k: String, v: String, #[props(default)] d: String) -> Element {
    rsx! { div { class: "kv", div { class: "kv-r", span { class: "kv-k", "{k}" } span { class: "kv-v", "{v}" } } if !d.is_empty() { div { class: "kv-d", "{d}" } } } }
}
/// The pages a figure was read from, each with the day it was checked.
#[component]
pub fn Sources(keys: Vec<String>) -> Element {
    let rb = rulebook();
    let mut seen = std::collections::HashSet::new();
    let list: Vec<_> = keys.into_iter().filter(|k| seen.insert(k.clone())).filter_map(|k| rb.source(&k).map(|s| (k, s))).collect();
    rsx! {
        div { class: "srcs",
            for (k, s) in list.into_iter() {
                if s.url.is_empty() { div { key: "{k}", class: "src-i", div { class: "src-n", "{s.name}" } div { class: "src-a", "{s.at}" } } }
                else { a { key: "{k}", class: "src-i", href: "{s.url}", target: "_blank", rel: "noopener", div { class: "src-n link", "{s.name}" } div { class: "src-a", "{s.at}" } } }
            }
        }
    }
}
fn trip_kind_name(k: &str) -> &str { match k { "fuel" => "fuel", "utilities" => "bills", "rent" => "rent", "insurance" => "insurance", "education" => "school fees", "govt" => "taxes", "wallets" => "wallet loads", "jewellery" => "jewellery", k => k } }

#[component]
pub fn TripCardSheet(id: String) -> Element {
    let rb = rulebook();
    let m = eng(|e| e.trip_model());
    let x = m.all.iter().find(|r| r.card.id == id).cloned();
    let Some(x) = x else { return rsx! {} };
    let (o0, h0) = (x.owned, if x.have != 0.0 { format!("{}", x.have) } else { String::new() });
    let mut mine = use_signal(move || o0);
    let mut have = use_signal(move || h0.clone());
    let c = x.card.clone(); let n = &m.need; let air = rb.airline(&n.airline);
    let r2 = |v: f64| round(v * 100.0) / 100.0;
    let earn = if c.earn.air == c.earn.base && c.earn.ota == c.earn.base { format!("{} per ₹100 on everything that counts", r2(c.earn.base)) }
        else { format!("{} per ₹100, {} on flights booked with the airline{}", r2(c.earn.base), c.earn.air, if c.earn.ota == c.earn.air { " and on travel sites".to_string() } else { format!(", {} on travel sites", c.earn.ota) }) };
    let moves = [("ai", "Air India"), ("kf", "KrisFlyer"), ("accor", "Accor")].iter().filter_map(|(k, nm)| c.to_of(k).map(|r| format!("{} {}", nm, trip_ratio(r)))).collect::<Vec<_>>().join(" · ");
    let done = x.run.as_ref().map(|r| r.months.is_some()).unwrap_or(false);
    let head = if x.owned { "One of your cards.".to_string() } else if c.status != "open" { c.why.clone().unwrap_or_default() }
        else if !x.can_get { format!("Asks for an income of {} a year, more than the income this goes by.", money(c.income.unwrap_or(0.0))) }
        else { format!("{} The bank still decides each application.", match c.income { Some(i) if i != 0.0 => format!("Asks for an income of {} a year.", money(i)), _ => "The bank doesn't publish an income bar for this card.".into() }) };
    let auto = x.auto; let cid = id.clone();
    let ex = |v: f64| shown(&exact_s(v, ""));
    rsx! {
        h2 { class: "sheet-t", "{c.name}" }
        div { class: "out-line", "{head}" }
        SubHead { text: format!("For {}", trip_where(&m)) }
        div { class: "kvs",
            if let Some(fl) = &x.fl {
                KV { k: "Conversion", v: format!("{} {} {} per ₹100", trip_rate(x.rate), air.short, air.unit), d: format!("earns {} per ₹100, {}", r2(c.earn.base), trip_ratio(fl.ratio)) }
                KV { k: format!("Flights · {}", air.short), v: format!("{} {}", pts(fl.pts), c.pts), d: format!("{} {}, {}", pts(fl.miles), air.unit, trip_ratio(fl.ratio)) }
            }
            if x.fl.is_none() { if x.ratio.is_some() { KV { k: "Conversion", v: format!("{} Accor points per ₹100", trip_rate(x.rate)), d: format!("earns {} per ₹100", r2(c.earn.base)) } } }
            if let Some(ht) = &x.ht { KV { k: "Hotel · Accor", v: format!("{} {}", pts(ht.pts), c.pts), d: format!("{} Accor points, {}", pts(ht.points), trip_ratio(ht.ratio)) } }
            if x.fl.is_some() && x.ht.is_some() { KV { k: "Together", v: format!("{} {}", pts(x.total), c.pts) } }
            if x.owned && x.ratio.is_some() { KV { k: "You have", v: format!("{} · {} to go", pts(x.have), pts(x.left)) } }
        }
        for (i, w) in x.warn.iter().enumerate() { div { key: "{i}", class: "warnbox", "{w}" } }
        if done {
            { let r = x.run.clone().unwrap(); rsx! {
                SubHead { text: if m.known { "At your spending".to_string() } else { format!("At {} a month", money(50000.0)) } }
                div { class: "kvs",
                    KV { k: "Points a month", v: pts(r.per_month) }
                    KV { k: "Spending it takes", v: ex(r.spend) }
                    KV { k: "Time", v: if r.months == Some(0) { "you have the points".to_string() } else if x.far { "more than 20 years".into() } else { format!("{}{}", span(r.months.unwrap()), x.ready.map(|d| format!(" · by {}", month_name(d))).unwrap_or_default()) } }
                    KV { k: "Fees on the way", v: ex(r.fees) }
                    if r.bonus != 0.0 { KV { k: "Bonus points counted", v: pts(r.bonus) } }
                    if let (Some(wd), Some(pace), Some(av)) = (m.when_date, x.pace, m.avail) { if av >= 1 && r.months != Some(0) { KV { k: format!("To fly in {}", month_name(wd)), v: format!("{} a month", ex(pace)) } } }
                }
            } }
        }
        SubHead { text: "The card" }
        div { class: "kvs",
            KV { k: "Yearly fee", v: format!("{} + GST", money(c.fee)), d: c.waive.filter(|w| *w != 0.0).map(|w| format!("waived at {} a year", lakh(w))).unwrap_or_default() }
            KV { k: "Earns", v: earn }
            KV { k: "Nothing on", v: c.no.iter().map(|k| trip_kind_name(k).to_string()).collect::<Vec<_>>().join(", ") }
            if let Some(w) = &c.welcome { KV { k: "Welcome", v: format!("{} {}", pts(w.pts), c.pts), d: if w.spend != 0.0 { format!("after {} in {} days", money(w.spend), w.days) } else { String::new() } } }
            else if let Some(wn) = &c.welcome_note { KV { k: "Welcome", v: wn.clone() } }
            for (i, ms) in c.milestones.iter().enumerate() { KV { key: "{i}", k: "Bonus", v: format!("{} at {}{}", pts(ms.pts), lakh(ms.at), if ms.per == "quarter" { " in a quarter" } else { " in a year" }) } }
            if let Some(r) = c.renewal.filter(|r| *r != 0.0) { KV { k: "Each renewal", v: format!("{} {}", pts(r), c.pts) } }
            KV { k: "Moves to", v: moves }
        }
        if let Some(nt) = &c.note { Note { "{nt}" } }
        SubHead { text: "Checked against" }
        Sources { keys: c.src.clone() }
        SubHead { text: if auto { "Your points" } else { "Got this card?" } }
        if !auto { SwRow { title: "I have this card", detail: "counts the points you already hold", on: mine(), onchange: move |v| mine.set(v) } }
        if mine() || auto { Field { label: "Points on it now", value: have(), numeric: true, placeholder: "0", oninput: move |v| have.set(v) } }
        div { class: "actions", button { class: "btn b-solid big", onclick: move |_| {
            let on = if auto { false } else { mine() };
            let p = parse_float(&have()); let p = if p.is_finite() { round(p).max(0.0) } else { 0.0 };
            act(|e| e.set_trip_card(&cid, on, if on || auto { p } else { 0.0 }));
            close();
        }, "Save" } }
    }
}

/// The income the "cards you can get" list goes by.
#[component]
pub fn TripIncomeSheet() -> Element {
    let inc = eng(|e| e.trip_income(&e.trip_plan()));
    let mut v = use_signal(move || inc.amt.map(|a| format!("{}", a)).unwrap_or_default());
    let you = inc.from.as_deref() == Some("you");
    rsx! {
        h2 { class: "sheet-t", "Your income a year" }
        Note { "Only used to pick the cards you can apply for. It starts as your take-home pay × 12; banks usually look at pay before tax, so type that if you prefer." }
        Field { label: "Income a year (₹)", value: v(), numeric: true, oninput: move |t| v.set(t) }
        div { class: "actions",
            if you { button { class: "btn b-ghost big", onclick: move |_| { set_trip("income", Value::Null); close(); }, "Use my salary" } }
            button { class: "btn b-solid big", onclick: move |_| { let n = parse_float(&v()); set_trip("income", if n > 0.0 { Value::from(round(n) as i64) } else { Value::Null }); close(); }, "Save" }
        }
    }
}
/// The month of card spending the time and spending figures are worked out on.
#[component]
pub fn TripSpendSheet() -> Element {
    let m = eng(|e| e.trip_model());
    let typed = m.plan.spend.is_some() || m.plan.travel.is_some();
    let (e0, t0) = (m.mix.everyday, m.mix.travel);
    let mut a = use_signal(move || format!("{}", e0));
    let mut b = use_signal(move || format!("{}", t0));
    let lead = if typed { "With your own figures. ".to_string() } else if m.prof.basis == "months" { format!("The average of your last {}. ", plural(m.prof.n as i64, "full month")) }
        else if m.prof.basis == "month" { "This month so far, scaled to a full month. ".into() } else { "Nothing to go on yet: type what you spend. ".into() };
    let noearn = if m.mix.noearn >= 1.0 { format!(" {} a month on fuel, bills, rent, insurance, fees and taxes is left out: most cards pay no points on those.", shown(&exact_s(m.mix.noearn, ""))) } else { String::new() };
    rsx! {
        h2 { class: "sheet-t", "Your month on a card" }
        Note { "{lead}Money you send to people isn't counted, because a card can't pay it.{noearn}" }
        Field { label: "Everyday spending a month (₹)", value: a(), numeric: true, oninput: move |t| a.set(t) }
        Field { label: "Flights and hotels a month (₹)", value: b(), numeric: true, oninput: move |t| b.set(t) }
        div { class: "actions",
            if typed { button { class: "btn b-ghost big", onclick: move |_| { set_trip("spend", Value::Null); set_trip("travel", Value::Null); close(); }, "My real spending" } }
            button { class: "btn b-solid big", onclick: move |_| {
                let x = parse_float(&a()); let y = parse_float(&b());
                if a().trim().is_empty() { } else if x.is_finite() && round(x) != e0 { set_trip("spend", Value::from(round(x) as i64)); }
                if b().trim().is_empty() { } else if y.is_finite() && round(y) != t0 { set_trip("travel", Value::from(round(y) as i64)); }
                close();
            }, "Save" }
        }
    }
}
/// The place search behind each end of the ticket.
#[component]
pub fn TripPlaceSheet(k: String) -> Element {
    let mut q = use_signal(String::new);
    let end: &'static str = if k == "from" { "from" } else { "to" };
    let rows: Vec<&'static Place> = if q().trim().is_empty() { place_ideas() } else { find_places(&q(), 12) };
    let first = if q().trim().is_empty() { None } else { rows.first().map(|p| p.id.clone()) };
    let pick = move |id: String| { set_trip(end, Value::from(id)); close(); };
    rsx! {
        h2 { class: "sheet-t", if end == "from" { "Where from?" } else { "Where to?" } }
        div { class: "rsearch",
            Icon { name: "search".to_string(), size: 19.0 }
            input { r#type: "text", enterkeyhint: "go", autocomplete: "off", placeholder: "Any city, in India or abroad", aria_label: "Search a city", value: "{q}",
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                oninput: move |e| q.set(e.value()), onkeydown: move |e| { if e.key() == Key::Enter { if let Some(id) = first.clone() { pick(id); } } } }
        }
        Q { text: if q().trim().is_empty() { "Ideas" } else { "Places" } }
        if rows.is_empty() { div { class: "none", "No place called “{q().trim()}” in the list. Try the nearest bigger city, or its older name." } }
        div { class: "rows plain",
            for p in rows.into_iter() {
                button { key: "{p.id}", class: "row press", onclick: { let id = p.id.clone(); move |_| pick(id.clone()) },
                    div { class: "ic", Icon { name: "trips".to_string() } }
                    div { class: "r-main", div { class: "r-title", "{p.name}" } div { class: "r-detail", "{p.sub()}" } }
                    div { class: "r-right", div { class: "r-sub", "{place_note(p)}" } }
                }
            }
        }
    }
}
/// One way to book, step by step, with the sum behind it.
#[component]
pub fn TripWaySheet(id: String) -> Element {
    let _ = VER();
    let (what, wid) = id.split_once('|').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
    let m = eng(|e| e.trip_model());
    let Some(b) = eng(|e| e.trip_book(&m)).into_iter().find(|b| b.what == what) else { return rsx! {} };
    let Some(w) = b.way(&wid).cloned() else { return rsx! {} };
    let mut copied = use_signal(|| false);
    rsx! {
        h2 { class: "sheet-t", "{w.title}" }
        div { class: "out-line", "{trip_where(&m)}" }
        if let Some(c) = w.code.clone() {
            button { class: "code", aria_label: "Copy the code {c}", onclick: { let c = c.clone(); move |_| { copy(&c); copied.set(true); } }, span { class: "code-c", "{c}" } span { class: "code-s", if copied() { "Copied" } else { "Copy" } } }
        }
        SubHead { text: "What to do" }
        ol { class: "todo", for (i, t) in w.steps.iter().enumerate() { li { key: "{i}", "{t}" } } }
        SubHead { text: "The sum" }
        div { class: "kvs", for (k, v, d) in w.sums(b.price) { KV { key: "{k}", k, v, d } } }
        Note { "{b.price_words(&m.need)}" }
        for (i, t) in w.notes.iter().enumerate() { Note { key: "{i}", "{t}" } }
    }
}
fn copy(t: &str) { if let Some(w) = web_sys::window() { let _ = w.navigator().clipboard().write_text(t); } }

#[component]
pub fn TripSourcesSheet() -> Element {
    let rb = rulebook();
    let air_src: Vec<String> = rb.airline("ai").src.into_iter().chain(rb.airline("kf").src).collect();
    rsx! {
        h2 { class: "sheet-t", "Where the numbers come from" }
        Note { "Read from the pages below; each shows the day it was checked. Where two pages disagreed, the bank's or airline's own page was used." }
        SubHead { text: "Flight prices in points" } Sources { keys: air_src }
        SubHead { text: "Discount codes" } Sources { keys: rb.offers.iter().map(|o| o.src.clone()).collect::<Vec<_>>() }
        Note { "{ABOUT_CODES}" }
        SubHead { text: "Hotel points" } Sources { keys: rb.accor_src.iter().cloned().chain(["hotel-points".to_string()]).collect::<Vec<_>>() }
        SubHead { text: "IndiGo BluChip" } Sources { keys: vec!["bluchip".to_string()] }
        SubHead { text: "Room prices" } Sources { keys: rb.countries.iter().map(|c| c.hsrc.clone()).collect::<Vec<_>>() }
        SubHead { text: "Cards" } Sources { keys: rb.trip_cards.iter().flat_map(|c| c.src.clone()).collect::<Vec<_>>() }
        SubHead { text: "Rupee rates" } Sources { keys: rb.fx_src.clone() }
        SubHead { text: "Not confirmed" }
        Note { "Fares and taxes: rough guesses by distance until you type yours. Air India's price for most routes within India (only a few were read; the rest are by distance), and from cities where it's Delhi's price plus the flight to Delhi. Which cities Singapore Airlines flies to. What Club ITC, Taj and Marriott points are worth. Room prices for countries without a page of their own." }
        SubHead { text: "Left out" }
        Note { {rb.trip_out.iter().map(|o| format!("{}: {}", o.name, { let mut c = o.why.chars(); match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() } })).collect::<Vec<_>>().join(" ")} }
    }
}
