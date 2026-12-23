//! The cheapest way to book the trip: for the flight and for the hotel, each way open to you (points you already have,
//! a discount code on one of your cards, or just the best card to pay with) set against the price, best first; and the
//! points programmes that work for the route, with what a point is worth on it.
//!
//! One rule compares them all: what leaves your bank, less the points you earn back, plus the points you use, with every
//! card point counted at what the bank itself gives for it in cash.

use super::places::{fare_guess, km};
use super::rewards::{SearchCard, Spend, Way};
use super::rulebook::{rulebook, rulebook_at, Offer, RewCard};
use super::*;
use crate::fmt::{group_in, money, round};

/// Card points moved to an airline or hotel.
#[derive(Clone, Debug, PartialEq)]
pub struct PtsUse { pub g: String, pub prog: String, pub need: f64, pub have: f64, pub ratio: f64, pub miles: f64,
    /// rupees of the price each card point covers, and the cash it's worth at the bank
    pub gets: f64, pub cash: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct BookWay {
    /// "points", "code" or "card"
    pub kind: &'static str, pub id: String, pub title: String, pub line: String,
    /// what you pay, what the points earned are worth, the points used at their cash value, and the price less all that
    pub pay: f64, pub back: f64, pub used: f64, pub save: f64,
    pub pts: Option<PtsUse>, pub code: Option<String>, pub steps: Vec<String>, pub notes: Vec<String> }
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    /// "flight" or "hotel"
    pub what: &'static str, pub price: f64, pub typed: bool,
    /// what you can do today, best first
    pub ways: Vec<BookWay>,
    /// points tickets you don't have enough points for yet
    pub later: Vec<BookWay>,
    /// a card you don't have that would do better: (rewards card id, name, extra saved, yearly fee)
    pub get: Option<(String, String, f64, f64)>,
    pub tip: Option<String> }
/// A points programme on this trip.
#[derive(Clone, Debug, PartialEq)]
pub struct System { pub id: String, pub what: &'static str, pub name: String,
    /// "10,000 points each way", or how it works where there's no price to give
    pub price: String, pub line: String,
    /// rupees one of its points covers here; None: not known
    pub worth: Option<f64>, pub rate: &'static str,
    /// the cards whose points move there: (name, card points for one, yours)
    pub feeds: Vec<(String, f64, bool)>,
    /// false: from a blog or a rule of thumb, so check before relying on it
    pub sure: bool }

fn n0(v: f64) -> String { group_in(round(v).max(0.0) as u64) }
fn ratio_words(r: f64) -> String { if r == 1.0 { "1 card point makes 1".into() } else { format!("{} card points make 1", r) } }
/// Which site a card's best way is through, where it matters.
fn at_site(w: &Way) -> String { w.at.as_deref().and_then(|i| rulebook().shop(i)).map(|s| s.name.clone()).unwrap_or_default() }
/// The card's best way by what comes back in cash, after `charge` (what the way itself adds to the bill).
fn best_cash<'a>(c: &'a SearchCard, charge: &dyn Fn(&Way) -> f64) -> Option<(&'a Way, f64)> {
    c.ways.iter().filter(|w| !w.route.ends_with("-v")).map(|w| (w, w.worth.cash - w.fee.unwrap_or(0.0) - charge(w))).filter(|x| x.1 > 0.0)
        .fold(None, |b: Option<(&Way, f64)>, x| if b.map(|b| x.1 > b.1 + 1e-6).unwrap_or(true) { Some(x) } else { b })
}

struct Mine { g: String, short: String, card: &'static RewCard, add_on: bool, have: f64 }

impl Engine {
    /// The cards you hold (tracked here or marked on this page) with the points on each.
    fn book_mine(&self, m: &TripModel) -> Vec<Mine> {
        let wallet = self.wallet_model();
        let rb = rulebook_at(self.now());
        let typed = |c: &RewCard| c.trip.as_deref().map(|t| m.plan.pts_of(t)).filter(|n| *n > 0.0);
        let mut out: Vec<Mine> = self.rew_held().into_iter().filter_map(|h| h.card.map(|card| Mine {
            have: typed(card).or_else(|| wallet.cards.iter().find(|w| w.g == h.g).map(|w| w.total)).unwrap_or(0.0).max(0.0), g: h.g, short: h.short, card, add_on: h.add_on })).collect();
        for id in &m.plan.mine {
            if out.iter().any(|x| x.card.trip.as_deref() == Some(id)) { continue; }
            if let Some(card) = rb.rew_cards.iter().find(|c| c.trip.as_deref() == Some(id)) { out.push(Mine { g: String::new(), short: card.name(), card, add_on: false, have: typed(card).unwrap_or(0.0) }); }
        }
        out
    }
    fn book_search(&self, kind: &str, price: f64, mine: &[Mine]) -> (Vec<SearchCard>, Vec<SearchCard>) {
        let s = self.rew_search(&Spend { text: String::new(), amt: Some(price), kind: kind.into(), shop: None, online: true, intl: false, route: "card".into(), not: vec![] });
        let mut yours = s.yours; let could = s.could.into_iter().filter(|c| !mine.iter().any(|x| x.card.id == c.card.id)).collect();
        // a card marked as yours on this page only: nothing of its limits is used up as far as Money can tell
        for x in mine.iter().filter(|x| x.g.is_empty()) {
            let ways = self.rew_ways(x.card, &Spend { shop: Some("goibibo".into()), ..s.sp.clone() }, &HashMap::new(), self.now());
            yours.push(SearchCard { g: None, short: x.short.clone(), card: x.card, add_on: false, best: ways.first().cloned(), ways, mine: true });
        }
        (yours, could)
    }
    /// The best code running today for one card, and the other sites that take as much off.
    fn book_offers(&self, trip: Option<&str>, kind: &str, price: f64, abroad: bool) -> Vec<(&'static Offer, f64)> {
        let day = crate::time::iso(self.now());
        let mut v: Vec<(&'static Offer, f64)> = rulebook().offers.iter().filter(|o| Some(o.card.as_str()) == trip).map(|o| (o, o.off(kind, price, abroad, &day))).filter(|x| x.1 > 0.0).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
    fn book_one(&self, what: &'static str, m: &TripModel, mine: &[Mine]) -> Book {
        let n = &m.need; let flight = what == "flight";
        let kind = if flight { "flights" } else { "hotels" };
        let price = if flight { n.fare * n.people as f64 } else { n.hotel_cost };
        let abroad = if flight { n.abroad() } else { !n.to.india() };
        let (yours, could) = self.book_search(kind, price, mine);
        let mut ways: Vec<BookWay> = vec![]; let mut later: Vec<BookWay> = vec![];

        // HSBC's own app adds ₹300 a person to each flight within India, ₹700 abroad
        let charge = |w: &Way| if flight && w.route == "hsbcapp" { (if abroad { 700.0 } else { 300.0 }) * n.seats as f64 } else { 0.0 };

        // 1. pay with a card (the best two)
        let mut pay: Vec<(&SearchCard, &Way, f64)> = yours.iter().filter_map(|c| best_cash(c, &charge).map(|(w, b)| (c, w, b))).collect();
        pay.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (c, w, back) in pay.into_iter().take(2) {
            let site = at_site(w); let extra = charge(w);
            let mut steps = vec![if w.route == "card" { if site.is_empty() { if flight { "Book with the airline or any travel site.".into() } else { "Book with the hotel or any travel site.".to_string() } } else { format!("Book on {} or another travel site.", site) } } else { format!("{}.", w.how) }];
            steps.push(format!("Pay with {}.", c.short));
            ways.push(BookWay { kind: "card", id: format!("card:{}", c.g.clone().unwrap_or_else(|| c.card.id.clone())), title: format!("Pay with {}", c.short),
                line: if w.route == "card" { format!("about {} back", money(back)) } else if extra > 0.0 { format!("{} · about {} back, after {} in extra charges", portal(&w.route), money(back + extra), money(extra)) } else { format!("{} · about {} back", portal(&w.route), money(back)) },
                pay: price + extra, back: back + extra, used: 0.0, save: back, pts: None, code: None, steps, notes: w.notes.iter().filter(|x| flight || !x.contains("flight")).cloned().collect() });
        }
        // 2. a code on a card
        for x in mine {
            let offers = self.book_offers(x.card.trip.as_deref(), kind, price, abroad);
            let Some((o, off)) = offers.first().copied() else { continue };
            let back = yours.iter().find(|c| c.card.id == x.card.id).and_then(|c| c.ways.iter().filter(|w| w.route == "card").map(|w| w.worth.cash).max_by(|a, b| a.total_cmp(b))).unwrap_or(0.0) * (price - off) / price;
            let same: Vec<String> = offers.iter().skip(1).filter(|y| y.1 == off).map(|y| format!("{} ({})", y.0.site, y.0.code(abroad))).collect();
            let mut steps = vec![format!("Find the {} on {}.", what, o.site), format!("Type the code {} before you pay.", o.code(abroad)), format!("Pay with {} itself, by typing in its number: a saved card or a phone wallet may not count.", x.short)];
            if !same.is_empty() { steps.push(format!("Same discount on {}, so compare the price first.", same.join(", "))); }
            ways.push(BookWay { kind: "code", id: format!("code:{}", o.id), title: format!("{} off on {}", money(off), o.site), line: format!("code {} with {}", o.code(abroad), x.short),
                pay: price - off, back, used: 0.0, save: off + back, pts: None, code: Some(o.code(abroad).into()), steps,
                notes: vec![format!("{}% off, up to {}. You can use it {}. Runs until {}.", o.pct, money(if abroad { o.intl } else { o.dom }), o.times, crate::time::parse_iso(&o.until).map(crate::time::fmt_y).unwrap_or_default()),
                    "Some sites leave taxes and fees out of the discount, so go by the total at the last step.".into()] });
        }
        // 3. points
        for x in mine {
            let to = |p: &str| x.card.to.as_ref().and_then(|t| t.get(p)).and_then(|v| v.as_f64()).filter(|r| *r > 0.0);
            let cash = x.card.cash.as_ref().map(|c| c.per).unwrap_or(0.0);
            let mut push = |prog: &str, miles: f64, ratio: f64, pay: f64, title: String, mut steps: Vec<String>, mut notes: Vec<String>| {
                let need = (miles * ratio).ceil(); let used = need * cash; let save = price - pay - used;
                if x.add_on { notes.push("This is an add-on card: the points sit with the main cardholder, who makes the transfer.".into()); }
                let enough = x.have >= need;
                steps.insert(0, format!("{} {} points to {} ({}). Check there's room on your dates first: a transfer can't be undone.", if enough { "Move" } else { "You'd move" }, n0(need), short(prog), ratio_words(ratio)));
                let w = BookWay { kind: "points", id: format!("points:{}:{}", prog, x.card.id), title, line: if enough { format!("{} {} points", n0(need), x.short) } else { format!("{} {} points · you have {}", n0(need), x.short, n0(x.have)) },
                    pay, back: 0.0, used, save, code: None, steps, notes,
                    pts: Some(PtsUse { g: x.g.clone(), prog: prog.into(), need, have: x.have, ratio, miles, gets: (price - pay).max(0.0) / need, cash }) };
                if enough { ways.push(w) } else { later.push(w) }
            };
            if flight {
                for a in &n.airs {
                    let Some(r) = to(&a.id) else { continue };
                    let (pay, mut notes) = self.award_cash(n, a);
                    let gets = (price - pay) / (a.total * r);
                    if let Some(acc) = to("accor").map(|x| n.per_point / x).filter(|v| *v > gets * 1.2) { notes.insert(0, format!("Each card point covers {} of this flight. At an Accor hotel it covers {}, so if you want both, use them on the hotel first.", rs2(gets), rs2(acc))); }
                    push(&a.id, a.total, r, pay, format!("{} points ticket", short(&a.id)), vec![format!("Book the points ticket with {} and pay about {} in taxes{}.", short(&a.id), money(pay), if n.people > 1 { " for all of you" } else { "" })], notes);
                }
            } else if let Some(r) = to("accor") {
                push("accor", n.accor_pts, r, 0.0, "Accor hotel on points".into(), vec!["Book an Accor hotel (ibis, Novotel, Mercure, Sofitel and others) signed in to your Accor account, and use the points on the bill.".into()],
                    vec![format!("Every {} Accor points take €{} off. Works only where there's an Accor hotel, so check {} has one.", n0(rulebook().accor_per), rulebook().accor_eur, n.to.name)]);
            }
        }
        ways.retain(|w| w.save > 0.0); later.retain(|w| w.save > 0.0);
        ways.sort_by(|a, b| b.save.total_cmp(&a.save)); later.sort_by(|a, b| b.save.total_cmp(&a.save)); later.truncate(2);
        // 4. a card you don't have
        let now_best = ways.first().map(|w| w.save).unwrap_or(0.0);
        let mut get: Option<(String, String, f64, f64)> = None;
        for c in &could {
            let off = self.book_offers(c.card.trip.as_deref(), kind, price, abroad).first().map(|o| o.1).unwrap_or(0.0);
            let s = off.max(best_cash(c, &charge).map(|x| x.1).unwrap_or(0.0));
            let more = s - now_best;
            if more >= 500.0 && get.as_ref().map(|g| more > g.2).unwrap_or(true) { get = Some((c.card.id.clone(), c.card.name(), more, round(c.card.fee0() * 1.18))); }
        }
        Book { what, price, typed: if flight { n.fare_typed } else { n.typed }, ways, later, get, tip: None }
    }
    /// The cash still paid on a points ticket for everyone, and what to know about it.
    fn award_cash(&self, n: &Need, a: &AirOpt) -> (f64, Vec<String>) {
        let rb = rulebook();
        let mut each = n.tax; let mut notes = vec![];
        if a.id == "kf" { each = each.max((48.0 * rb.usd / 100.0).ceil() * 100.0); }
        for (p, q, w) in [(n.from, a.award.from, "starts from"), (n.to, a.award.to, "goes to")] {
            let d = km(p, q);
            if p.id != q.id {
                let hop = if d > 250.0 { fare_guess(p, q, "y") } else { 0.0 };
                each += hop;
                notes.push(format!("The points ticket {} {}, {} km from {}{}.", w, q.name, n0(d), p.name, if hop > 0.0 { format!("; about {} each for that part is counted", money(hop)) } else { String::new() }));
            }
        }
        if a.award.approx { notes.push("This points price is our estimate from nearby routes. Check it with Air India's points calculator.".into()); }
        notes.push("Taxes are a rough figure. Seats on points are limited, so look early.".into());
        (each * n.people as f64, notes)
    }
    /// The best ways to book the flight and the hotel. The same points aren't promised to both.
    pub fn trip_book(&self, m: &TripModel) -> Vec<Book> {
        let n = &m.need; let mine = self.book_mine(m);
        let mut out = vec![];
        if km(n.from, n.to) >= 200.0 { out.push(self.book_one("flight", m, &mine)); }
        if n.stay { out.push(self.book_one("hotel", m, &mine)); }
        if out.len() == 2 {
            let best = |b: &Book| b.ways.first().and_then(|w| w.pts.clone());
            if let (Some(a), Some(b)) = (best(&out[0]), best(&out[1])) {
                if a.g == b.g && a.need + b.need > a.have {
                    // the points go where each one saves more
                    let i = if a.gets >= b.gets { 1 } else { 0 };
                    let mut w = out[i].ways.remove(0);
                    w.notes.insert(0, format!("Your points cover the {} or the {}, not both. They go further on the {}.", out[0].what, out[1].what, out[1 - i].what));
                    out[i].later.insert(0, w);
                    let o = out[1 - i].what;
                    out[i].tip = Some(format!("Your points are kept for the {}, where each one is worth more.", o));
                }
            }
        }
        for b in out.iter_mut() {
            if b.tip.is_none() { if let Some(w) = b.later.first() { let p = w.pts.as_ref().unwrap(); if b.ways.first().map(|x| w.save > x.save).unwrap_or(true) {
                b.tip = Some(format!("{} more points and the {} would save about {}.", n0(p.need - p.have), lower(&w.title), money(w.save))); } } }
        }
        out
    }
    /// The points programmes for this trip: the airlines, then the hotels.
    pub fn trip_systems(&self, m: &TripModel) -> Vec<System> {
        let rb = rulebook_at(self.now()); let n = &m.need;
        let held = self.trip_held(&m.plan);
        let feeds = |p: &str| -> Vec<(String, f64, bool)> {
            let mut v: Vec<(String, f64, bool)> = rb.trip_cards.iter().filter(|c| !rb.trip_left_out.contains(&c.id) || held.contains_key(&c.id)).filter_map(|c| c.to_of(p).map(|r| (c.name.clone(), r, held.contains_key(&c.id)))).collect();
            v.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.total_cmp(&b.1))); v
        };
        let some = |ids: &[&str], r: f64| -> Vec<(String, f64, bool)> { ids.iter().filter_map(|i| rb.trip_card(i)).map(|c| (c.name.clone(), r, held.contains_key(&c.id))).collect() };
        let fare_all = n.fare * n.people as f64;
        let mut out = vec![];
        for a in &n.airs {
            let al = rb.airline(&a.id); let (pay, _) = self.award_cash(n, a);
            let worth = ((fare_all - pay) / a.total).max(0.0);
            let usual = self.rew_partner_value(&a.id);
            let to = if a.award.to.id != n.to.id { format!(" to {}", a.award.to.name) } else { String::new() };
            let from = if a.award.from.id != n.from.id { format!(" from {}", a.award.from.name) } else { String::new() };
            out.push(System { id: a.id.clone(), what: "flight", name: al.name.clone(), price: format!("{}{} {} each way", if a.award.approx { "about " } else { "" }, n0(a.one_way), al.unit),
                line: format!("{} for {}, there and back{}{}{}", n0(a.total), if n.people == 1 { "you".into() } else { format!("{} people", n.people) }, from, to, a.award.via.map(|v| format!(", via {}", v)).unwrap_or_default()),
                worth: Some(worth), rate: if worth >= usual * 1.2 { "Good value" } else if worth >= usual * 0.75 { "Fair" } else { "Poor value" }, feeds: feeds(&a.id), sure: !a.award.approx });
        }
        if n.from.india() && n.to.india() && km(n.from, n.to) >= 200.0 {
            let base = (n.fare_usual.min(n.fare) - n.tax).max(0.0) / 2.0;
            out.push(System { id: "bluchip".into(), what: "flight", name: "IndiGo BluChip".into(), price: format!("about {} BluChips each way", n0((base / 0.5 / 100.0).round() * 100.0)),
                line: "The price in BluChips follows the fare. You earn them by flying IndiGo or with an IndiGo card; we found no card whose points move there.".into(), worth: Some(0.5), rate: "Fair", feeds: vec![], sure: false });
        }
        if n.stay {
            out.push(System { id: "accor".into(), what: "hotel", name: "Accor ALL".into(), price: format!("{} points for the stay", n0(n.accor_pts)),
                line: format!("ibis, Novotel, Mercure, Sofitel and others. Every {} points take €{} off any stay, whatever the season.", n0(rb.accor_per), rb.accor_eur), worth: Some(n.per_point), rate: "Good value", feeds: feeds("accor"), sure: true });
            if n.to.india() {
                out.push(System { id: "itc".into(), what: "hotel", name: "Club ITC".into(), price: format!("about {} Green Points for the stay", n0(n.hotel_cost)), line: "ITC, Welcomhotel, Fortune and Storii hotels. A Green Point is worth about ₹1.".into(),
                    worth: Some(1.0), rate: "Fair", feeds: some(&["hdfc-dcb-metal", "hdfc-regalia-gold", "sbi-miles"], 2.0), sure: false });
                out.push(System { id: "taj".into(), what: "hotel", name: "Taj, with NeuCoins".into(), price: format!("about {} NeuCoins for the stay", n0(n.hotel_cost)), line: "Taj, SeleQtions, Vivanta and Ginger. A NeuCoin is worth ₹1; you earn them on a Tata Neu card and at Tata brands.".into(),
                    worth: Some(1.0), rate: "Fair", feeds: vec![], sure: false });
            }
            out.push(System { id: "marriott".into(), what: "hotel", name: "Marriott Bonvoy".into(), price: "the price changes by hotel and day".into(), line: "Marriott, Courtyard, Fairfield, Westin and others. A point is usually worth ₹0.50 to ₹0.60. Amex points move there 1 for 1.".into(),
                worth: Some(0.55), rate: "Fair", feeds: vec![], sure: false });
        }
        out
    }
}
fn short(p: &str) -> &'static str { match p { "ai" => "Air India", "kf" => "KrisFlyer", _ => "Accor" } }
fn lower(s: &str) -> String { if s.starts_with("Air") || s.starts_with("Kris") || s.starts_with("Accor") { s.into() } else { s.to_lowercase() } }
fn portal(r: &str) -> &'static str { match r { "smartbuy" => "on HDFC SmartBuy", "traveledge" => "on Axis Travel EDGE", "hsbcapp" => "in the HSBC Travel with Points app", "amazonpay" => "with Amazon Pay", _ => "through its portal" } }
fn rs2(v: f64) -> String { format!("₹{:.2}", v) }
/// "₹1.38 a point".
pub fn worth_words(v: f64) -> String { format!("{} a point", rs2(v)) }
impl BookWay {
    pub fn icon(&self, what: &str) -> &'static str { match self.kind { "points" => if what == "flight" { "trips" } else { "bed" }, "code" => "spark", _ => "cards" } }
    /// "saves ₹3,170", or what a plain card payment gives back.
    pub fn save_words(&self) -> String { if self.kind == "card" && self.back <= self.save { format!("{} back", money(self.save)) } else { format!("saves {}", money(self.save)) } }
    /// The sum behind the saving, line by line: (what, how much, a word on it).
    pub fn sums(&self, price: f64) -> Vec<(String, String, String)> {
        let mut v = vec![("The usual price".to_string(), money(price), String::new()), ("You pay".into(), money(self.pay), if self.kind == "points" && self.pay > 0.0 { "taxes, roughly".into() } else { String::new() })];
        if let Some(p) = &self.pts {
            v.push(("Points used".into(), n0(p.need), format!("worth {} if you took cash for them instead", money(self.used))));
            v.push(("You have".into(), n0(p.have), if p.have < p.need { format!("{} short", n0(p.need - p.have)) } else { String::new() }));
            v.push(("Each point covers".into(), rs2(p.gets), format!("against {} as cash", rs2(p.cash))));
        }
        if self.back > 0.0 { v.push(("Points earned back".into(), money(self.back), "at their cash value".into())); }
        v.push(("You save".into(), money(self.save), String::new()));
        v
    }
}
impl Book {
    pub fn title(&self) -> &'static str { if self.what == "flight" { "Flight" } else { "Hotel" } }
    /// Whose price it's all set against.
    pub fn price_words(&self, n: &Need) -> String {
        let of = if self.what == "flight" { format!("{}, there and back", if n.people == 1 { "1 person".into() } else { format!("{} people", n.people) }) } else { format!("{} {}, {} {}", n.nights, if n.nights == 1 { "night" } else { "nights" }, n.rooms, if n.rooms == 1 { "room" } else { "rooms" }) };
        format!("{} · {}", of, if self.typed { "your price" } else { "our rough guess" })
    }
    pub fn way(&self, id: &str) -> Option<&BookWay> { self.ways.iter().chain(&self.later).find(|w| w.id == id) }
}
/// Pages to look up today's price: flights and hotels between the two places (only their names are in the address).
pub fn price_links(n: &Need) -> (String, String) {
    let q = |s: &str| s.replace('\'', "%27").replace(' ', "%20");
    (format!("https://www.google.com/travel/flights?q=flights%20from%20{}%20to%20{}", q(&n.from.name), q(&n.to.name)), format!("https://www.google.com/travel/search?q=hotels%20in%20{}", q(&n.to.name)))
}
/// Places to start from before you type.
pub fn place_ideas() -> Vec<&'static super::places::Place> {
    ["goa-in", "mumbai-in", "bengaluru-in", "jaipur-in", "srinagar-in", "kochi-in", "dubai-ae", "bangkok-th", "singapore-sg", "bali-id", "tokyo-jp", "london-gb"].iter().filter_map(|i| super::places::place(i)).collect()
}
/// "Air India flies there", for a row in the search.
pub fn place_note(p: &super::places::Place) -> String {
    match (p.ai, p.sq) { (true, true) if !p.india() => "Air India, Singapore Airlines".into(), (true, _) => "Air India".into(), (_, true) => "Singapore Airlines".into(), _ => String::new() }
}
/// Why the points programmes stop where they do, when one is missing.
pub fn no_award_words(n: &Need) -> Option<String> {
    let has = |i: &str| n.airs.iter().any(|a| a.id == i);
    if km(n.from, n.to) < 200.0 { return Some(format!("{} and {} are too close to fly between, so only the hotel is compared.", n.from.name, n.to.name)); }
    match (has("ai"), has("kf")) {
        (true, true) => None,
        (true, false) => Some(if n.abroad() { "KrisFlyer has no fixed price for this route.".into() } else { "KrisFlyer isn't listed: Singapore Airlines doesn't fly within India.".into() }),
        (false, true) => Some("Air India isn't listed: it has no points price for this route.".into()),
        _ => Some("Neither Air India nor KrisFlyer has a points price for this route, so paying with the right card is the way to save.".into()),
    }
}
/// What the best cards are ranked on, by name, and what its points are called.
pub fn lead_words(n: &Need) -> (String, String) {
    match n.lead() { "" => (String::new(), "points".into()), "accor" => ("Accor hotels".into(), "points".into()), a => { let l = rulebook().airline(a); (l.short, l.unit) } }
}
pub const ABOUT_BOOK: &str = "Each way is set against the usual price: what you pay, less the points you earn back, plus the points you use. Card points are counted at what the bank gives for them in cash, so using points only wins when the trip gets you more for them. Fares and taxes are rough guesses by distance until you type the price you see; the app can't look up live fares. Hotels are one room for every two people.";
