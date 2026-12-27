//! The engine against figures worked out by hand, on the demo rows (tools/demo/demo-fixture.json): trips on points,
//! rewards (the rulebook, reading what you type, points, caps, values), a card payment marked reversed or refunded, and
//! spending for someone else. These were the old app's checks (tools/rn/*.test.mjs), kept here when it went.
//! The clock is fixed (4 Dec 2026, a day inside the demo's months) so the answers never drift.

use money_core::engine::rulebook::rulebook;
use money_core::engine::*;
use money_core::{shape, time, Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

mod common;
use common::root;

const AT: i64 = 1796400000000;
fn fixture() -> Value { serde_json::from_str(&std::fs::read_to_string(root().join("tools/demo/demo-fixture.json")).unwrap()).unwrap() }
fn make_with(f: &Value, extra_tx: &[Value], extra_notes: &[Value], settings: Option<Value>) -> Engine {
    let mut rows = shape::rows_from_fixture(f);
    rows.tx.extend(extra_tx.iter().cloned());
    if let Some(s) = settings { rows.settings = s.as_array().unwrap().clone(); }
    let notes: Vec<Value> = f["txn_notes"].as_array().cloned().unwrap_or_default().into_iter().chain(extra_notes.iter().cloned()).collect();
    rows.edits = shape::shape_edits(f["payee_rules"].as_array().map(|a| a.as_slice()).unwrap_or(&[]), &notes);
    let mut e = Engine::new();
    e.clock = Some(AT);
    e.ingest(&shape::shape_data(&rows));
    e.resolve_payments();
    e
}
fn make() -> Engine { make_with(&fixture(), &[], &[], None) }
fn near(a: f64, b: f64, tol: f64, msg: &str) { assert!((a - b).abs() < tol, "{}: {} ≠ {}", msg, a, b); }
fn jround(x: f64) -> f64 { (x + 0.5).floor() }
fn by(v: &[(&str, f64)]) -> ByKind { ByKind(v.iter().map(|(k, a)| (k.to_string(), *a)).collect()) }
fn tc(id: &str) -> &'static money_core::engine::rulebook::TripCard { rulebook().trip_card(id).unwrap() }
fn rc(id: &str) -> &'static money_core::engine::rulebook::RewCard { rulebook().rew_card(id).unwrap() }
fn ids(rows: &[TripRow]) -> Vec<String> { rows.iter().map(|x| x.card.id.clone()).collect() }

/* ---------------- trips on points (tools/rn/trips.test.mjs) ---------------- */
#[test]
fn trips_on_points() {
    let mut e = make();
    let d = rulebook();
    // the data hangs together
    let srcs: HashSet<&String> = d.trip_sources.keys().collect();
    for c in &d.trip_cards {
        for s in &c.src { assert!(srcs.contains(s), "{} names a source that isn't listed: {}", c.id, s); }
        assert!(c.earn.base > 0.0 && c.fee >= 0.0 && ["open", "invite", "paused"].contains(&c.status.as_str()), "{}", c.id);
        assert!(c.to_of("ai").is_some() || c.to_of("kf").is_some(), "{} has no airline", c.id);
    }
    for c in &d.countries {
        assert!(srcs.contains(&c.hsrc) && c.hotel.len() == 3 && c.hotel[0] < c.hotel[1] && c.hotel[1] < c.hotel[2], "{} hotel prices", c.id);
        assert!(places::places().iter().any(|p| p.cc.eq_ignore_ascii_case(&c.id)), "{} has no place", c.id);
    }
    assert!(regex::Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap().is_match(&d.trips_checked));

    // the default plan: Delhi to Goa, 2 people, 7 nights, economy, a mid-range hotel
    assert_eq!((e.trip_plan().from.id.as_str(), e.trip_plan().to.id.as_str()), ("delhi-in", "goa-in"));
    e.set_trip("to", json!("tokyo-jp"));
    let p = e.trip_plan();
    assert_eq!((p.to.name.as_str(), p.people, p.nights, p.cabin.as_str(), p.stay, p.hotel, p.air.as_str(), p.when.as_str()), ("Tokyo", 2, 7, "y", true, 1, "", ""));
    let n = Engine::trip_need(&p);
    assert_eq!(n.cabin, "y");
    assert_eq!(n.airs.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["ai", "kf"], "fewest points first");
    assert_eq!((n.preferred.as_str(), n.airline.as_str()), ("ai", "ai"));
    assert_eq!(n.miles(), 30000.0 * 4.0, "Air India: 30,000 each way × 2 people × 2");
    assert_eq!(n.airs[1].total, 42000.0 * 4.0);
    assert_eq!(n.rooms, 1);
    assert_eq!(n.usual, jround(107.0 * d.usd / 50.0) * 50.0, "mid-range room in rupees");
    assert_eq!(n.hotel_cost, n.usual * 7.0);
    let per_pt = d.accor_eur * d.eur / d.accor_per;
    assert_eq!(n.accor_pts, (n.hotel_cost / per_pt / 2000.0).ceil() * 2000.0, "Accor points in blocks of 2,000");

    // earning: HSBC TravelOne, ₹50,000 everyday + ₹10,000 flights + ₹5,000 fuel a month
    let mix = by(&[("other", 50000.0), ("air", 10000.0), ("fuel", 5000.0)]);
    let (pts, spend) = Engine::trip_earn(tc("hsbc-travelone"), &mix);
    assert_eq!(pts, 50000.0 * 0.02 + 10000.0 * 0.04, "2 per ₹100, 4 on flights, nothing on fuel");
    assert_eq!(spend, 60000.0);
    assert_eq!(Engine::trip_earn(tc("axis-horizon"), &by(&[("other", 10000.0), ("air", 10000.0), ("ota", 10000.0)])).0, 200.0 + 500.0 + 200.0, "Horizon");
    assert_eq!(jround(Engine::trip_earn(tc("hdfc-dcb-metal"), &by(&[("grocery", 90000.0)])).0), 2000.0, "Diners Black groceries stop at 2,000 a month");

    // month by month
    let fee = |x: f64| jround(x * 1.18);
    let r = Engine::trip_run(tc("hsbc-travelone"), 14000.0, &mix, 0.0, false);
    assert_eq!((r.months, r.spend, r.fees, r.bonus), (Some(10), 600000.0, fee(4999.0), 0.0));
    let r = Engine::trip_run(tc("hsbc-travelone"), 1400.0 * 24.0, &mix, 0.0, false);
    assert_eq!((r.months, r.fees), (Some(24), 2.0 * fee(4999.0)), "under the ₹8L waiver: a second fee at month 12");
    let r = Engine::trip_run(tc("hsbc-travelone"), 34000.0, &by(&[("other", 100000.0)]), 0.0, false);
    assert_eq!((r.months, r.bonus, r.fees), (Some(12), 10000.0, fee(4999.0)), "+10,000 when the year passes ₹12L");
    let r = Engine::trip_run(tc("axis-horizon"), 6000.0, &by(&[("other", 50000.0)]), 0.0, false);
    assert_eq!((r.months, r.bonus), (Some(1), 5000.0), "Horizon's welcome miles in month 1");
    let r = Engine::trip_run(tc("axis-horizon"), 5000.0 + 12.0 * 1000.0 + 1500.0 + 1000.0, &by(&[("other", 50000.0)]), 0.0, false);
    assert_eq!((r.months, r.fees), (Some(13), 2.0 * fee(3000.0)), "no waiver on Horizon");
    let r = Engine::trip_run(tc("axis-horizon"), 6000.0, &by(&[("other", 50000.0)]), 4000.0, true);
    assert_eq!((r.months, r.fees, r.bonus), (Some(2), 0.0, 0.0), "a card you hold");
    assert_eq!(Engine::trip_run(tc("hdfc-dcb-metal"), 1e9, &by(&[("other", 150000.0)]), 0.0, false).months, None, "never reached");
    assert_eq!(Engine::trip_run(tc("hdfc-dcb-metal"), 25000.0, &by(&[("other", 150000.0)]), 0.0, false).months, Some(3), "3 × 5,000 + 10,000 for the quarter");
    assert_eq!(Engine::trip_run(tc("hsbc-travelone"), 1000.0, &by(&[]), 0.0, false).months, None, "nothing spent");

    // the pace for a date
    let pace = Engine::trip_pace(tc("hsbc-travelone"), 14000.0, &mix, 0.0, false, 5).unwrap();
    assert!((120000.0..=120500.0).contains(&pace), "pace {}", pace);
    assert_eq!(Engine::trip_pace(tc("hsbc-travelone"), 14000.0, &mix, 0.0, false, 0), None);

    // the cards for the airline, best conversion first, whatever the income
    e.set_trip("spend", json!(60000)); e.set_trip("travel", json!(0)); e.set_trip("income", json!(1200000));
    let mut m = e.trip_model();
    let find = |m: &TripModel, id: &str| m.all.iter().find(|x| x.card.id == id).cloned().unwrap();
    assert_eq!(m.need.airline, "ai");
    assert_eq!(ids(&m.best), ["axis-magnus", "axis-horizon", "hsbc-travelone", "icici-times-black", "hdfc-dcb-metal", "hdfc-infinia", "hdfc-regalia-gold", "sbi-aurum", "sbi-miles"]);
    assert!(!m.all.iter().any(|x| x.card.id == "sbi-miles-elite" || x.card.id == "sbi-miles-prime"), "SBI Miles Elite and Prime are off Trips");
    assert_eq!(find(&m, "axis-magnus").rate, 2.4); assert_eq!(find(&m, "sbi-aurum").rate, 0.8);
    assert!((find(&m, "hdfc-regalia-gold").rate - 2.5 / 3.0).abs() < 1e-9);
    for w in m.best.windows(2) { assert!(w[0].rate >= w[1].rate, "ranked by conversion"); }
    let hs = find(&m, "hsbc-travelone");
    let fl = hs.fl.clone().unwrap();
    assert_eq!((fl.prog.as_str(), fl.pts), ("ai", 120000.0));
    assert_eq!(hs.ht.as_ref().unwrap().pts, m.need.accor_pts); assert_eq!(hs.total, 120000.0 + m.need.accor_pts);
    assert_eq!(find(&m, "hdfc-regalia-gold").fl.unwrap().pts, 360000.0, "three Regalia points make one Air India point");
    let au = find(&m, "sbi-aurum");
    assert_eq!(au.fl.as_ref().unwrap().pts, 600000.0); assert!(au.ht.is_none()); assert!(au.warn.iter().any(|w| w.contains("cash")));
    assert_eq!(ids(&m.get), ["axis-horizon", "hsbc-travelone", "sbi-miles"], "what you can get on ₹12L");
    e.set_trip("income", json!(500000)); m = e.trip_model();
    assert_eq!(ids(&m.get), ["sbi-miles"]);
    assert_eq!(ids(&m.best)[0], "axis-magnus", "the ranking doesn't move with the income");
    e.set_trip("income", json!(3000000)); m = e.trip_model();
    let g = ids(&m.get);
    assert!(g.contains(&"axis-magnus".to_string()) && g.contains(&"hdfc-dcb-metal".to_string()) && !g.contains(&"hdfc-infinia".to_string()));

    // the other airline
    e.set_trip("income", json!(1200000)); e.set_trip("air", json!("kf")); m = e.trip_model();
    assert_eq!((m.need.airline.as_str(), m.need.preferred.as_str(), m.need.miles()), ("kf", "ai", 168000.0));
    assert_eq!(ids(&m.best)[..3], ["hdfc-dcb-metal", "hdfc-infinia", "axis-magnus"], "1:1 to KrisFlyer at 3.33 per ₹100 leads");
    assert!(m.off.iter().any(|x| x.card.id == "sbi-aurum") && m.off.iter().any(|x| x.card.id == "sbi-miles"), "cards with no KrisFlyer drop out");
    assert_eq!(find(&m, "hdfc-regalia-gold").fl.unwrap().pts, 336000.0);
    e.set_trip("to", json!("bangkok-th")); assert_eq!(e.trip_plan().air, "", "a chosen airline belongs to its route");
    e.set_trip("to", json!("tokyo-jp"));

    // business class
    e.set_trip("cabin", json!("j")); m = e.trip_model();
    assert_eq!(m.need.cabin, "j"); assert_eq!(m.need.airs.iter().map(|a| (a.id.as_str(), a.one_way)).collect::<Vec<_>>(), [("kf", 88000.0), ("ai", 90000.0)]); assert_eq!(m.need.miles(), 88000.0 * 4.0);
    assert_eq!(find(&m, "hsbc-travelone").fl.unwrap().prog, "kf"); assert!(find(&m, "sbi-miles").fl.is_none());
    e.set_trip("to", json!("goa-in")); m = e.trip_model();
    assert_eq!((m.need.cabin.as_str(), m.need.no_business, m.need.miles()), ("y", true, 5000.0 * 4.0), "within India: no business price in points");
    e.set_trip("cabin", json!("y")); e.set_trip("to", json!("sydney-au")); m = e.trip_model();
    assert_eq!((m.need.preferred.as_str(), m.need.miles()), ("ai", 40000.0 * 4.0), "Australia: Air India asks for less");

    // the hotel: its budget, your own price, or left out
    e.set_trip("to", json!("bangkok-th")); e.set_trip("people", json!(3)); e.set_trip("nights", json!(5)); e.set_trip("hotel", json!(0)); m = e.trip_model();
    assert_eq!(m.need.usual, jround(15.0 * d.usd / 50.0) * 50.0); assert_eq!(m.need.rooms, 2);
    e.set_trip("night", json!(4000)); m = e.trip_model();
    assert_eq!((m.need.hotel_cost, m.need.typed, m.need.miles()), (4000.0 * 2.0 * 5.0, true, 12000.0 * 6.0));
    e.set_trip("stay", json!(false)); m = e.trip_model();
    assert_eq!((m.need.accor_pts, m.need.hotel_cost), (0.0, 0.0));
    let hs = find(&m, "hsbc-travelone");
    assert!(hs.ht.is_none()); assert_eq!(hs.total, 72000.0); assert!(!hs.warn.iter().any(|w| w.contains("cash")));
    e.set_trip("stay", json!(true));
    e.set_trip("to", json!("tokyo-jp")); assert_eq!(e.trip_plan().night, None, "a typed room price doesn't follow you to another country");

    // a date gives a pace: 14 months away, less 2 to book
    let pp = time::parts(e.now());
    let when = time::ym_of(time::local(pp.y, pp.m + 14, 1));
    e.set_trip("when", json!(when)); m = e.trip_model();
    assert_eq!(m.avail, Some(12));
    let h2 = find(&m, "hsbc-travelone");
    let pace = h2.pace.unwrap();
    assert!(pace > 0.0);
    assert!(Engine::trip_run(&h2.card, h2.total, &Engine::trip_scaled(&h2.card, &m.mix.by, pace), 0.0, false).months.unwrap() <= 12, "the pace reaches it in time");

    // your cards
    assert_eq!(ids(&m.yours), ["sbi-miles"]);
    e.set_trip_card("hsbc-travelone", true, 50000.0); m = e.trip_model();
    let mut y = ids(&m.yours); y.sort();
    assert_eq!(y, ["hsbc-travelone", "sbi-miles"]);
    let hs = find(&m, "hsbc-travelone");
    assert_eq!((hs.owned, hs.auto, hs.left), (true, false, hs.total - 50000.0));
    assert_eq!(hs.run.as_ref().unwrap().fees, Engine::trip_run(&hs.card, hs.total, &m.mix.by, 50000.0, false).fees - fee(4999.0), "no joining fee on a card you hold");
    e.set_trip_card("hsbc-travelone", false, 0.0);
    assert_eq!((e.trip_plan().mine.len(), e.trip_plan().pts.len()), (0, 0));
    // a plan saved by the first version (one "style", one card) still means the same
    e.overrides.insert("trip".into(), json!({ "country": "sg", "style": 3, "card": "axis-horizon", "have": 7000 }));
    let p = e.trip_plan();
    assert_eq!((p.from.name.as_str(), p.to.name.as_str()), ("Delhi", "Singapore"), "a country saved before cities");
    assert_eq!((p.cabin.as_str(), p.hotel, p.mine.clone(), p.pts.clone()), ("j", 2, vec!["axis-horizon".to_string()], vec![("axis-horizon".to_string(), 7000.0)]));
    e.set_trip("nights", json!(4));
    let t = e.overrides["trip"].clone();
    assert_eq!((t.get("style"), t.get("card"), &t["cabin"], &t["hotel"], &t["mine"]), (None, None, &json!("j"), &json!(2), &json!(["axis-horizon"])));
    // an add-on says who holds the points; the points you type for it count
    e.reset_trip(); m = e.trip_model();
    let rg = find(&m, "sbi-miles");
    assert_eq!((rg.owned, rg.auto, rg.add_on), (true, true, true)); assert!(rg.warn.iter().any(|w| w.contains("add-on")));
    e.set_trip("to", json!("tokyo-jp")); e.set_trip_card("sbi-miles", false, 90000.0); m = e.trip_model();
    let rg = find(&m, "sbi-miles");
    assert_eq!((rg.owned, rg.have, rg.left), (true, 90000.0, rg.total - 90000.0));

    // your spending by kind
    e.reset_trip(); m = e.trip_model();
    assert!(m.prof.total >= 0.0 && ["months", "month", "none"].contains(&m.prof.basis.as_str()));
    assert_eq!(m.prof.everyday + m.prof.travel + m.prof.noearn, m.prof.total);
    for (desc, cat, kind) in [("IndiGo 6E 204", "Travel", "air"), ("MakeMyTrip", "Travel", "ota"), ("Lemon Tree Hotel Goa", "Travel", "ota"),
        ("Hotel Saravana Bhavan", "Food & dining", "other"), ("HPCL petrol pump", "Other", "fuel"), ("Airtel recharge", "Bills & subscriptions", "utilities"),
        ("Blinkit", "Groceries", "grocery"), ("Swiggy", "Food & dining", "other")] {
        assert_eq!(Engine::trip_kind(desc, cat), kind, "{}", desc);
    }
}

/* ---------------- any city to any city ---------------- */
#[test]
fn places_and_their_points() {
    use places::*;
    let ids: HashSet<&String> = places().iter().map(|p| &p.id).collect();
    assert_eq!(ids.len(), places().len(), "no place twice");
    for p in places() { assert!(!p.country().is_empty(), "{} has no country", p.id); assert!(p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0 && room_guess(p)[0] < room_guess(p)[1], "{}", p.id); }
    let at = |id: &str| place(id).unwrap_or_else(|| panic!("{}", id));
    // the search: names, old names, codes, states, countries, and one slip
    let first = |q: &str| find_places(q, 5).first().map(|p| p.name.clone()).unwrap_or_default();
    for (q, n) in [("goa", "Goa"), ("Bombay", "Mumbai"), ("bangalore", "Bengaluru"), ("banglore", "Bengaluru"), ("  KASHMIR ", "Srinagar"), ("vizag", "Visakhapatnam"), ("maldives", "Male"), ("japan", "Tokyo"),
        ("lond", "London"), ("jfk", "New York"), ("zürich", "Zurich"), ("machu picchu", "Cusco"), ("kerala", "Kochi"), ("thailand", "Bangkok")] { assert_eq!(first(q), n, "{}", q); }
    assert!(find_places("qqqq", 5).is_empty() && find_places("", 5).is_empty());
    near(km(at("delhi-in"), at("mumbai-in")), 1140.0, 25.0, "Delhi to Mumbai");

    // within India: prices read for the route, and an estimate by distance for the rest
    let ai = |a: &str, b: &str| air_india(at(a), at(b));
    for (a, b, y) in [("delhi-in", "goa-in", 5000.0), ("goa-in", "delhi-in", 5000.0), ("bengaluru-in", "chennai-in", 1500.0), ("delhi-in", "srinagar-in", 7000.0)] {
        let x = ai(a, b).unwrap(); assert_eq!((x.y, x.j, x.approx), (y, None, false), "{} {}", a, b); assert!(krisflyer(at(a), at(b)).is_none(), "KrisFlyer has nothing within India");
    }
    let x = ai("mumbai-in", "kolkata-in").unwrap(); assert_eq!((x.y, x.approx), (6500.0, true));
    let x = ai("delhi-in", "manali-in").unwrap(); assert_eq!((x.y, x.to.name.as_str()), (3000.0, "Chandigarh"), "the nearest airport");
    for (a, b) in [("delhi-in", "agra-in"), ("bengaluru-in", "mysuru-in"), ("mumbai-in", "pune-in")] { assert!(ai(a, b).is_none(), "{} to {} isn't a flight", a, b); }

    // abroad, by region; from a city the price isn't read from, the hop to Delhi is on top
    for (b, y, j) in [("dubai-ae", 12000.0, 50000.0), ("bali-id", 12000.0, 50000.0), ("tokyo-jp", 30000.0, 90000.0), ("kyoto-jp", 30000.0, 90000.0), ("hanoi-vn", 30000.0, 90000.0), ("ho-chi-minh-city-vn", 12000.0, 50000.0),
        ("london-gb", 35000.0, 100000.0), ("new-york-us", 40000.0, 130000.0), ("melbourne-au", 40000.0, 130000.0), ("toronto-ca", 50000.0, 130000.0), ("kathmandu-np", 10000.0, 40000.0)] {
        for x in [ai("delhi-in", b).unwrap(), ai(b, "delhi-in").unwrap()] { assert_eq!((x.y, x.j, x.approx), (y, Some(j), false), "{}", b); }
    }
    let x = ai("patna-in", "singapore-sg").unwrap(); assert_eq!((x.y, x.approx, x.via), (12000.0 + 5500.0, true, Some("Delhi")));
    assert!(ai("delhi-in", "lima-pe").is_none() && ai("london-gb", "new-york-us").is_none());

    // KrisFlyer: the chart reads the same both ways, and a city without Singapore Airlines uses its nearest, at home first
    for a in 0..13 { for b in 0..13 { assert_eq!((KF_Y[a][b], KF_J[a][b]), (KF_Y[b][a], KF_J[b][a]), "zones {} and {}", a + 1, b + 1); assert_eq!(KF_Y[a][b] == 0.0, KF_J[a][b] == 0.0); } }
    let kf = |a: &str, b: &str| krisflyer(at(a), at(b));
    let x = kf("patna-in", "singapore-sg").unwrap(); assert_eq!((x.y, x.j, x.from.name.as_str(), x.via), (19000.0, Some(45000.0), "Kolkata", None));
    let x = kf("tokyo-jp", "sydney-au").unwrap(); assert_eq!((x.y, x.j, x.via), (44500.0, Some(108500.0), Some("Singapore")));
    assert!(kf("delhi-in", "london-gb").is_none(), "not on the chart");
}

/* ---------------- the best way to book ---------------- */
#[test]
fn the_best_way_to_book() {
    let mut e = make();
    let flight = |e: &Engine| e.trip_book(&e.trip_model()).into_iter().find(|b| b.what == "flight").unwrap();
    let hotel = |e: &Engine| e.trip_book(&e.trip_model()).into_iter().find(|b| b.what == "hotel").unwrap();
    let on = |e: &mut Engine, d: &str| e.clock = Some(time::parse_iso(d).unwrap() + 12 * 3600 * 1000);
    // Delhi to Goa, two people, ₹10,000 each there and back; an HSBC TravelOne with no points, and no code for it
    e.set_trip("fare", json!(10000)); e.set_trip_card("hsbc-travelone", true, 0.0);
    let b = flight(&e);
    assert_eq!((b.price, b.typed), (20000.0, true));
    assert!(b.ways.iter().chain(&b.soon).all(|w| w.kind != "code"));
    // 20,000 points short: shown as something to save up for
    assert_eq!(b.later[0].pts.as_ref().map(|p| (p.need, p.have)), Some((20000.0, 0.0)));
    assert!(b.tip.as_deref().unwrap().starts_with("20,000 more points"), "{:?}", b.tip);

    // with the points: 5,000 × 2 people × 2 ways = 20,000; ₹2,400 taxes; the points would be ₹5,000 of gift cards
    e.set_trip_card("hsbc-travelone", true, 20000.0); e.set_trip("stay", json!(false));
    let b = flight(&e); let w = &b.ways[0];
    assert_eq!((w.kind, w.pay, w.used, w.save), ("points", 2400.0, 5000.0, 12600.0));
    assert_eq!(b.ways[1].kind, "card", "paying by card is next best");
    near(w.pts.as_ref().unwrap().gets, 0.88, 1e-9, "17,600 covered by 20,000 points");
    // the hotel wants the same points (14,000 Accor points): they go there, where each covers more, and the flight falls back to a card
    e.set_trip("stay", json!(true));
    let h = hotel(&e);
    assert_eq!((h.ways[0].kind, h.ways[0].pay, h.ways[0].pts.as_ref().unwrap().need), ("points", 0.0, 14000.0));
    let b = flight(&e);
    assert_eq!((b.ways[0].kind, b.later[0].kind), ("card", "points"), "20,000 + 14,000 is more than the 20,000 there are");
    assert!(b.tip.as_deref().unwrap().contains("kept for the hotel"), "{:?}", b.tip);
    e.set_trip_card("hsbc-travelone", true, 34000.0);
    assert_eq!((flight(&e).ways[0].kind, hotel(&e).ways[0].kind), ("points", "points"), "enough for both");
    e.set_trip_card("hsbc-travelone", false, 0.0);

    // codes. Axis's long weekend one runs only on its own dates: 22 to 24 December is one of them
    e.set_trip_card("axis-horizon", true, 0.0); on(&mut e, "2026-12-22");
    let code = |b: &Book| b.ways.iter().find(|w| w.kind == "code").cloned();
    let w = code(&flight(&e)).unwrap();
    // 10% of 20,000 is 2,000, and the most it gives is 1,800
    assert_eq!((w.pay, w.code.as_deref()), (18200.0, Some("MMTAXISFEST"))); assert!(w.save >= 1800.0 && w.notes[0].contains("22 Dec to 24 Dec, 14 Jan to 16 Jan"), "{:?}", w.notes);
    // the day after it's something to wait for, with its next day
    on(&mut e, "2026-12-25"); let b = flight(&e);
    assert!(code(&b).is_none()); assert_eq!((b.soon[0].pay, b.soon[0].line.as_str()), (18200.0, "from Thu 14 Jan · code MMTAXISFEST with Axis Horizon"));
    assert!(b.way(&b.soon[0].id).unwrap().steps[0].starts_with("On Thu 14 Jan, find the flight on MakeMyTrip"));
    // but not when the trip is before then
    on(&mut e, "2027-01-20"); assert!(flight(&e).soon[0].line.starts_with("from Wed 10 Mar"));
    e.set_trip("when", json!("2027-02")); assert!(flight(&e).soon.is_empty()); e.set_trip("when", json!("")); on(&mut e, "2026-12-25");
    // under the smallest booking there's nothing
    e.set_trip("fare", json!(3000)); assert!(flight(&e).soon.is_empty());
    // abroad on a Wednesday: 8% of 80,000 = 6,400 beats the long weekend's ₹5,000; the day before it's one to wait for
    e.set_trip("to", json!("dubai-ae")); e.set_trip("fare", json!(40000)); on(&mut e, "2026-12-23");
    let b = flight(&e); assert_eq!((code(&b).unwrap().pay, code(&b).unwrap().code.as_deref()), (73600.0, Some("MMTAXIS"))); assert!(b.soon.is_empty());
    on(&mut e, "2026-12-22"); let b = flight(&e); assert_eq!(code(&b).unwrap().pay, 75000.0); assert!(b.soon[0].line.starts_with("from Wed 23 Dec"), "{}", b.soon[0].line);
    // business class has its own code
    e.set_trip("cabin", json!("j")); e.set_trip("fare", json!(40000)); on(&mut e, "2026-12-23"); assert_eq!((code(&flight(&e)).unwrap().pay, code(&flight(&e)).unwrap().code.as_deref()), (67500.0, Some("MMTAXISBIZINT")));
    e.set_trip("cabin", json!("y")); e.set_trip_card("axis-horizon", false, 0.0);
    // HDFC shows the code on its own page, so there's none to give; ₹350 for each of two people
    e.set_trip("to", json!("goa-in")); e.set_trip("fare", json!(10000)); e.set_trip_card("hdfc-regalia-gold", true, 0.0);
    let w = code(&flight(&e)).unwrap(); assert_eq!((w.pay, w.code.clone(), w.title.as_str()), (19300.0, None, "₹700 off on Cleartrip")); assert!(w.steps[1].contains("HDFC Bank's offers page"));
    // the last day, and the day after
    on(&mut e, "2026-12-31"); assert!(code(&flight(&e)).is_some()); on(&mut e, "2027-01-01"); assert!(code(&flight(&e)).is_none() && flight(&e).soon.is_empty(), "over");
    e.clock = Some(AT);
    // every offer: a real card, a source, dates that make sense, and one kind of discount
    for o in &rulebook().offers {
        assert!(o.cards.iter().all(|c| rulebook().rew_card(c).is_some()) && rulebook().trip_sources.contains_key(&o.src) && o.from <= o.until && ["flights", "hotels"].contains(&o.kind.as_str()), "{}", o.id);
        assert_eq!([o.pct > 0.0, o.flat > 0.0, o.each > 0.0].iter().filter(|x| **x).count(), 1, "{}", o.id);
        assert!(o.windows.iter().all(|w| w.0 <= w.1 && w.0 >= o.from && w.1 <= o.until), "{}", o.id);
    }
    // a card the rulebook doesn't have goes by its bank's name; a shop's own card is left out
    let ici = rulebook().offers.iter().find(|o| o.id == "icici-goibibo-flights").unwrap();
    assert!(ici.on_card(None, "ICICI Coral") && !ici.on_card(None, "Amazon Pay ICICI") && !ici.on_card(Some("icici-amazon-pay"), "") && !ici.on_card(None, "Axis Ace"));
    let mon = time::parse_iso("2026-12-28").unwrap(); assert!(ici.runs(mon) && !ici.runs(time::add_days(mon, 1)));

    // a route neither airline has a price for still says how to pay, and ranks the cards on the hotel
    e.set_trip("to", json!("lima-pe")); let m = e.trip_model();
    assert_eq!((m.need.airs.len(), m.need.airline.as_str(), m.need.lead()), (0, "", "accor"));
    assert!(!flight(&e).ways.is_empty() && flight(&e).later.is_empty() && !m.best.is_empty());
    e.set_trip("stay", json!(false)); let m = e.trip_model();
    assert!(m.best.is_empty() && e.trip_book(&m).len() == 1);
    // the same city, or a short drive: only the hotel
    e.set_trip("stay", json!(true)); e.set_trip("from", json!("mumbai-in")); e.set_trip("to", json!("pune-in"));
    assert_eq!(e.trip_book(&e.trip_model()).iter().map(|b| b.what).collect::<Vec<_>>(), ["hotel"]);

    // turning the trip round, and picking the other end's city
    e.set_trip("swap", json!(true)); let p = e.trip_plan(); assert_eq!((p.from.name.as_str(), p.to.name.as_str(), p.fare), ("Pune", "Mumbai", None));
    e.set_trip("to", json!("pune-in")); let p = e.trip_plan(); assert_eq!((p.from.name.as_str(), p.to.name.as_str()), ("Mumbai", "Pune"));

    // the programmes: within India IndiGo, ITC and Taj are there too, marked as not confirmed
    e.set_trip("from", json!("delhi-in")); e.set_trip("to", json!("goa-in"));
    let ids = |e: &Engine| e.trip_systems(&e.trip_model()).into_iter().map(|s| (s.id, s.sure)).collect::<Vec<_>>();
    let want = |v: &[(&str, bool)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
    assert_eq!(ids(&e), want(&[("ai", true), ("bluchip", false), ("accor", true), ("itc", false), ("taj", false), ("marriott", false)]));
    e.set_trip("to", json!("singapore-sg"));
    assert_eq!(ids(&e), want(&[("ai", true), ("kf", true), ("accor", true), ("marriott", false)]));
}

#[test]
fn a_trip_as_a_goal() {
    let mut e = make();
    let tg = |e: &Engine| { let m = e.trip_model(); let b = e.trip_book(&m); (e.trip_goal(&m, &b).unwrap(), b.iter().map(|b| b.ways.first().map(|w| w.pay).unwrap_or(b.price)).sum::<f64>()) };
    let n0 = e.goals.len();
    let (t, cost) = tg(&e);
    assert!(t.target >= cost && t.target - cost < 100.0, "the best ways' cost, rounded up"); assert_eq!((t.on.clone(), t.guess), (None, true));
    // it's 4 December: half a year on is the end of June, seven months' money from December's
    assert_eq!((t.date.as_str(), t.name.as_str()), ("2027-06-30", "Trip to Goa")); assert_eq!(t.month, (t.target / 6.0).ceil());
    e.set_trip("when", json!("2027-04"));
    let (t, _) = tg(&e); assert_eq!((t.date.as_str(), t.month), ("2027-03-31", (t.target / 3.0).ceil()));
    let msg = e.save_trip_goal().unwrap(); assert_eq!(msg, format!("On Plan: {} a month", money_core::fmt::money(t.month)));
    assert_eq!(e.goals.len(), n0 + 1);
    let g = e.goal_plan(&e.pay_cycle()).into_iter().find(|r| r.g.name == "Trip to Goa").unwrap(); assert_eq!((g.g.target, g.need), (t.target, t.month));
    let (t, _) = tg(&e); assert!(t.on.is_some() && t.same); assert_eq!(t.button(), "");
    // another month, or a different price: the same goal is brought up to date, not a second one, and what's in it stays
    let id = t.on.clone().unwrap(); e.add_contrib(&id, "1000", "2026-12-04");
    e.set_trip("when", json!("2027-05")); e.set_trip("people", json!(3)); let (t, _) = tg(&e); assert!(!t.same); assert_eq!(t.button(), "Update the goal");
    e.save_trip_goal().unwrap(); assert_eq!(e.goals.len(), n0 + 1);
    let g = e.goal_plan(&e.pay_cycle()).into_iter().find(|r| r.g.id == id).unwrap(); assert_eq!((g.g.target, g.g.date.as_str(), g.saved), (t.target, "2027-04-30", 1000.0));
    // next month: only what's left of this one
    e.set_trip("when", json!("2027-01")); assert_eq!(tg(&e).0.date, "2026-12-31");
    // it's saved with the rest, and removed on Plan it can be added again
    assert!(e.save_blob()["goals"].as_array().unwrap().iter().any(|g| g["trip"] == "goa-in"));
    e.del_goal(&id); assert!(tg(&e).0.on.is_none());
}

#[test]
fn category_limits() {
    let mut e = make();
    assert!(e.limit_rows("2026-12").is_empty());
    let c = e.spend_model("2026-12").cats.into_iter().find(|c| money_core::engine::not_spending(&c.name) == false && c.amt > 100.0).unwrap();
    // 80% exactly is a warning, a rupee over the limit is an alert
    for (limit, tone) in [(c.amt / 0.79, ""), (c.amt / 0.8, "warn"), (c.amt, "warn"), (c.amt - 2.0, "alert")] {
        assert_eq!(e.set_limit(&c.name, &format!("{}", limit.round())), "");
        let r = &e.limit_rows("2026-12")[0]; assert_eq!((r.cat.as_str(), r.spent), (c.name.as_str(), c.amt));
        assert!(r.tone() == tone || (limit.round() != limit && (r.pct() - 80.0).abs() < 0.1), "{} of {}: {}", r.spent, r.limit, r.tone());
    }
    assert!(e.save_blob()["overrides"]["limits"][&c.name].is_number());
    assert_eq!(e.limits_model()[0]["ym"], "2026-12");
    assert_ne!(e.set_limit("Investments", "100"), ""); assert_ne!(e.set_limit(&c.name, "-5"), "");
    e.set_limit("Health", "1,500"); assert_eq!(e.limit_of("Health"), Some(1500.0)); assert_eq!(e.limit_rows("2026-12").len(), 2);
    for x in ["Health", c.name.as_str()] { assert_eq!(e.set_limit(x, ""), ""); }
    assert!(e.overrides.get("limits").is_none() && e.limit_rows("2026-12").is_empty());
    let ch = e.limit_choices(); assert!(ch.iter().any(|x| x.cat == c.name && x.spent == c.amt) && ch.iter().all(|x| !money_core::engine::not_spending(&x.cat)));
}

/// A subscription paid from the bank by UPI AutoPay is spending, and shows with the subscriptions; a card bill's isn't.
#[test]
fn a_upi_autopay_subscription() {
    let f = fixture();
    let bank = f["transactions"].as_array().unwrap().iter().find(|t| t["accounts"]["kind"] == "bank" && t["direction"] == "out").cloned().unwrap();
    let pay = |i: usize, day: &str, text: &str, paise: i64| { let mut t = bank.clone(); t["source_ref"] = json!(format!("ap{}", i)); t["occurred_at"] = json!(format!("{}T05:00:00+00:00", day)); t["amount"] = json!(paise);
        t["description"] = json!(text); t["snippet"] = json!(text); t["counted"] = json!(false); t["categories"] = json!({ "name": "Cash & transfers" }); t["sheet_row"] = json!(90000 + i); t };
    let sub = "UPI AutoPay to CULTFIT HEALTHCARE cultfit@upi"; let bill = "CC 000XXXX1234 AUTOPAY SI-TAD";
    let e = make_with(&f, &[pay(1, "2026-10-02", sub, 11900), pay(2, "2026-11-02", sub, 11900), pay(3, "2026-12-02", sub, 11900), pay(4, "2026-12-03", bill, 500000)], &[], None);
    let tx: Vec<_> = e.tx_for(Some("2026-12"), false).into_iter().filter(|x| x.t.id.contains("ap")).map(|x| (x.t.amt, x.t.counted)).collect();
    assert!(tx.contains(&(119.0, true)) && tx.contains(&(5000.0, false)), "{:?}", tx);
    let s = e.subs_model(); assert!(s.list.iter().any(|x| x.name.to_lowercase().contains("cultfit") && x.amt == 119.0), "{:?}", s.list.iter().map(|x| (&x.name, x.amt)).collect::<Vec<_>>());
}

/* ---------------- rewards (tools/rn/rewards.test.mjs) ---------------- */
fn sp(amt: f64, kind: &str, shop: Option<&str>, online: bool, intl: bool) -> Spend {
    Spend { amt: Some(amt), kind: kind.into(), shop: shop.map(String::from), online, intl, ..Default::default() }
}
fn way(e: &Engine, c: &str, s: &Spend, used: &HashMap<String, f64>, route: &str) -> Way {
    e.rew_ways(rc(c), s, used, e.now()).into_iter().find(|w| w.route == route).unwrap_or_else(|| panic!("{} has no {} way", c, route))
}

#[test]
fn rewards() {
    let mut e = make();
    let d = rulebook();
    let none = HashMap::new();
    // the rulebook hangs together
    let srcs: HashSet<&String> = d.rew_sources.keys().collect();
    let kinds: HashSet<&str> = d.kinds.iter().map(|k| k.id.as_str()).collect();
    let shops: HashSet<&str> = d.shops.iter().map(|s| s.id.as_str()).collect();
    assert!(regex::Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap().is_match(&d.rew_checked));
    for c in &d.rew_cards {
        assert!(c.name.is_some() && c.bank.is_some() && c.base > 0.0 && c.fee0() >= 0.0 && ["open", "invite", "paused"].contains(&c.status.as_str()), "{}", c.id);
        assert!(c.cash.as_ref().map(|x| x.per > 0.0 && !x.how.is_empty()).unwrap_or(false), "{} cash value", c.id);
        if let Some(t) = &c.trip { assert!(d.trip_card(t).is_some(), "{} trip card", c.id); }
        let _ = &srcs;
        for k in &c.no { assert!(kinds.contains(k.as_str()), "{} no: {}", c.id, k); }
        for b in &c.bonus {
            for m in b.merchants.iter().flatten() { assert!(shops.contains(m.as_str()), "{} bonus shop {}", c.id, m); }
            for k in b.kinds.iter().flatten() { assert!(kinds.contains(k.as_str()), "{} bonus kind {}", c.id, k); }
            assert!(b.rate > c.base, "{} {}", c.id, b.label);
        }
        for r in &c.routes {
            for k in r.kinds.iter().flat_map(|m| m.keys()) { assert!(kinds.contains(k.as_str()), "{} route kind {}", c.id, k); }
            for m in r.merchants.iter().flat_map(|m| m.keys()) { assert!(shops.contains(m.as_str()), "{} route shop {}", c.id, m); }
        }
        if c.unit == "points" { assert!(c.to.as_ref().map(|t| t.values().any(|v| v.as_f64().unwrap_or(0.0) != 0.0)).unwrap_or(false), "{} has no transfer partner", c.id); }
    }
    assert_eq!(d.rew_cards.iter().map(|c| &c.id).collect::<HashSet<_>>().len(), d.rew_cards.len(), "a card is listed twice");

    // what you type is read the way you mean it
    let s = rew_parse("₹40k flight to Tokyo"); assert_eq!((s.amt, s.kind.as_str(), s.shop.clone(), s.intl), (Some(40000.0), "flights", None, false));
    let s = rew_parse("new iPhone 16 for 79,900"); assert_eq!((s.amt, s.kind.as_str()), (Some(79900.0), "electronics"));
    let s = rew_parse("iPhone on Amazon 1.2 lakh"); assert_eq!((s.amt, s.kind.as_str(), s.shop.as_deref()), (Some(120000.0), "electronics", Some("amazon")));
    let s = rew_parse("Swiggy order"); assert_eq!((s.amt, s.kind.as_str(), s.shop.as_deref(), s.online), (None, "food", Some("swiggy"), true));
    let s = rew_parse("Instamart groceries 900"); assert_eq!((s.kind.as_str(), s.shop.as_deref()), ("grocery", Some("instamart")));
    let s = rew_parse("dinner in Dubai 5000"); assert_eq!((s.kind.as_str(), s.intl, s.online), ("dining", true, false));
    let s = rew_parse("Goa resort 3 nights 24000"); assert_eq!((s.kind.as_str(), s.amt), ("hotels", Some(24000.0)));
    assert_eq!(rew_parse("petrol").kind, "fuel");
    let s = rew_parse("electricity bill 2500"); assert_eq!((s.kind.as_str(), s.amt), ("utilities", Some(2500.0)));
    assert!(rew_parse("$120 on a US website").intl);
    let s = rew_parse("shoes at the mall 3000"); assert_eq!((s.kind.as_str(), s.online), ("fashion", false));

    // Regalia Gold on SmartBuy hotels: 10×, 2,000 extra points a day, worth most through Accor
    let w = way(&e, "hdfc-regalia-gold", &sp(20000.0, "hotels", None, true, false), &none, "smartbuy");
    near(w.pts, 2500.0, 0.01, "points"); near(w.worth.cash, 1250.0, 0.01, "cash at ₹0.50");
    assert_eq!(w.worth.partner.as_deref(), Some("accor")); near(w.worth.miles, 2625.0, 0.01, "Accor value");
    assert!(w.notes.iter().any(|t| t.contains("2,000 extra points a day")));

    // SmartBuy vouchers stop at the 3,000-point monthly cap; the base points still come
    let mut used = HashMap::new();
    used.insert(rew_key(&money_core::engine::rulebook::Cap { id: "sb-v".into(), max: 0.0, per: "month".into(), on: String::new() }, e.now()), 2500.0);
    let w = way(&e, "hdfc-regalia-gold", &sp(10000.0, "food", Some("swiggy"), true, false), &used, "smartbuy-v");
    near(w.pts, 750.0, 0.01, "points"); assert!(w.capped);
    near(way(&e, "hdfc-regalia-gold", &sp(10000.0, "food", Some("swiggy"), true, false), &none, "card").pts, 250.0, 0.01, "on the card");

    // Amazon Pay ICICI: 5% on Amazon with Prime, 3% without, 2% at an Amazon Pay partner
    near(way(&e, "icici-amazon-pay", &sp(80000.0, "electronics", Some("amazon"), true, false), &none, "card").pts, 4000.0, 0.01, "Prime");
    e.overrides.insert("rew".into(), json!({ "prime": false }));
    near(way(&e, "icici-amazon-pay", &sp(80000.0, "electronics", Some("amazon"), true, false), &none, "card").pts, 2400.0, 0.01, "no Prime");
    e.overrides.remove("rew");
    near(way(&e, "icici-amazon-pay", &sp(600.0, "food", Some("swiggy"), true, false), &none, "amazonpay").pts, 12.0, 0.01, "partner");
    near(way(&e, "icici-amazon-pay", &sp(2500.0, "utilities", None, true, false), &none, "card").pts, 0.0, 0.01, "a bill paid straight to the company");

    // caps in rupees: SBI Cashback's 5% online stops at ₹2,000 a statement
    near(way(&e, "sbi-cashback", &sp(50000.0, "shopping", None, true, false), &none, "card").pts, 2000.0, 0.01, "online");
    near(way(&e, "sbi-cashback", &sp(50000.0, "shopping", None, false, false), &none, "card").pts, 500.0, 0.01, "in a shop: 1%");

    // spending that earns nothing, and a foreign currency with the markup taken off
    for c in &d.rew_cards { near(way(&e, &c.id, &sp(3000.0, "fuel", None, false, false), &none, "card").pts, 0.0, 0.01, &format!("{} fuel", c.id)); }
    let w = way(&e, "sbi-aurum", &sp(10000.0, "dining", None, false, true), &none, "card");
    near(w.pts, 400.0, 0.01, "points"); near(w.fee.unwrap_or(0.0), 199.0, 0.01, "markup"); near(w.net, 100.0 - 199.0, 0.01, "net");
    near(way(&e, "hsbc-live-plus", &sp(10000.0, "dining", None, true, true), &none, "card").pts, 0.0, 0.01, "Live+ abroad");

    // the income bar: only cards open to you, and invitation-only ones never
    let inc = Income { amt: Some(1221600.0), from: Some("salary".into()) };
    assert!(!rew_can_get(rc("hdfc-regalia-gold"), &inc), "₹18L card on ₹12.2L");
    assert!(rew_can_get(rc("hdfc-millennia"), &inc));
    assert!(rew_can_get(rc("sbi-cashback"), &inc), "no published bar");
    assert!(!rew_can_get(rc("hdfc-infinia"), &Income { amt: Some(1e8), from: None }), "invitation only");
    assert_eq!(e.rew_income().amt, Some(jround(e.offer.gross * 12.0)), "the demo's gross pay × 12");

    // the search: your best card first, and only cards you could get that do better
    let r = e.rew_search(&rew_parse("new iPhone 80000"));
    let top = r.top.clone().unwrap();
    assert_eq!(top.card.id, "icici-amazon-pay"); assert_eq!(top.best.as_ref().unwrap().at.as_deref(), Some("amazon")); near(top.best.as_ref().unwrap().net, 4000.0, 0.01, "5% on Amazon");
    for x in &r.could { assert!(rew_can_get(x.card, &r.income), "{}", x.card.id); }
    assert!(!r.could.iter().any(|x| x.card.id == "icici-amazon-pay" || x.card.id == "sbi-miles"), "a card you hold isn't offered");
    let n = e.rew_search(&rew_parse("petrol 3000"));
    assert!(!n.top.and_then(|t| t.best).map(|b| b.net > 0.0).unwrap_or(false));

    // the tab: this month's points, what was left on the table, the next card, milestones
    let m = e.rewards_model();
    let shop = m.month.iter().find(|h| h.card.map(|c| c.id == "icici-amazon-pay").unwrap_or(false)).unwrap();
    let list: Vec<Row> = rew_spends(e.tx_for(Some(&time::ym_of(e.now())), false)).into_iter().filter(|x| x.card.as_deref() == Some(shop.g.as_str())).collect();
    let ap = rc("icici-amazon-pay");
    let want: f64 = list.iter().map(|x| { let s = Engine::rew_tx_spend(x); if ap.no.contains(&s.kind) || s.kind == "utilities" { 0.0 } else { x.t.amt * if s.shop.as_deref() == Some("amazon") { 5.0 } else { 1.0 } / 100.0 } }).sum();
    near(shop.pts, want, 0.01, "Amazon Pay ICICI cashback this month");
    assert!(m.missed.could >= m.missed.got - 0.01 && m.missed.gap >= 0.0);
    for r in &m.next.rows { assert!(rew_can_get(r.card, &m.income)); near(r.net, r.year - r.fee, 0.01, &r.card.id); }
    for w in m.next.rows.windows(2) { assert!(w[0].net >= w[1].net, "sorted"); }
    for g in &m.goals { assert!(g.target > 0.0 && g.done >= 0.0); }

    // each card's breakdown adds up, and the missed spends say which card to use
    for h in m.month.iter().filter(|h| h.card.is_some()) {
        near(h.items.iter().map(|x| x.pts).sum(), h.pts, 0.01, &format!("{}: every spend's points", h.short));
        near(h.ways.iter().map(|w| w.pts).sum(), h.pts, 0.01, &format!("{}: the ways add up", h.short));
        near(h.ways.iter().map(|w| w.amt).sum(), h.spent, 0.01, &format!("{}: spent", h.short));
        assert_eq!(h.items.len(), h.n);
        for x in &h.items { assert!(!x.how.is_empty() && (x.pts > 0.0 || x.how == "Earns nothing"), "{}", x.desc); }
    }
    for t in &m.missed.tips { assert!(t.n > 0 && t.gap >= 1.0 && !t.from.is_empty(), "{}", t.kind_name); }
    assert!(m.missed.tips.iter().map(|t| t.gap).sum::<f64>() <= m.missed.gap + 0.01, "the tips are part of the gap");
    for r in &m.next.rows { assert!(r.pts_year >= 0.0, "{}", r.card.id); }

    // cards you asked to drop aren't offered (HSBC); their rules still work
    for id in ["hsbc-travelone", "hsbc-live-plus"] { assert!(!rew_can_get(rc(id), &Income { amt: Some(1e8), from: None }), "{}", id); }
    assert!(!m.next.rows.iter().any(|r| r.card.bank.as_deref() == Some("HSBC")), "not in Your next card");
    assert!(!e.rew_search(&rew_parse("flight to Tokyo 40000")).could.iter().any(|x| x.card.bank.as_deref() == Some("HSBC")), "not in If you had…");
    assert!(e.rew_ways(rc("hsbc-travelone"), &Spend { amt: Some(1000.0), kind: "flights".into(), ..Default::default() }, &none, e.now())[0].pts > 0.0);

    // what you rule out stays out: "non SmartBuy", "not on MakeMyTrip", "booked direct"
    let p = rew_parse("12.5k on non smartbuy hotel");
    assert_eq!((p.kind.as_str(), p.shop.clone(), p.amt, p.not.clone()), ("hotels", None, Some(12500.0), vec!["smartbuy".to_string()]));
    let rg = rc("hdfc-regalia-gold");
    assert!(e.rew_ways(rg, &rew_parse("12.5k hotel"), &none, e.now()).iter().any(|w| w.route == "smartbuy"), "no channel named: SmartBuy is still a way");
    assert!(!e.rew_ways(rg, &p, &none, e.now()).iter().any(|w| w.route.starts_with("smartbuy")), "non SmartBuy: no SmartBuy way");
    assert_eq!(rew_parse("12.5k hotel on smartbuy").shop.as_deref(), Some("smartbuy"));
    assert_eq!(rew_parse("flight 20k not on makemytrip").not, ["makemytrip"]);
    assert!(!e.rew_search(&rew_parse("flight 20k not on makemytrip")).yours.iter().any(|y| y.ways.iter().any(|w| w.at.as_deref() == Some("makemytrip"))), "MakeMyTrip isn't offered");
    let dn = rew_parse("hotel 8000 booked direct").not;
    for id in ["smartbuy", "traveledge", "hsbcapp", "makemytrip", "cleartrip", "goibibo"] { assert!(dn.iter().any(|x| x == id), "{}", id); }
    assert_eq!(rew_parse("not swiggy, zomato 500").shop.as_deref(), Some("zomato"));
}

/* ---------------- a card payment reversed or refunded (tools/rn/reverse.test.mjs) ---------------- */
fn owed(e: &Engine) -> f64 { e.all_cards().iter().map(|c| c.owed).sum() }
fn credit(e: &Engine) -> f64 { e.all_cards().iter().map(|c| c.credit).sum() }
fn card_of(e: &Engine, account: &str) -> Option<CardState> { e.all_cards().into_iter().find(|c| c.members.iter().any(|m| m == account)) }

#[test]
fn reversed_or_refunded() {
    let f = fixture();
    let mut e = make_with(&f, &[], &[], None);
    let spends: Vec<money_core::shape::Tx> = e.tx.iter().filter(|t| t.dir == "out" && e.card_cfg.contains_key(&t.account)
        && e.tx_for(Some(&t.ym), false).iter().find(|x| x.t.id == t.id).map(|x| x.t.counted).unwrap_or(false)).cloned().collect();
    let pick = |want_billed: bool| -> Option<money_core::shape::Tx> {
        let mut v: Vec<_> = spends.iter().filter(|t| card_of(&e, &t.account).map(|c| !c.pre_first && if want_billed {
            t.ts <= c.c.stmt && t.ts > c.c.prev_stmt + time::DAY } else { t.ts > c.c.stmt + time::DAY - 1 }).unwrap_or(false)).cloned().collect();
        v.sort_by(|a, b| b.amt.partial_cmp(&a.amt).unwrap());
        v.into_iter().next()
    };
    let (unbilled, billed) = (pick(false).expect("an unbilled card spend"), pick(true).expect("a billed card spend"));

    // reversed before its bill: off the bill, spending and points, still listed so it can be undone
    let (owed0, spend0) = (owed(&e), e.spend_model(&unbilled.ym).spend);
    let info = e.rev_info(&unbilled.id).unwrap();
    assert!(!info.billed && !info.gone && info.on.is_none());
    assert_eq!(e.reverse(&unbilled.id), "");
    assert_eq!(e.overrides.get(&format!("rev|{}", unbilled.id)), Some(&json!(true)));
    assert!(!e.tx.iter().any(|t| t.id == unbilled.id), "gone from the figures");
    near(owed0 - owed(&e), unbilled.amt, 0.5, "the card owes less by it");
    near(spend0 - e.spend_model(&unbilled.ym).spend, unbilled.amt, 0.5, "spending less by it");
    let row = e.all_tx().into_iter().find(|x| x.t.id == unbilled.id).unwrap();
    assert!(row.reversed && !row.t.counted, "still in Activity, marked reversed");
    assert!(!e.rew_month().iter().any(|h| h.items.iter().any(|x| x.id == unbilled.id)), "no points on it");
    e.unreverse(&unbilled.id);
    assert!(!e.overrides.contains_key(&format!("rev|{}", unbilled.id)));
    near(owed(&e), owed0, 0.5, "undone: the bill is back"); near(e.spend_model(&unbilled.ym).spend, spend0, 0.5, "undone: spending is back");

    // refunded after its bill closed: the bill stays, the money comes off the next one
    let (billed0, owed0, credit0) = (card_of(&e, &billed.account).unwrap().billed, owed(&e), credit(&e));
    assert!(e.rev_info(&billed.id).unwrap().billed);
    assert_eq!(e.reverse(&billed.id), "");
    let on = e.overrides[&format!("rev|{}", billed.id)].clone();
    assert_eq!(on, json!(time::iso(e.today())), "refunded today");
    assert!(e.tx.iter().any(|t| t.id == billed.id), "the charge stays on its bill");
    let back = e.tx.iter().find(|t| t.id == format!("{}~refund", billed.id)).cloned().unwrap();
    assert!(back.dir == "in" && (back.amt - billed.amt).abs() < 0.01 && back.refund_of.as_deref() == Some(billed.id.as_str()), "a refund of the same amount today");
    near(card_of(&e, &billed.account).unwrap().billed, billed0, 0.5, "the closed bill doesn't change");
    near(owed0 - owed(&e) + credit(&e) - credit0, billed.amt, 0.5, "what you owe goes down by it, or it's a credit");
    assert_eq!(e.all_tx().into_iter().find(|t| t.t.id == billed.id).unwrap().refunded, on.as_str().map(String::from));
    assert!(!rew_spends(e.tx_for(Some(&billed.ym), false)).iter().any(|t| t.t.id == billed.id), "a refunded spend earns no points");
    e.unreverse(&format!("{}~refund", billed.id));                     // undo from the refund row works too
    assert!(!e.tx.iter().any(|t| t.id == format!("{}~refund", billed.id))); near(owed(&e), owed0, 0.5, "undone");

    // only a card payment can be marked, and the mark survives a reload
    let bank = e.tx.iter().find(|t| t.dir == "out" && !e.card_cfg.contains_key(&t.account)).cloned().unwrap();
    assert!(!e.reverse(&bank.id).is_empty() && e.rev_info(&bank.id).is_none(), "a bank payment can't be");
    e.reverse(&unbilled.id);
    let settings: Vec<Value> = f["settings"].as_array().unwrap().iter().map(|r| {
        if r["key"] != "app.state" { return r.clone(); }
        let mut r = r.clone();
        r["value"]["data"]["overrides"] = Value::Object(e.overrides.clone());
        r
    }).collect();
    let g = make_with(&f, &[], &[], Some(Value::Array(settings)));
    assert_eq!(g.overrides.get(&format!("rev|{}", unbilled.id)), Some(&json!(true)));
    assert!(!g.tx.iter().any(|t| t.id == unbilled.id), "applied on load");
    assert!(g.all_tx().into_iter().find(|x| x.t.id == unbilled.id).unwrap().reversed, "listed as reversed after a reload");
}

/* ---------------- spent for someone else (tools/rn/others.test.mjs) ---------------- */
#[test]
fn spent_for_someone_else() {
    let f = fixture();
    let base = make_with(&f, &[], &[], None);
    let cards = base.all_cards();
    let mut open: Vec<money_core::shape::Tx> = base.tx.iter().filter(|t| t.dir == "out" && base.card_cfg.contains_key(&t.account)).filter(|t| {
        cards.iter().find(|c| c.members.contains(&t.account)).map(|c| !c.pre_first && t.ts > c.c.stmt + time::DAY).unwrap_or(false)
    }).cloned().collect();
    open.sort_by(|a, b| b.amt.partial_cmp(&a.amt).unwrap());
    let open = open.into_iter().next().expect("an unbilled card spend");
    let note = json!({ "txn_ref": open.id, "category": null, "for_someone_else": true, "paid_back": false, "note": "" });
    let other = make_with(&f, &[], &[note.clone()], None);
    let sum_owed = |e: &Engine| e.all_cards().iter().map(|c| c.owed).sum::<f64>();

    // the card still owes it, but it's expected back
    let (c0, c1) = (base.all_cards(), other.all_cards());
    near(sum_owed(&other), sum_owed(&base), 0.5, "the bank still bills it");
    near(other.owed_back(&c1).total - base.owed_back(&c0).total, open.amt, 0.5, "back from others");

    // where you stand and the forecast go up by it
    near(other.net_model(&c1).unwrap().now - base.net_model(&c0).unwrap().now, open.amt, 0.5, "where you stand");
    let (f0, f1) = (base.forecast(&c0).unwrap(), other.forecast(&c1).unwrap());
    near(f1.segs[f1.end].bal - f0.segs[f0.end].bal, open.amt, 0.5, "balance at the end of the window");
    let h = other.hero_model(&c1);
    assert!(h.rows.iter().any(|r| r.title == "Back from others" && (r.amt - open.amt).abs() < 0.5), "a row in how it's worked out");

    // a bill paid from a salary takes only your part
    let mut cyc = base.pay_cycle();
    for i in 0..3 {
        let (a, b) = (base.month_plan(&cyc), other.month_plan(&cyc));
        let back = b.cards.iter().map(|c| c.back).sum::<f64>() - a.cards.iter().map(|c| c.back).sum::<f64>();
        near(a.cards_total - b.cards_total, back, 0.5, "cards total less what comes back");
        // the coming salary has all of it more: off its own card bills, or left over from the salary before
        near(b.spend - a.spend, if i == 1 { open.amt } else { back }, 0.5, "spending share");
        cyc = base.next_cycle(&cyc);
    }

    // money paid back settles it, and doesn't come off your spending as well
    let bank = f["transactions"].as_array().unwrap().iter().find(|t| t["accounts"]["kind"] == "bank").unwrap().clone();
    let when = chrono::DateTime::from_timestamp_millis(AT - 3_600_000).unwrap().to_rfc3339();
    let mut pay = bank.clone();
    for (k, v) in [("source_ref", json!("payback-test")), ("direction", json!("in")), ("amount", json!(jround(open.amt * 100.0))), ("description", json!("UPI from a friend")),
        ("snippet", json!("UPI from a friend")), ("occurred_at", json!(when)), ("categories", json!({ "name": "Money in" })), ("counted", json!(false))] { pay[k] = v; }
    let paid = make_with(&f, &[pay], &[note, json!({ "txn_ref": "payback-test", "category": null, "for_someone_else": false, "paid_back": true, "note": "" })], None);
    near(paid.owed_back(&paid.all_cards()).total, other.owed_back(&other.all_cards()).total, 0.5, "a payback for something else leaves the card's alone");
    let mut paid = paid; let g = paid.card_cfg[&open.account].group.clone();
    paid.overrides.insert("backfor|payback-test".into(), json!(g)); paid.resolve_payments();
    near(paid.owed_back(&paid.all_cards()).total, base.owed_back(&base.all_cards()).total, 0.5, "for this card: nothing more to come back than before");
    let ym = time::ym_of(AT);
    near(paid.spend_model(&ym).spend, other.spend_model(&ym).spend, 0.5, "spending unchanged by the payback");
}

/* ---------------- Plan: a salary pays for what you spent on cards before it came in, whatever the due date ---------------- */
fn at(e: &mut Engine, s: &str) { e.clock = Some(time::parse_iso(s).unwrap() + 12 * 3_600_000); e.resolve_payments(); }
/// The demo with a salary credited on this day (a copy of the last one's alert).
fn with_salary(f: &Value, day: &str) -> Engine {
    let mut pay = f["transactions"].as_array().unwrap().iter().filter(|t| t["direction"] == "in" && t["accounts"]["kind"] == "bank" && t["amount"].as_f64().unwrap() > 5_000_000.0).last().expect("a salary in the demo").clone();
    let when = chrono::DateTime::from_timestamp_millis(time::parse_iso(day).unwrap() + 10 * 3_600_000).unwrap().to_rfc3339();
    pay["source_ref"] = json!("salary-test"); pay["occurred_at"] = json!(when);
    make_with(f, &[pay], &[], None)
}
fn card_row(e: &Engine, cyc: &money_core::engine::Cyc, k: &str) -> money_core::engine::CardBill {
    let v: Vec<_> = e.month_plan(cyc).cards.into_iter().filter(|b| b.key == k).collect();
    assert_eq!(v.len(), 1, "one line for {} in {}", k, time::iso(cyc.p0)); v[0].clone()
}
/// The three salaries Plan can show: this month's, the next and the one after.
fn three(e: &Engine) -> [money_core::engine::Cyc; 3] { let a = e.pay_cycle(); let b = e.next_cycle(&a); [a, b, e.next_cycle(&b)] }

#[test]
fn a_salary_pays_for_spending_before_it_whatever_the_due_date() {
    let mut e = with_salary(&fixture(), "2026-12-31");
    at(&mut e, "2026-12-27");
    e.tx.retain(|t| t.id != "salary-test");      // not in yet
    // a card billed on the 15th and due on the 2nd: ₹2,000 on December's bill, ₹5,000 on January's (due 2 February)
    assert_eq!(e.add_card("Feb Due", "ICICI", "4218", "Visa", 15, 18, "", false, None), "");
    assert_eq!(e.add_manual("Books", "2000", "Shopping", "2026-12-10", "feb-due", ""), "");
    let [_, dec, jan] = three(&e);
    assert_eq!((time::iso(dec.p0), time::iso(jan.p0)), ("2026-12-31".into(), "2027-01-29".into()));
    let before = e.month_plan(&dec);
    assert_eq!(e.add_manual("Shoes", "5000", "Shopping", "2026-12-20", "feb-due", ""), "");
    let b = card_row(&e, &dec, "feb-due");
    assert_eq!((b.total, b.amt, b.later), (7000.0, 7000.0, 5000.0)); assert_eq!((time::iso(b.due), time::iso(b.later_due)), ("2027-01-02".into(), "2027-02-02".into()));
    assert_eq!(b.lines(false).0.replace('\u{a0}', " "), "₹2,000 due 2 Jan · ₹5,000 more due 2 Feb");
    near(before.spend - e.month_plan(&dec).spend, 5000.0, 0.5, "it comes off what's yours");
    // everything owed on every card is the December salary's, and January's has nothing
    let owed: f64 = e.all_cards().iter().map(|c| c.owed).sum();
    let m = e.month_plan(&dec); near(m.cards.iter().map(|c| c.left).sum(), owed, 0.5, "all you owe on cards today");
    let after = e.month_plan(&jan);
    assert_eq!(after.cards_total, 0.0, "{:?}", after.cards); assert!(after.bank.is_none());
    assert_eq!(after.cards_note(dec.p0), "No card bills yet. What you spend on cards after 31 Dec is paid from this salary.");

    // the December salary comes in: what you spend from then on is January's, on the same card and the same bill
    let mut e = with_salary(&fixture(), "2026-12-31");
    at(&mut e, "2027-01-05");
    assert_eq!(e.add_card("Feb Due", "ICICI", "4218", "Visa", 15, 18, "", false, None), "");
    for (n, a, d) in [("Books", "2000", "2026-12-10"), ("Shoes", "5000", "2026-12-20"), ("Lamp", "1500", "2027-01-04")] { assert_eq!(e.add_manual(n, a, "Shopping", d, "feb-due", ""), ""); }
    e.resolve_payments();
    let [dec, jan, feb] = three(&e); assert_eq!(time::iso(dec.p0), "2026-12-31"); assert!(e.month_plan(&dec).sal.credited.is_some());
    let row = |e: &Engine, c| { let b = card_row(e, c, "feb-due"); (b.total, b.left, b.amt) };
    assert_eq!((row(&e, &dec), row(&e, &jan), row(&e, &feb)), ((7000.0, 7000.0, 7000.0), (1500.0, 1500.0, 1500.0), (0.0, 0.0, 0.0)));
    assert_eq!(e.plan_view_auto(), "cur", "it stays in Plan while it has bills to pay");
    // paying December's bill: still counted under December's salary, as paid
    assert_eq!(e.add_payment("feb-due", "2027-01-02", "2000"), ""); e.resolve_payments();
    assert_eq!((row(&e, &dec), row(&e, &jan)), ((7000.0, 5000.0, 7000.0), (1500.0, 1500.0, 1500.0)));
    assert_eq!(card_row(&e, &dec, "feb-due").lines(false).0.replace('\u{a0}', " "), "Spent before 31 Dec · due 2 Feb · ₹2,000 paid");
    // more than December's part: the rest pays what you've spent since
    assert_eq!(e.add_payment("feb-due", "2027-01-05", "5500"), ""); e.resolve_payments();
    assert_eq!((row(&e, &dec), row(&e, &jan)), ((7000.0, 0.0, 7000.0), (1000.0, 1000.0, 1000.0)));
    assert!(card_row(&e, &dec, "feb-due").paid);
    // with every card's December part paid, December's salary goes and Plan looks at the next two
    for c in e.month_plan(&dec).cards { if c.left >= 0.5 { assert_eq!(e.add_payment(&c.key, "2027-01-05", &format!("{:.2}", c.left)), ""); } }
    e.resolve_payments();
    assert_eq!(e.month_plan(&dec).cards.iter().map(|c| c.left).sum::<f64>().round(), 0.0);
    assert_eq!(e.plan_view_auto(), "next");
}

/// A payment stays on its card when its confirmation email comes late and names a number Money doesn't know; when it
/// can't tell, it asks; and what you pick wins, and is remembered for that number.
#[test]
fn a_confirmation_email_never_takes_a_payment_off_a_card() {
    let owed = |e: &Engine, k: &str| e.all_cards().into_iter().find(|c| c.key == k).unwrap().owed;
    let base = make(); let day = |s: &str| time::parse_iso(s).unwrap() + 12 * 3_600_000;
    let bank = base.tx.iter().find(|t| base.is_bank(t) && t.out()).unwrap().clone();
    // one Heron card: ₹8,000 on the bill of the 21st, ₹7,250 paid from the bank on the 23rd, so ₹750 is left
    let start = |cards: &[&str]| {
        let mut e = make(); at(&mut e, "2026-12-27");
        for (i, n) in cards.iter().enumerate() { assert_eq!(e.add_card(n, "Heron", &format!("421{}", i), "Visa", 21, 20, "", false, None), ""); }
        assert_eq!(e.add_manual("Flights", "8000", "Travel", "2026-12-10", "test-one", ""), "");
        e.pay_text.clear();      // the demo's own bank names: a debit's text is read by the cards' banks instead
        let mut t = bank.clone(); t.id = "pay-1".into(); t.ts = day("2026-12-23"); t.amt = 7250.0; t.desc = "Heron credit card payment".into(); t.raw = t.desc.clone(); e.tx.push(t);
        e.resolve_payments(); e
    };
    let mail = |e: &mut Engine, id: &str, src: &str, last4: &str, pay: &str, amt: f64| {
        let mut x = e.events[0].clone(); x.id = id.into(); x.typ = "payment".into(); x.src = src.into(); x.issuer = "Heron".into(); x.last4 = last4.into(); x.amt = amt; x.ts = day(pay) + 3_600_000;
        e.events.push(x); e.resolve_payments();
    };
    let mut e = start(&["Test One"]);
    near(owed(&e, "test-one"), 750.0, 0.5, "before any email");
    mail(&mut e, "m1", "Heron", "9999", "2026-12-23", 7250.0);
    near(owed(&e, "test-one"), 750.0, 0.5, "the bank's email names another number: it stays on the card"); assert!(e.pay_info.unresolved.is_empty());
    mail(&mut e, "m2", "CRED", "4210", "2026-12-23", 7250.0);
    near(owed(&e, "test-one"), 750.0, 0.5, "CRED's names the right one: still counted once");
    // you say it was something else: it comes off
    e.not_card_payment("pay-1"); e.events.retain(|x| x.id != "m2"); e.resolve_payments(); near(owed(&e, "test-one"), 8000.0, 0.5, "your word");
    // two cards from that bank: it asks, and what you pick is kept for the next one too
    let mut e = start(&["Test One", "Test Two"]);
    mail(&mut e, "m1", "Heron", "9999", "2026-12-23", 7250.0);
    assert_eq!((e.pay_info.unresolved.len(), e.pay_info.ask.get("pay-1").map(|s| s.as_str())), (1, Some("9999")));
    e.assign_payment("pay-1", "test-one"); near(owed(&e, "test-one"), 750.0, 0.5, "your pick"); assert!(e.pay_info.ask.is_empty());
    let mut t = bank.clone(); t.id = "pay-2".into(); t.ts = day("2026-12-26"); t.amt = 500.0; t.desc = "Heron credit card payment".into(); t.raw = t.desc.clone(); e.tx.push(t);
    mail(&mut e, "m3", "Heron", "9999", "2026-12-26", 500.0);
    near(owed(&e, "test-one"), 250.0, 0.5, "remembered"); assert!(e.pay_info.ask.is_empty());
    // a card that isn't in Money, and a pick that corrects an email naming the other card
    e.assign_payment("pay-1", "other"); near(owed(&e, "test-one"), 8000.0, 0.5, "not your card"); assert!(e.pay_info.ask.is_empty());
    let mut e = start(&["Test One", "Test Two"]); mail(&mut e, "m1", "Heron", "4211", "2026-12-23", 7250.0);
    near(owed(&e, "test-one"), 8000.0, 0.5, "the email says the other card"); e.assign_payment("pay-1", "test-one"); near(owed(&e, "test-one"), 750.0, 0.5, "your pick wins over it");
}

/// Money someone pays you back is yours and touches no card, unless you say it was for one: then it's kept for that
/// card's bill. Either way the card shows your own part, and an old payback never pays for something bought later.
#[test]
fn being_paid_back_leaves_your_part_of_a_card_alone() {
    let mut e = make(); e.notes.clear(); at(&mut e, "2026-12-27");      // (without the demo's own shared spending)
    let [_, dec, _] = three(&e);
    assert_eq!(e.add_card("Test One", "Heron", "4210", "Visa", 21, 20, "", false, None), "");
    let card = e.members_of("test-one")[0].clone(); let spend = e.tx.iter().find(|t| t.out() && !e.is_bank(t)).unwrap().clone();
    let day = |s: &str| time::parse_iso(s).unwrap() + 12 * 3_600_000;
    // ₹8,000 on the bill of the 21st: ₹900 of it yours, the rest a friend's
    for (id, amt) in [("mine", 900.0), ("theirs", 7100.0)] { let mut t = spend.clone(); t.id = id.into(); t.account = card.clone(); t.ts = day("2026-12-10"); t.amt = amt; e.tx.push(t); }
    let mark = |e: &mut Engine, id: &str, other: bool, back: bool| { e.notes_ok = true; e.notes.insert(id.into(), money_core::shape::Note { for_someone_else: other, paid_back: back, ..Default::default() }); e.resolve_payments(); };
    mark(&mut e, "theirs", true, false);
    let row = |e: &Engine| { let b = card_row(e, &dec, "test-one"); (b.total, b.amt, b.back, b.repaid) };
    assert_eq!(row(&e), (8000.0, 900.0, 7100.0, 0.0));
    let (yours, pool) = (e.month_plan(&dec).spend, e.forecast(&e.all_cards()).unwrap().pool); near(yours, pool, 0.5, "the same sum");
    let lines = e.month_plan(&dec).bank_lines(false).len();
    // they pay you ₹2,000
    let mut t = e.tx.iter().find(|t| e.is_bank(t) && t.dir == "in").unwrap().clone(); t.id = "back".into(); t.ts = day("2026-12-26"); t.amt = 2000.0; t.desc = "UPI from a friend".into(); t.raw = t.desc.clone(); t.cat = "Money in".into(); e.tx.push(t);
    mark(&mut e, "back", false, true);
    assert_eq!(row(&e), (8000.0, 900.0, 7100.0, 0.0), "the card hasn't changed"); near(e.month_plan(&dec).spend, yours + 2000.0, 0.5, "and it's yours to spend");
    assert_eq!(e.month_plan(&dec).bank_lines(false).len(), lines, "no line taking it away"); near(e.forecast(&e.all_cards()).unwrap().pool, yours + 2000.0, 0.5, "Safe to spend's month too");
    // you say it was for this card
    assert_eq!((e.back_for("back"), e.back_cards("back")), (String::new(), vec!["test-one".to_string()]));
    let edit = |card: &str| Edit { category: "Paid back".into(), paid_back: true, back_for: card.into(), ..Default::default() };
    assert_eq!(e.save_edit("back", &edit("test-one")), ""); assert_eq!(e.back_for("back"), "test-one");
    assert_eq!(row(&e), (8000.0, 900.0, 5100.0, 2000.0), "still ₹900 of yours");
    let m = e.month_plan(&dec); near(m.spend, yours, 0.5, "yours to spend hasn't moved"); near(e.forecast(&e.all_cards()).unwrap().pool, m.spend, 0.5, "nor Safe to spend's month");
    assert!(m.bank_lines(false).contains(&("Others paid you back".into(), "kept for Test One".into(), -2000.0)), "{:?}", m.bank_lines(false));
    assert_eq!(card_row(&e, &dec, "test-one").lines(false).0.replace('\u{a0}', " "), "Bill of 21 Dec · due 10 Jan · ₹5,100 is coming back from others · others have paid you ₹2,000");
    // the next month's shared spending isn't touched by it, and you can change your mind
    let mut t = spend.clone(); t.id = "later".into(); t.account = card.clone(); t.ts = day("2027-01-05"); t.amt = 3000.0; e.tx.push(t); at(&mut e, "2027-01-25"); mark(&mut e, "later", true, false);
    let c = e.all_cards().into_iter().find(|c| c.key == "test-one").unwrap(); assert_eq!((c.others_billed, c.back_billed), (3000.0, 3000.0));
    at(&mut e, "2026-12-27"); e.tx.retain(|t| t.id != "later");
    assert_eq!(e.save_edit("back", &edit("")), ""); assert_eq!(row(&e), (8000.0, 900.0, 7100.0, 0.0));
}


/// The bank balance is part of the plan, and Plan, Safe to spend and where you stand are the same sum.
#[test]
fn the_bank_balance_counts_in_the_plan() {
    let mut e = make(); at(&mut e, "2026-12-27");
    let [nov, dec, _] = three(&e);
    let m = e.month_plan(&dec); let b = m.bank.clone().expect("the balance is set");
    near(b.now, e.bank_balance().unwrap().bal, 0.01, "your balance, as it is");
    near(b.adds, b.now - b.to_go - b.held, 0.01, "less what still has to go");
    near(m.spend, m.amt + b.adds - m.family - m.sip - m.ef - m.fixed_total - m.cards_total, 0.01, "yours to spend");
    let l = m.bank_lines(false); assert_eq!(l[0], ("Money in bank".into(), "your balance now".into(), b.now));
    // ₹1,000 less spent, from the bank or on a card: Plan has ₹1,000 more, and so has Safe to spend's month
    let pool = |e: &Engine| e.forecast(&e.all_cards()).unwrap().pool;
    let (y0, p0) = (m.spend, pool(&e)); near(y0, p0, 0.5, "the same sum");
    let bank = e.banks[0].key.clone(); let card = e.all_cards()[0].key.clone();
    for (i, k) in [bank, card].iter().enumerate() {
        assert_eq!(e.add_manual("Lunch", "1000", "Food & dining", "2026-12-27", k, ""), ""); e.resolve_payments();
        let n = (i + 1) as f64 * 1000.0;
        near(y0 - e.month_plan(&dec).spend, n, 0.5, "Plan"); near(p0 - pool(&e), n, 0.5, "Safe to spend");
    }
    let _ = nov;
    // a big card spend whose bill is due after the January payday still brings Safe to spend down
    let pace = |e: &Engine| e.forecast(&e.all_cards()).unwrap().pace;
    let mut e = make(); at(&mut e, "2026-12-27");
    assert_eq!(e.add_card("Feb Due", "ICICI", "4218", "Visa", 15, 18, "", false, None), "");
    let (was, room) = (pace(&e), pool(&e));
    assert_eq!(e.add_manual("Phone", &format!("{:.0}", room - 3000.0), "Shopping", "2026-12-26", "feb-due", ""), "");
    let f = e.forecast(&e.all_cards()).unwrap();
    assert!(f.by_next && f.pace < was, "{} → {}", was, f.pace); near(f.pace, 1000.0 / time::days(f.today, f.p2) as f64, 0.05, "₹3,000 left, ₹2,000 of it always kept");
    let h = e.hero_model(&e.all_cards()); assert!(h.line.starts_with("Leaves enough for every card bill"), "{}", h.line);
    assert_eq!(e.add_manual("Case", "5000", "Shopping", "2026-12-26", "feb-due", ""), "");
    let h = e.hero_model(&e.all_cards()); assert_eq!(h.line, "Your 31 Dec salary is ₹4,000 short of your card bills and the split"); assert_eq!(h.pace, 0.0);
}

/// Every day for four months, with the December salary early, on time and late: each rupee you owe on a card is under
/// exactly one salary, and Plan's next month is Safe to spend's.
#[test]
fn every_rupee_on_a_card_is_under_one_salary() {
    for paid_on in ["2026-12-30", "2026-12-31", "2027-01-02"] {
        let mut e = with_salary(&fixture(), paid_on);
        let all = e.tx.clone();
        assert_eq!(e.add_card("Feb Due", "ICICI", "4218", "Visa", 15, 18, "", false, None), "");
        for (n, d) in ["2026-12-03", "2026-12-12", "2026-12-20", "2026-12-29", "2027-01-01", "2027-01-08", "2027-01-20", "2027-02-01", "2027-02-20"].iter().enumerate() {
            assert_eq!(e.add_manual("Shop", &format!("{}", 1000 + 137 * n), "Shopping", d, "feb-due", ""), "");
        }
        assert_eq!(e.add_payment("feb-due", "2027-01-02", "2100"), "");
        let every = e.manual.clone();
        for i in 0..110 {
            let now = time::parse_iso("2026-12-04").unwrap() + 12 * 3_600_000 + i * time::DAY;
            e.clock = Some(now);
            e.tx = all.iter().filter(|t| t.ts <= now).cloned().collect(); e.manual = every.iter().filter(|m| e.manual_when(m) <= now).cloned().collect();
            e.resolve_payments();
            let on = format!("{} (salary on {})", time::iso(now), paid_on);
            let cards = e.all_cards(); let owed: f64 = cards.iter().map(|c| c.owed).sum();
            // (in the last week before payday the coming salary has taken over the one before)
            let live = e.live_salary(); let next = e.next_cycle(&live); let over = time::days(e.today(), live.p1) <= 7;
            let plans: Vec<_> = three(&e).iter().filter(|c| !(over && c.p0 == live.p0)).map(|c| e.month_plan(c)).collect();
            let emis: f64 = plans.iter().flat_map(|m| m.cards.iter()).map(|c| c.left).sum::<f64>() - owed;
            let sched: f64 = e.scheduled.iter().map(|t| t.amt).sum();
            assert!(emis > -0.5 && emis <= sched + 0.5, "{}: owed {} but the salaries have {} more", on, owed, emis);
            for m in &plans { assert!(m.cards.iter().all(|c| c.left >= -0.01 && c.amt >= -0.01), "{}: {:?}", on, m.cards); }
            let (m, f) = (e.month_plan(&next), e.forecast(&cards).unwrap());
            if next.p0 == f.p1 { if let Some(b) = &m.bank {
                let goals: f64 = f.ev.iter().filter(|x| x.kind == "goal").map(|x| x.amt).sum();
                near(m.spend + goals, f.pool, 1.0, &format!("{}: Plan and Safe to spend ({:?})", on, b));
            } }
            // the salary you're living on: what's in the bank is what it and the money before it have left
            let l = e.month_plan(&live);
            if let (Some(b), true) = (&l.bank, l.sal.credited.is_some()) { assert!(b.came && (b.now - e.bank_balance().unwrap().bal).abs() < 0.01, "{}", on); }
        }
    }
}

/// What's spent for someone else isn't the salary's to pay, and says so; a card with nothing on it still shows.
#[test]
fn plan_lists_every_card_and_says_why_one_is_zero() {
    let f = fixture();
    let base = make_with(&f, &[], &[], None);
    let [_, cyc, _] = three(&base);
    assert_eq!(base.month_plan(&cyc).cards.len(), base.open_groups(None).len(), "every open card has a line");
    let card = base.all_cards().into_iter().find(|c| !c.pre_first && c.unbilled_left >= 1.0 && c.billed_left < 0.5).expect("a card with only new spending on it");
    let notes: Vec<Value> = base.tx.iter().filter(|t| t.dir == "out" && card.members.contains(&t.account) && t.ts > card.c.stmt + time::DAY)
        .map(|t| json!({ "txn_ref": t.id, "category": null, "for_someone_else": true, "paid_back": false, "note": "" })).collect();
    let mut other = make_with(&f, &[], &notes, None); other.scheduled.clear(); at(&mut other, "2026-12-24");
    let b = card_row(&other, &cyc, &card.key);
    assert!(b.amt < 0.5 && b.total >= 1.0, "nothing from the salary: {}", b.amt);
    let (line, of) = b.lines(false);
    assert!(line.starts_with("Bill\u{a0}of\u{a0}") && line.contains("\u{a0}· due\u{a0}") && line.ends_with("is coming back from others"), "{line}");
    assert_eq!(of, format!("of {}", money_core::fmt::money(b.total)));
    assert_eq!(b.lines(true).1, "of ••••", "hidden amounts stay hidden");

    // a card just added, with nothing on it yet
    let mut e = make();
    assert_eq!(e.add_card("Test Wings", "Axis", "4218", "Visa", 15, 18, "axis-horizon", true, None), "");
    let w = card_row(&e, &cyc, "test-wings");
    assert!(w.amt < 0.5 && w.total < 0.5);
    let (line, of) = w.lines(false);
    assert!(line.starts_with("Nothing spent yet\u{a0}· bills\u{a0}15\u{a0}"), "{line}");
    assert!(of.is_empty());

    // a bill you've paid already takes nothing from the coming salary
    let mut e = make(); at(&mut e, "2026-12-24");
    assert_eq!(e.add_card("Mid Month", "SBI", "4219", "Visa", 21, 20, "", false, None), "");
    assert_eq!(e.add_manual("Shoes", "10000", "Shopping", "2026-12-15", "mid-month", ""), ""); assert_eq!(e.add_payment("mid-month", "2026-12-23", "10000"), ""); e.resolve_payments();
    let b = card_row(&e, &cyc, "mid-month");
    assert_eq!((b.amt, b.total, b.paid), (0.0, 10000.0, true)); assert_eq!(b.lines(false).0.replace('\u{a0}', " "), "Bill of 21 Dec · due 10 Jan · paid");
}

/* ---------------- a card bill paid through an app that doesn't say "card"; money sent to family ---------------- */
#[test]
fn bill_paid_by_upi_and_money_to_family() {
    let f = fixture();
    let base = make_with(&f, &[], &[], None);
    // a card with a statement total to pay, and a bank account to pay it from
    let st = base.all_cards().into_iter().find(|c| !c.pre_first && c.billed >= 1.0 && ((c.billed * 100.0).round() as i64) % 10_000 != 0).expect("a card with an odd bill");
    let bank = f["transactions"].as_array().unwrap().iter().find(|t| t["accounts"]["kind"] == "bank" && t["direction"] == "out").unwrap().clone();
    let when = chrono::DateTime::from_timestamp_millis(st.c.stmt + 2 * time::DAY).unwrap().to_rfc3339();
    let mut pay = bank.clone();
    for (k, v) in [("source_ref", json!("upi-bill")), ("amount", json!(jround(st.billed * 100.0))), ("description", json!("Amazon Pay")), ("snippet", json!("VPA ****ment@apl (Amazon Pay)")),
        ("occurred_at", json!(when)), ("categories", json!({ "name": "Shopping" })), ("counted", json!(true))] { pay[k] = v; }
    let mut round = pay.clone();
    for (k, v) in [("source_ref", json!("upi-round")), ("amount", json!(50000)), ("description", json!("A Friend"))] { round[k] = v; }
    let mut e = make_with(&f, &[pay, round], &[], None);
    assert_eq!(e.pay_info.by_tx.get("upi-bill").cloned().flatten().as_deref(), Some(st.key.as_str()), "the exact bill amount paid {}", st.key);
    assert!(!e.pay_info.by_tx.contains_key("upi-round"), "a round ₹500 to a person isn't a bill");
    let ym = time::ym_of(e.tx.iter().find(|t| t.id == "upi-bill").unwrap().ts);
    near(e.spend_model(&ym).spend, base.spend_model(&ym).spend + 500.0, 0.5, "the bill isn't spending; the ₹500 is");

    // the ₹500 was for family: marked once, and always for that payee
    if e.family.is_empty() { e.family = "mother".into(); }
    e.set_family_tx("upi-round", true, true);
    assert_eq!(e.planned_tx.get("upi-round"), Some(&e.family_item()), "counts towards the family share");
    near(e.spend_model(&ym).spend, base.spend_model(&ym).spend, 0.5, "and isn't spending any more");
    assert!(e.family_payee("upi-round"));
    e.set_family_tx("upi-round", false, false);
    assert!(!e.planned_tx.contains_key("upi-round") && !e.family_payee("upi-round"), "undone");
}

/* ---------------- money in on a card (a refund, cashback), and a card charge added by hand ---------------- */
#[test]
fn money_in_on_a_card() {
    let mut e = make();
    let g = e.all_cards().into_iter().find(|c| !c.pre_first).expect("an open card").key;
    let today = time::iso(e.today());
    let ym = time::ym_of(AT);
    let cyc = e.pay_cycle();
    let later = e.cards_paid_later(&cyc);
    let (owed0, credit0, spend0, cyc0) = (owed(&e), credit(&e), e.spend_model(&ym).spend, e.cycle_spend(&cyc));

    // a refund to the card: the card owes less (or holds it as a credit), and it comes off spending
    assert_eq!(e.add_manual("Refund from the shoe shop", "400", "Refunds", &today, &g, "in"), "");
    near(owed0 - owed(&e) + credit(&e) - credit0, 400.0, 0.5, "what the card owes goes down by it, or it's a credit");
    near(spend0 - e.spend_model(&ym).spend, 400.0, 0.5, "this month's spending less by it");
    near(cyc0 - e.cycle_spend(&cyc), if later { 0.0 } else { 400.0 }, 0.5, "spending since payday less by it, when this salary pays the card");
    let id = e.saved.manual.last().unwrap()["id"].as_str().unwrap().to_string();
    let row = e.all_tx().into_iter().find(|x| x.t.id == id).unwrap();
    assert!(row.man && row.t.dir == "in" && row.t.kind == "card" && row.card.as_deref() == Some(g.as_str()) && !row.t.counted, "in Activity as money in on that card");
    assert_eq!(e.bank_balance().map(|b| b.bal), make().bank_balance().map(|b| b.bal), "no bank balance changes");
    e.del_manual(&id);
    near(owed(&e), owed0, 0.5, "deleted: the bill is back");
    near(e.spend_model(&ym).spend, spend0, 0.5, "deleted: spending is back");

    // a charge added by hand on the card goes on its next bill as well as into spending
    assert_eq!(e.add_manual("Coffee", "250", "Food & dining", &today, &g, ""), "");
    near(owed(&e) - owed0, 250.0, 0.5, "the card owes it");
    near(e.spend_model(&ym).spend - spend0, 250.0, 0.5, "it's spending");

    // two added at the same moment (the demo's clock stands still) still get their own ids
    assert_eq!(e.add_manual("Tea", "40", "Food & dining", &today, "", ""), "");
    let ids: Vec<String> = e.saved.manual.iter().map(|m| m["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len(), "no two the same: {:?}", ids);
}

/* ---------------- changes a bank has announced start on their own day ---------------- */
#[test]
fn announced_changes_start_on_their_day() {
    use money_core::engine::rulebook::{change_days, rulebook_at};
    let day = |d: &str| time::parse_iso(d).unwrap();   // midnight, India time
    let now = rulebook();
    assert!(std::ptr::eq(rulebook_at(AT), now), "4 Dec 2026: the rules as written");

    // every change starts after the rules were checked, and every version hangs together
    let days = change_days();
    assert!(!days.is_empty());
    for d in &days {
        assert!(time::is_iso(d) && d.as_str() > now.rew_checked.as_str() && d.as_str() > now.trips_checked.as_str(), "a change starts on {}", d);
        let (before, from) = (rulebook_at(day(d) - 1), rulebook_at(day(d)));
        assert!(!std::ptr::eq(before, from), "{} starts new rules", d);
        for rb in [before, from] {
            assert_eq!(rb.trip_cards.iter().map(|c| &c.id).collect::<Vec<_>>(), now.trip_cards.iter().map(|c| &c.id).collect::<Vec<_>>(), "the same Trips cards on {}", d);
            assert_eq!(rb.rew_cards.iter().map(|c| &c.id).collect::<Vec<_>>(), now.rew_cards.iter().map(|c| &c.id).collect::<Vec<_>>(), "the same Rewards cards on {}", d);
            for c in &rb.rew_cards {
                if let Some(t) = &c.trip { let tc = rb.trip_card(t).unwrap(); assert_eq!((c.fee, c.waive), (Some(tc.fee), tc.waive), "{} has its Trips card's fee on {}", c.id, d); }
                for r in &c.routes { if let Some(cp) = &r.cap { assert!(cp.max > 0.0, "{} {}", c.id, r.id); } }
            }
            for c in &rb.trip_cards { assert!(c.earn.base > 0.0 && c.fee >= 0.0, "{} on {}", c.id, d); }
        }
    }

    // Axis Magnus on Axis Travel EDGE: 5× (30 per ₹100) on ₹2 lakh of bookings a month until 31 December 2026, on
    // ₹50,000 from 1 January 2027: 24 extra per ₹100 × ₹50,000 = 12,000 extra points at most
    let edge = |at: i64| rulebook_at(at).rew_card("axis-magnus").unwrap().routes.iter().find(|r| r.id == "traveledge").unwrap().cap.clone().unwrap().max;
    assert_eq!((edge(AT), edge(day("2027-01-01") - 1), edge(day("2027-01-01"))), (48000.0, 48000.0, 12000.0));
    let e = make();
    let none = HashMap::new();
    let flight = sp(100000.0, "flights", None, true, false);
    let on_edge = |at: i64| e.rew_ways(rulebook_at(at).rew_card("axis-magnus").unwrap(), &flight, &none, at).into_iter().find(|w| w.route == "traveledge").unwrap();
    let (dec, jan) = (on_edge(day("2026-12-31")), on_edge(day("2027-01-15")));
    assert_eq!((dec.pts, dec.extra, dec.capped), (30000.0, 24000.0, false), "a ₹1 lakh flight in December: 30 per ₹100 on all of it");
    assert_eq!((jan.pts, jan.extra, jan.capped), (18000.0, 12000.0, true), "in January: 6 per ₹100 on all of it, and 12,000 extra");
    let notes = |at: i64| rulebook_at(at).rew_card("axis-magnus").unwrap().note.clone().unwrap();
    assert!(notes(AT).contains("35 per ₹200") && notes(AT).contains("From 1 January 2027"), "December says what's coming");
    assert!(notes(day("2027-01-01")).contains("24 per ₹200") && !notes(day("2027-01-01")).contains("35"), "January says what is");

    // its fee: ₹12,500, waived at ₹25 lakh of spending a year, until 30 June 2027; then ₹15,000, which spending doesn't waive
    let fee = |at: i64| { let c = rulebook_at(at).trip_card("axis-magnus").unwrap(); (c.fee, c.waive) };
    assert_eq!((fee(AT), fee(day("2027-06-30"))), ((12500.0, Some(2500000.0)), (12500.0, Some(2500000.0))));
    assert_eq!(fee(day("2027-07-01")), (15000.0, None));
    let r = rulebook_at(day("2027-07-01")).rew_card("axis-magnus").unwrap();
    assert_eq!((r.fee, r.waive, r.routes[0].cap.as_ref().unwrap().max), (Some(15000.0), None, 12000.0), "Rewards follows, and keeps January's change");

    // the screens go by the engine's own clock
    let mut e = make();
    e.set_trip("income", json!(3000000));
    e.clock = Some(day("2027-01-15") + 10 * 3_600_000);
    let s = e.rew_search(&flight);
    let mg = s.could.iter().find(|c| c.card.id == "axis-magnus").expect("Magnus on ₹30 lakh");
    assert_eq!(mg.ways.iter().find(|w| w.route == "traveledge").map(|w| w.pts), Some(18000.0), "Rewards in January");
    assert_eq!(e.rew_next().rows.iter().find(|r| r.card.id == "axis-magnus").map(|r| r.card.waive), Some(Some(2500000.0)), "the waiver until July");
    e.clock = Some(day("2027-07-01") + 10 * 3_600_000);
    let m = e.trip_model();
    let t = m.all.iter().find(|x| x.card.id == "axis-magnus").unwrap();
    assert_eq!((t.card.fee, t.card.waive), (15000.0, None), "Trips from July");
    let n = e.rew_next();
    let row = n.rows.iter().find(|r| r.card.id == "axis-magnus").expect("Magnus as a next card");
    assert!(!row.waived && row.fee == (15000.0 * 1.18_f64).round(), "no spending waives it: {:?}", (row.fee, row.waived));
}

/// Adding one card keeps the others, files payments with its digits under it, starts it with no bill yet, and keeps its
/// limit; the same digits twice, or a bad statement day, are refused.
#[test]
fn a_card_added_by_hand() {
    let mut e = make();
    let before = e.group_order.len();
    let today = e.today();
    assert_eq!(e.add_card("Test Wings", "Axis", "4218", "Visa", 15, 18, "axis-horizon", true, Some(131000.0)), "");
    assert_eq!(e.group_order.len(), before + 1, "the other cards stay");
    let g = e.groups.get("test-wings").expect("filed under its name");
    assert_eq!((g.stmt_day, g.due_after, g.issuer.as_str(), g.catalog.as_str()), (15, 18, "Axis", "axis-horizon"));
    let first = time::parse_iso(g.first_stmt.as_deref().unwrap()).unwrap();
    assert!(first > today && time::days(today, first) <= 31, "the first bill is the next 15th");
    assert_eq!(time::date(first), 15);
    assert_eq!(e.group_of_last4.get("4218").map(String::as_str), Some("test-wings"));
    assert_eq!(e.overrides.get("limit|test-wings").and_then(|v| v.as_f64()), Some(131000.0));
    let c = e.all_cards().into_iter().find(|c| c.key == "test-wings").unwrap();
    assert!(c.pre_first, "no bill yet");
    assert!(e.unsaved, "saved to the account");
    // the same last 4 again, a missing name, a statement day that isn't one
    assert!(e.add_card("Again", "Axis", "4218", "", 15, 18, "", false, None).contains("already"));
    assert!(e.add_card(" ", "Axis", "9999", "", 15, 18, "", false, None).contains("name"));
    assert!(e.add_card("Odd", "Axis", "9999", "", 40, 18, "", false, None).contains("statement day"));
    assert!(e.add_card("Odd", "Axis", "99", "", 10, 18, "", false, None).contains("last 4"));
    // a second card with the same name gets its own key
    assert_eq!(e.add_card("Test Wings", "Axis", "7531", "", 3, 20, "", false, None), "");
    assert!(e.groups.contains_key("test-wings-2"));
    // a statement day past a short month's end falls on its last day
    assert_eq!(e.add_card("Late Day", "", "8642", "", 31, 20, "", true, None), "");
    let f = time::parse_iso(e.groups["late-day"].first_stmt.as_deref().unwrap()).unwrap();
    assert!(f > today);
}

/// A payment added by hand for an earlier day is on that day (at noon, with no time of day to show), not at 1970;
/// one added for today keeps the moment it was added.
#[test]
fn a_payment_added_for_an_earlier_day_is_on_that_day() {
    let mut e = make();
    let today = e.today();
    let card = e.group_order[0].clone();
    let three_ago = time::iso(today - 3 * time::DAY);
    assert_eq!(e.add_manual("Joining fee", "3540", "Bills & subscriptions", &three_ago, &card, "out"), "");
    assert_eq!(e.add_manual("Chai", "20", "Food & dining", &time::iso(today), "", "out"), "");
    let rows = e.all_tx();
    let fee = rows.iter().find(|x| x.t.desc == "Joining fee").unwrap();
    assert_eq!(time::iso(fee.t.ts), three_ago, "on the day it was added for");
    assert_eq!(time::parts(fee.t.ts).h, 12, "at noon");
    assert!(fee.untimed, "no time of day to show");
    assert_eq!(fee.card.as_deref(), Some(card.as_str()));
    let chai = rows.iter().find(|x| x.t.desc == "Chai").unwrap();
    assert!(!chai.untimed && chai.t.ts >= today, "today's keeps its moment");
}

/// The bills the phone reminders come from are the ones Cards shows: every card with something left on its bill, its
/// due date, and whether no statement email came (the bill worked out from spend alerts, which used to get no reminder).
#[test]
fn the_bills_for_reminders_are_the_cards_bills() {
    let mut e = make();
    let bills = e.bills_model();
    let list = bills.as_array().unwrap();
    let cards = e.all_cards();
    for c in cards.iter().filter(|c| !c.pre_first && c.billed_left >= 100.0) {
        let b = list.iter().find(|b| b["card"] == c.key.as_str()).unwrap_or_else(|| panic!("{} has a bill", c.key));
        near(b["left"].as_f64().unwrap(), c.billed_left, 1.0, "left");
        assert_eq!(b["estimated"], c.source == "alerts", "{}", c.key);
        let due = time::parse_iso(b["due"].as_str().unwrap()).unwrap();
        assert_eq!(time::days(e.today(), due), c.due_in, "{}: due in the days Cards shows", c.key);
    }
    assert_eq!(list.len(), cards.iter().filter(|c| !c.pre_first && c.billed_left >= 100.0).count(), "nothing else");
    assert!(!list.is_empty(), "the demo has bills to pay");
    // paying the bill in full takes it off
    let k = list[0]["card"].as_str().unwrap().to_string();
    let left = list[0]["left"].as_f64().unwrap();
    let paid = e.bills_model().as_array().unwrap().len();
    let today = time::iso(e.today());
    assert_eq!(e.add_payment(&k, &today, &format!("{}", left)), "");
    e.resolve_payments();
    let after = e.bills_model();
    assert!(after.as_array().unwrap().iter().all(|b| b["card"] != k.as_str()), "paid: no reminder");
    assert_eq!(after.as_array().unwrap().len(), paid - 1);
}

/// Subscriptions, from the pattern alone: the demo's music plan (monthly, by UPI, ₹119 then ₹139), its prepaid phone plan
/// (every 28 days) and the dollar streaming charge (monthly on a card, the rupee amount moving with the rate). Food
/// orders, groceries and cabs that come often aren't subscriptions; nor is a single auto-debit, nor the EMIs.
#[test]
fn subscriptions_from_the_pattern() {
    let mut e = make();
    let s = e.subs_model();
    let keys: Vec<&str> = s.list.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(keys, ["netflix|month", "spotify|month", "jio prepaid|28 days"], "soonest first");
    let tv = &s.list[0];
    assert_eq!((tv.name.as_str(), tv.amt, tv.on.as_str(), tv.card.as_deref()), ("Netflix.com", 1339.0, "Lotus Orbit", Some("orbit")));
    assert_eq!(time::iso(tv.next), "2026-12-04"); assert_eq!(tv.next_in, 0);
    assert_eq!(tv.charges.len(), 4); assert_eq!(tv.was, None, "the rupee amount drifting with the dollar is not a new price");
    let music = &s.list[1];
    assert_eq!((music.amt, music.was, music.every, music.on.as_str(), music.card.clone()), (139.0, Some(119.0), "month", "Kestrel", None));
    assert_eq!(time::iso(music.next), "2026-12-07");
    assert_eq!(music.since.map(time::iso).as_deref(), Some("2026-10-07"), "₹139 since October");
    let phone = &s.list[2];
    assert_eq!((phone.every, phone.period, time::iso(phone.next)), ("28 days", 28, "2026-12-23".to_string()));
    near(phone.monthly, 349.0 * 365.0 / 28.0 / 12.0, 0.01, "a 28-day plan a month");
    near(s.monthly, 1339.0 + 139.0 + 349.0 * 365.0 / 28.0 / 12.0, 0.01, "a month");
    near(s.yearly, s.monthly * 12.0, 0.01, "a year");
    // not one: hide it, and it moves to the hidden list (saved to the account)
    e.hide_sub("spotify|month", true);
    let s2 = e.subs_model();
    assert_eq!(s2.list.len(), 2); assert_eq!(s2.hidden.len(), 1);
    near(s2.monthly, s.monthly - 139.0, 0.01, "out of the total");
    assert!(e.unsaved);
    e.hide_sub("spotify|month", false);
    assert_eq!(e.subs_model().list.len(), 3);
    assert!(e.overrides.get("subsHidden").is_none(), "nothing left to keep");
    // one that stopped (nothing for well over a month) drops off
    e.clock = Some(time::parse_iso("2027-01-20").unwrap());
    assert!(e.subs_model().list.iter().all(|x| x.key != "netflix|month"), "Netflix stopped in November");
}
/// Points and miles: the demo's Harbour Miles add-on earns Travel Credits (no rulebook balance: since its first charge,
/// fuel earning nothing), worth the most moved to Accor at 2:1; a balance typed in counts from the end of its day; the
/// Lotus Shopper card pays cashback on its own, so it's cashback this year, not a balance.
#[test]
fn points_and_miles() {
    let mut e = make();
    let w = e.wallet_model();
    assert_eq!(w.cards.len(), 1, "Lotus Orbit isn't in the rulebook; Lotus Shopper pays cashback");
    let c = &w.cards[0];
    assert_eq!((c.g.as_str(), c.unit.as_str(), c.add_on, c.expire), ("miles", "Travel Credits", true, Some(24.0)));
    assert_eq!((c.set, c.n, c.from.map(time::iso).as_deref()), (None, 2, Some("2026-11-14")));
    near(c.total, 3420.0 / 200.0, 0.001, "₹3,420 at 1 per ₹200; fuel earns nothing");
    assert_eq!(c.to.iter().map(|t| (t.0.as_str(), t.1)).collect::<Vec<_>>(), [("ai", 1.0), ("accor", 2.0)], "Air India 1:1, Accor 2:1, no KrisFlyer");
    assert_eq!(c.to[1].2, (c.total / 2.0).floor());
    assert_eq!(c.worth, e.rew_worth(c.card, c.total));
    near(w.worth, c.worth.best, 0.001, "worth in all");
    assert_eq!(w.cashback.len(), 1); assert!(w.cash_total > 0.0);
    // the balance read in the bank's app on 20 Nov: what came after that day adds to it
    e.set_override("pts|miles", Some(json!({"n": 5000, "at": "2026-11-20"})));
    let c = e.wallet_model().cards.remove(0);
    assert_eq!((c.n, c.from), (1, None));
    near(c.total, 5000.0 + 17.1, 0.001, "5,000 and the 29 Nov charge");
    // typed in today: nothing since
    let today = time::iso(e.today());
    e.set_override("pts|miles", Some(json!({"n": 5000, "at": today})));
    assert_eq!(e.wallet_model().cards[0].total, 5000.0);
}

/// Goals catch up on their own: next month's amount is what's still needed over the months left after this one, from
/// what's actually been moved. Move this month's plan and next month stays about the same; skip it and next month asks
/// for more; move extra and it asks for less.
#[test]
fn goals_catch_up_on_their_own() {
    let mut e = make();
    let row = |e: &Engine| e.goal_plan(&e.pay_cycle()).into_iter().find(|p| p.g.id == "g-laptop").unwrap();
    let p = row(&e);
    assert!(!p.done && p.months_left > 1);
    let after = (p.months_left - 1) as f64;
    let left = (p.funded - p.moved_now).max(0.0);
    let still = p.g.target - p.saved;
    assert_eq!(p.next, Some(((still - left) / after).ceil()));
    assert_eq!(p.next_skip, Some((still / after).ceil()));
    assert!(p.next_skip.unwrap() > p.next.unwrap(), "skipping this month makes next month bigger");
    // move this month's plan: next month holds; nothing left to skip
    let today = time::iso(e.today());
    assert_eq!(e.add_contrib("g-laptop", &format!("{}", left), &today), "");
    let q = row(&e);
    near(q.next.unwrap(), p.next.unwrap(), 1.0, "next month as planned");
    assert_eq!(q.next, q.next_skip);
    // move 6,000 more than planned: next month asks for less
    assert_eq!(e.add_contrib("g-laptop", "6000", &today), "");
    let r = row(&e);
    near(r.next.unwrap(), q.next.unwrap() - 6000.0 / after, 1.0, "the extra shared over the months left");
    // the emergency fund (by your rule) and EMI goals have no catch-up amount
    for p in e.goal_plan(&e.pay_cycle()) { if p.by_rule || !p.emis.is_empty() { assert_eq!(p.next, None, "{}", p.g.name); } }
}

/// A goal's month runs from the 1st: its amount is worked out once and stays put while the salary month's figures move
/// (less free money shows as short; it doesn't shrink the amount). You can set your own amount for the month; what isn't
/// moved is shared over the months left, and on the 1st the next month's amount is worked out again, once.
#[test]
fn a_goals_month_amount_stays_put_and_can_be_set() {
    let day = |d: &str| time::parse_iso(d).unwrap();
    let mut e = make();
    e.set_plan_view("cur");
    let row = |e: &Engine| e.goal_plan(&e.pay_cycle()).into_iter().find(|p| p.g.id == "g-laptop").unwrap();
    // 4 Dec: the date is 30 Jun 2027, so December to May; ₹15,000 to start and ₹8,000 moved in November
    let p = row(&e);
    assert_eq!(p.months_left, 6);
    assert_eq!(p.need, ((120000.0 - 23000.0) / 6.0_f64).ceil());
    assert_eq!((p.funded, p.mine), (p.need, false));
    // no SIP share this month (the demo splits the salary by a rule; goals come out of the SIP share): the amount
    // holds, and the part not covered shows as short
    e.set_plan("sip", 0.0);
    let q = row(&e);
    assert_eq!(q.funded, p.funded, "the month's amount doesn't move with the salary month");
    assert!(q.short >= 1.0, "what the month can't cover shows as short");
    e.reset_plan();
    // your own amount for December: it's kept, and next month shares out the rest
    assert_eq!(e.set_goal_month("g-laptop", "10000"), "");
    let r = row(&e);
    assert_eq!((r.funded, r.mine), (10000.0, true));
    let still = 120000.0 - r.saved;
    assert_eq!(r.next, Some(((still - 10000.0) / 5.0_f64).ceil()));
    assert_eq!(r.next_skip, Some((still / 5.0_f64).ceil()));
    assert_ne!(e.set_goal_month("g-laptop", "-5"), "", "a negative amount");
    assert_ne!(e.set_goal_month("g-nope", "5000"), "", "a goal that isn't there");
    // more than the goal still needs: what it needs
    assert_eq!(e.set_goal_month("g-laptop", "500000"), "");
    assert_eq!(row(&e).funded, 120000.0 - 23000.0);
    assert_eq!(e.set_goal_month("g-laptop", "10000"), "");
    // move the 10,000; on 1 Jan the amount is worked out again: what's still needed over January to May, as predicted
    assert_eq!(e.add_contrib("g-laptop", "10000", "2026-12-10"), "");
    let predicted = row(&e).next.unwrap();
    e.clock = Some(day("2027-01-01") + 10 * 3_600_000);
    let j = row(&e);
    assert_eq!((j.months_left, j.mine, j.moved_now), (5, false, 0.0), "December's own amount doesn't carry over");
    assert_eq!(j.need, ((120000.0 - 33000.0) / 5.0_f64).ceil());
    assert_eq!(j.funded, predicted);
    // and it holds all January
    e.clock = Some(day("2027-01-28") + 10 * 3_600_000);
    assert_eq!(row(&e).funded, j.funded);
    // back to the plan's own amount; removing the goal takes its amounts with it
    assert_eq!(e.set_goal_month("g-laptop", "7000"), "");
    assert_eq!(e.set_goal_month("g-laptop", ""), "");
    assert!(!row(&e).mine);
    assert_eq!(e.set_goal_month("g-laptop", "7000"), "");
    e.del_goal("g-laptop");
    assert!(!e.overrides.keys().any(|k| k.starts_with("goalMonth|g-laptop|")));
}

/// A subscription added by hand: on its own schedule (rolled on to the next charge from today), counted in the totals,
/// with the charges that look like it; one Money found for the same payee gives way to it; change it, remove it.
#[test]
fn a_subscription_added_by_hand() {
    let mut e = make();
    let before = e.subs_model();
    // a yearly one Money can't find yet (one charge a year)
    assert_eq!(e.save_sub(None, "Amazon Prime", "1499", "year", "2026-03-15", "shopper"), "");
    let s = e.subs_model();
    let p = s.list.iter().find(|x| x.mine).expect("listed");
    assert_eq!((p.name.as_str(), p.every, p.on.as_str(), p.card.as_deref()), ("Amazon Prime", "year", "Lotus Shopper", Some("shopper")));
    assert_eq!(time::iso(p.next), "2027-03-15", "rolled on to the next one from today");
    near(s.monthly, before.monthly + 1499.0 / 12.0, 0.01, "in the totals");
    assert!(e.unsaved);
    // the music plan Money found, added by hand at the right price: yours replaces it, with its charges
    assert_eq!(e.save_sub(None, "Spotify", "139", "month", "2026-12-07", "bank"), "");
    let s = e.subs_model();
    assert!(s.list.iter().all(|x| x.key != "spotify|month"), "the found one gives way");
    let m = s.list.iter().find(|x| x.mine && x.name == "Spotify").unwrap();
    assert_eq!((time::iso(m.next).as_str(), m.on.as_str(), m.charges.len()), ("2026-12-07", "Bank", 6), "its charges, ₹119 ones included (two banks: just Bank)");
    // change it, then remove it: the found one comes back
    let id = m.key.trim_start_matches("mine|").to_string();
    assert_eq!(e.save_sub(Some(&id), "Spotify", "179", "month", "2026-12-07", "bank"), "");
    assert_eq!(e.subs_model().list.iter().find(|x| x.key == m.key).unwrap().amt, 179.0);
    e.del_sub(&id);
    assert!(e.subs_model().list.iter().any(|x| x.key == "spotify|month"));
    // what to fix
    assert!(e.save_sub(None, " ", "100", "month", "2026-12-07", "bank").contains("name"));
    assert!(e.save_sub(None, "X", "0", "month", "2026-12-07", "bank").contains("charges"));
    assert!(e.save_sub(None, "X", "10", "fortnight", "2026-12-07", "bank").contains("how often"));
    assert!(e.save_sub(None, "X", "10", "month", "soon", "bank").contains("date"));
}

/// Editing a card: the bill day and days to pay move its bill and due date; the name, bank, network and which card it
/// is change; the limit is set or cleared; a card number added brings its payments with it, one taken off lets them go;
/// a closed card says so. Nothing else on the account changes.
#[test]
fn a_card_edited() {
    let mut e = make();
    let before = e.card_edit_of("shopper").unwrap();
    assert_eq!((before.stmt_day, before.due_after, before.numbers.clone(), before.limit), (15, 18, vec!["3333".to_string()], None));
    let other = e.card_edit_of("orbit").unwrap();
    assert_eq!(other.numbers, ["1111", "2222"], "a Visa and RuPay pair");
    // the bill on the 20th, due 20 days later
    let mut c = before.clone();
    c.stmt_day = 20; c.due_after = 20; c.name = "Lotus Shopper".into(); c.limit = Some(150000.0);
    assert_eq!(e.edit_card("shopper", &c), "");
    let st = e.all_cards().into_iter().find(|x| x.key == "shopper").unwrap();
    assert_eq!(time::iso(st.c.stmt), "2026-11-20"); assert_eq!(time::iso(st.c.due), "2026-12-10");
    assert_eq!(e.card_short("shopper"), "Lotus Shopper");
    assert_eq!(e.overrides.get("limit|shopper").and_then(|v| v.as_f64()), Some(150000.0));
    assert!(e.unsaved);
    let orbit_after = e.card_edit_of("orbit").unwrap();
    assert_eq!(orbit_after, other, "the other cards stay as they were");
    // a card number moves over: the 2222 payments come with it; taking it off sends them back to nowhere
    let n2222 = e.tx.iter().filter(|t| t.account.ends_with("2222")).count();
    assert!(n2222 > 0);
    let mut c2 = e.card_edit_of("shopper").unwrap();
    c2.numbers.push("2222".into());
    assert!(e.edit_card("shopper", &c2).contains("Lotus Orbit"), "it's on another card");
    c2.numbers = vec!["3333".into(), "5555".into()];
    assert_eq!(e.edit_card("shopper", &c2), "");
    assert_eq!(e.card_edit_of("shopper").unwrap().numbers, ["3333", "5555"]);
    c2.numbers = vec!["5555".into()];
    assert_eq!(e.edit_card("shopper", &c2), "");
    assert!(e.tx_for(None, false).iter().filter(|x| x.t.account.contains("3333")).all(|x| x.card.as_deref() != Some("shopper")), "3333's payments leave it");
    c2.numbers = vec!["3333".into()];
    assert_eq!(e.edit_card("shopper", &c2), "");
    // no limit: cleared; closed: says so
    let mut c3 = e.card_edit_of("shopper").unwrap();
    c3.limit = None; c3.closed = "2026-12-05".into();
    assert_eq!(e.edit_card("shopper", &c3), "");
    assert!(e.overrides.get("limit|shopper").is_none());
    assert_eq!(e.groups["shopper"].closed.as_deref(), Some("2026-12-05"));
    // what to fix
    let mut bad = e.card_edit_of("shopper").unwrap();
    bad.stmt_day = 0; assert!(e.edit_card("shopper", &bad).contains("1 to 31"));
    bad.stmt_day = 15; bad.due_after = 60; assert!(e.edit_card("shopper", &bad).contains("due"));
    bad.due_after = 18; bad.numbers = vec![]; assert!(e.edit_card("shopper", &bad).contains("at least one"));
    bad.numbers = vec!["12a4".into()]; assert!(e.edit_card("shopper", &bad).contains("4 digits"));
}

/// A card's alert named a little differently from the card in Money still lands on it, by its last 4 digits.
#[test]
fn a_card_alert_named_differently_lands_on_its_card() {
    let mut e = make();
    assert_eq!(e.add_card("Axis Horizon", "Axis Bank", "4218", "visa", 15, 20, "", true, None), "");
    let mut t = e.raw.iter().find(|t| t.account.ends_with("3333")).cloned().unwrap();
    t.id = "axis-alert-1".into(); t.account = "Axis Credit Card XX4218".into(); t.desc = "Tata Play B".into();
    let all: Vec<money_core::shape::Tx> = e.raw.iter().cloned().chain([t]).collect();
    e.raw = e.take_tx_for_test(all);
    let x = e.raw.iter().find(|x| x.id == "axis-alert-1").unwrap();
    assert_eq!(e.card_group(&x.account).map(|g| e.card_short(g)), Some("Axis Horizon".to_string()));
}

#[test]
fn a_bank_balance_can_be_checked_without_typing_it_again() {
    let mut e = make();
    let k = e.banks[0].key.clone();
    let name = e.banks[0].name.clone();
    assert_eq!(e.set_balance("50000", &k), "");
    let c = e.balance_checks().into_iter().find(|c| c.key == k).unwrap();
    assert!(c.set && c.checked_today && c.warn.is_empty(), "{:?}", c);
    assert_eq!(c.now, "₹50,000");
    assert_eq!(c.moved, "No alerts since");
    // three weeks on with no alert from that bank: a warning, and the nudge on Today
    e.clock = Some(e.now() + 21 * 86_400_000);
    let c = e.balance_checks().into_iter().find(|c| c.key == k).unwrap();
    assert!(c.warn.starts_with(&format!("No {} alerts read in 21 days", name)), "{:?}", c);
    assert!(!c.checked_today);
    // "That's right": the same amount, set now; the warning goes
    assert_eq!(e.confirm_balance(&k), "");
    let a = e.account_balance(&k);
    assert_eq!(a.bal, 50000.0);
    assert_eq!(a.since, e.now() as f64);
    let c = e.balance_checks().into_iter().find(|c| c.key == k).unwrap();
    assert!(c.checked_today && c.warn.is_empty(), "{:?}", c);
    assert_ne!(e.confirm_balance("nope"), "");
    // a bank never set can't be confirmed
    if let Some(b2) = e.banks.get(1).map(|b| b.key.clone()) {
        if !e.account_balance(&b2).set { assert_ne!(e.confirm_balance(&b2), ""); }
    }
}

#[test]
fn removing_a_goal_gives_its_amount_back() {
    // goals out of what's free (no SIP-share rule): adding one takes this month's amount, removing it gives it back,
    // money moved into it included
    let mut e = make();
    e.set_cfg_field("rule.from", serde_json::Value::from(""));
    let snap = |e: &mut Engine| { let c = e.all_cards(); let h = e.hero_model(&c); let n = e.net_model(&c); let a = e.attention(&c, &h, n.as_ref());
        (h.tiles.rest.total, n.map(|n| n.now), a.iter().map(|x| format!("{}{:?}", x.title, x.amt)).collect::<Vec<_>>()) };
    let before = snap(&mut e);
    assert_eq!(e.add_goal("Probe", "60000", "0", "2027-06-30", "1"), "");
    assert_ne!(snap(&mut e), before, "a new goal takes this month's amount");
    let id = e.goals.iter().find(|g| g.name == "Probe").unwrap().id.clone();
    assert_eq!(e.add_contrib(&id, "3000", &time::iso(e.today())), "");
    assert_eq!(e.set_goal_month(&id, "8000"), "");
    e.del_goal(&id);
    assert_eq!(snap(&mut e), before, "removing it puts everything back");
    // a fixed payment the same way
    assert_eq!(e.add_planned("Probe fee", "5000", &time::iso(e.today() + 5 * 86_400_000), "1", "pay"), "");
    let i = e.planned.iter().position(|p| p.name == "Probe fee").unwrap();
    e.del_planned(i);
    assert_eq!(snap(&mut e), before);
}
