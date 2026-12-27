//! The engine inside the Android app (com.yashdobal.money.core.Engine): the same Rust engine as the website and the
//! server, built for the phone (libmoney.so). The app hands it your rows and asks for a screen; every figure and
//! sentence on a screen comes back from here as JSON, so the phone shows exactly what the website shows.
//!
//!   loadRows(rows, now)      rows as the app reads them from Supabase —
//!                            {tx, emails, pays, goals, contribs, rules, settings, lastSync, editRows: {rules, notes} | null}
//!                            (the same selects as rust/app/src/api.rs); now in ms since 1970, 0 for the phone's clock
//!   loadFixture(json, now)   the made-up demo (tools/demo/demo-fixture.json), for the demo build and tests
//!   screen(name, args)       a screen's JSON (see views.rs); errors come back as {error}
//!   act(name, args)          a change ("add": add a payment; "saved": the save went through, args {version};
//!                            "pending": nothing, only what's still to save; the card actions in cards.rs act(), Plan's in plan.rs act()). Back:
//!                            {toast} or {error, field}, plus what the app sends to your account —
//!                            save: {settings, baseVersion} | null (POST the app function, action "save") and
//!                            writes: [{method, path, body, prefer}] (Supabase REST, for notes and payee rules)
use std::sync::Mutex;

use money_core::{shape, Engine};
use serde_json::{json, Value};

pub mod cards;
pub mod forms;
pub mod pages;
pub mod plan;
pub mod views;

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn list(v: &Value, k: &str) -> Vec<Value> { v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default() }

/// The rows as the app reads them, shaped for the engine (the server's door, rust/server/src/lib.rs).
pub fn rows_of(v: &Value) -> shape::Rows {
    let edits = match v.get("editRows") {
        Some(e) if e.is_object() => shape::shape_edits(&list(e, "rules"), &list(e, "notes")),
        _ => Default::default(),
    };
    shape::Rows {
        tx: list(v, "tx"), emails: list(v, "emails"), pays: list(v, "pays"), goals: list(v, "goals"), contribs: list(v, "contribs"),
        rules: list(v, "rules"), settings: list(v, "settings"), last_sync: v.get("lastSync").and_then(|x| x.as_str()).map(String::from), edits,
    }
}

fn start(rows: &shape::Rows, now: i64) -> Value {
    // a bug while reading the rows must not close the app: it comes back as an error
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut e = Engine::new();
        e.clock = if now > 0 { Some(now) } else { None };
        e.ingest(&shape::shape_data(rows));
        e
    }));
    match built {
        Ok(e) => { *ENGINE.lock().unwrap_or_else(|p| p.into_inner()) = Some(e); json!({ "ok": true }) }
        Err(_) => json!({ "error": "your rows couldn't be read" }),
    }
}

pub fn load_rows(rows: &str, now: i64) -> String {
    match serde_json::from_str::<Value>(rows) {
        Ok(v) => start(&rows_of(&v), now).to_string(),
        Err(err) => json!({ "error": format!("rows: {}", err) }).to_string(),
    }
}
pub fn load_fixture(fixture: &str, now: i64) -> String {
    match serde_json::from_str::<Value>(fixture) {
        Ok(f) => start(&shape::rows_from_fixture(&f), now).to_string(),
        Err(err) => json!({ "error": format!("demo: {}", err) }).to_string(),
    }
}
pub fn screen(name: &str, args: &str) -> String {
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let mut g = ENGINE.lock().unwrap_or_else(|p| p.into_inner());
    match g.as_mut() {
        None => json!({ "error": "nothing loaded yet" }).to_string(),
        // a bug in a figure must not take the whole app down: it comes back as an error for that screen
        Some(e) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| views::screen(e, name, &args))) {
            Ok(v) => v.to_string(),
            Err(_) => json!({ "error": format!("the {} screen couldn't be worked out", name) }).to_string(),
        },
    }
}

/// A note or payee rule to write, as the REST call that writes it (the website's rust/app/src/api.rs write()).
fn write_call(w: &money_core::engine::Write) -> Value {
    use money_core::engine::Write::*;
    let merge = "resolution=merge-duplicates,return=minimal";
    match w {
        Rule { pattern, category } => json!({ "method": "POST", "path": "/rest/v1/payee_rules?on_conflict=user_id,pattern", "prefer": merge,
            "body": json!({ "pattern": pattern, "category": category }).to_string() }),
        Unrule { pattern } => json!({ "method": "DELETE", "path": format!("/rest/v1/payee_rules?pattern=eq.{}", enc(pattern)), "prefer": "", "body": "" }),
        Note { r#ref, row: None } => json!({ "method": "DELETE", "path": format!("/rest/v1/txn_notes?txn_ref=eq.{}", enc(r#ref)), "prefer": "", "body": "" }),
        Note { r#ref, row: Some(n) } => json!({ "method": "POST", "path": "/rest/v1/txn_notes?on_conflict=user_id,txn_ref", "prefer": merge,
            "body": json!({ "txn_ref": r#ref, "category": n.category, "for_someone_else": n.for_someone_else, "paid_back": n.paid_back, "note": n.note }).to_string() }),
    }
}
/// Like encodeURIComponent.
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}

fn act_on(e: &mut Engine, name: &str, args: &Value) -> Value {
    let mut out = match name {
        "add" => views::add(e, args),
        "saved" => {
            if let Some(v) = args.get("version").and_then(|v| v.as_i64()) { e.app_version = v; }
            e.unsaved = false;
            json!({ "ok": true })
        }
        // nothing changes: what's still to save comes back
        "pending" => json!({ "ok": true }),
        _ => cards::act(e, name, args).or_else(|| plan::act(e, name, args)).or_else(|| pages::act(e, name, args)).or_else(|| forms::act(e, name, args)).unwrap_or_else(|| json!({ "error": format!("no action called {}", name), "field": "" })),
    };
    let writes: Vec<Value> = std::mem::take(&mut e.outbox).iter().map(write_call).collect();
    out["writes"] = Value::Array(writes);
    out["save"] = if e.unsaved { json!({ "settings": e.save_blob(), "baseVersion": e.app_version }) } else { Value::Null };
    out
}
pub fn act(name: &str, args: &str) -> String {
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let mut g = ENGINE.lock().unwrap_or_else(|p| p.into_inner());
    match g.as_mut() {
        None => json!({ "error": "nothing loaded yet", "field": "" }).to_string(),
        Some(e) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act_on(e, name, &args))) {
            Ok(v) => v.to_string(),
            Err(_) => json!({ "error": "that couldn't be done", "field": "" }).to_string(),
        },
    }
}

/* ---------------- the doors Android calls (Kotlin: object Engine { @JvmStatic external fun … }) ---------------- */
mod jni_doors {
    use jni::objects::{JClass, JString};
    use jni::sys::{jlong, jstring};
    use jni::JNIEnv;

    fn text(env: &mut JNIEnv, s: &JString) -> String { env.get_string(s).map(|s| s.into()).unwrap_or_default() }
    fn back(env: &mut JNIEnv, s: String) -> jstring { env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()) }

    #[no_mangle]
    pub extern "system" fn Java_com_yashdobal_money_core_Engine_loadRows(mut env: JNIEnv, _c: JClass, rows: JString, now: jlong) -> jstring {
        let r = text(&mut env, &rows);
        back(&mut env, super::load_rows(&r, now))
    }
    #[no_mangle]
    pub extern "system" fn Java_com_yashdobal_money_core_Engine_loadFixture(mut env: JNIEnv, _c: JClass, fixture: JString, now: jlong) -> jstring {
        let f = text(&mut env, &fixture);
        back(&mut env, super::load_fixture(&f, now))
    }
    #[no_mangle]
    pub extern "system" fn Java_com_yashdobal_money_core_Engine_screen(mut env: JNIEnv, _c: JClass, name: JString, args: JString) -> jstring {
        let (n, a) = (text(&mut env, &name), text(&mut env, &args));
        back(&mut env, super::screen(&n, &a))
    }
    #[no_mangle]
    pub extern "system" fn Java_com_yashdobal_money_core_Engine_act(mut env: JNIEnv, _c: JClass, name: JString, args: JString) -> jstring {
        let (n, a) = (text(&mut env, &name), text(&mut env, &args));
        back(&mut env, super::act(&n, &a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join("tools/demo/demo-fixture.json")).unwrap()
    }
    const AT: i64 = 1796400000000; // 2026-12-04
    /// The engine is one for the whole app, so the tests take turns with it.
    static TURN: Mutex<()> = Mutex::new(());
    fn turn() -> std::sync::MutexGuard<'static, ()> { TURN.lock().unwrap_or_else(|p| p.into_inner()) }

    /// Today on the demo: the engine's own Safe to spend, tiles and chart, and nothing panics.
    #[test]
    fn today_on_the_demo() {
        let _t = turn();
        assert_eq!(load_fixture(&fixture(), AT), r#"{"ok":true}"#);
        let t: Value = serde_json::from_str(&screen("today", "{}")).unwrap();
        // the bank panel: every bank, set or not, one tap from "Your bank balances"
        let bank = t["bank"]["rows"].as_array().expect("a bank panel on Today");
        assert!(bank.len() >= 2, "{}", t["bank"]);
        assert!(bank.iter().any(|r| r["detail"] == "not set · counts as ₹0"), "{}", t["bank"]);
        assert!(t["bank"]["total"].as_str().unwrap().contains('₹'), "{}", t["bank"]);
        assert!(t.get("error").is_none(), "{}", t);
        let h = &t["hero"];
        assert_eq!(h["state"], "ok");
        let mut e = Engine::new();
        e.clock = Some(AT);
        e.ingest(&shape::shape_data(&shape::rows_from_fixture(&serde_json::from_str(&fixture()).unwrap())));
        let w = e.widget_model();
        assert_eq!(h["value"], w["left"], "Safe to spend is the widget's figure");
        assert!(h["text"].as_str().unwrap().starts_with('₹'));
        assert!(h["tiles"].as_array().unwrap().len() >= 2);
        assert!(h["chart"]["pts"].as_array().unwrap().len() > 2);
        // the graph's days add up: each day's balance is the one before it with what came in and went out
        let c = &h["chart"];
        let days = c["days"].as_array().unwrap();
        assert!(days.len() > 28, "{} days", days.len());
        let num = |s: &Value| { let s = s.as_str().unwrap(); let n: f64 = s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap(); if s.starts_with('−') { -n } else { n } };
        let mut bal = c["now"]["v"].as_f64().unwrap();
        assert_eq!(bal, c["start"].as_f64().unwrap());
        let mut moves = 0;
        for d in days {
            let items = d["items"].as_array().unwrap();
            for i in items { bal += num(&i["text"]); assert_eq!(i["in"], num(&i["text"]) > 0.0); assert!(!i["title"].as_str().unwrap().contains('('), "{}", i); moves += 1; }
            assert!((bal - d["v"].as_f64().unwrap()).abs() <= 3.0, "{} is {}, the payments make it {}", d["name"], d["v"], bal);
            assert_eq!(items.is_empty(), !d["note"].as_str().unwrap().is_empty(), "{}", d);
        }
        assert!(moves > 5);
        assert_eq!(days[c["lowAt"].as_u64().unwrap() as usize]["text"], c["lowText"]);
        let pay = &days[c["payAt"][0][0].as_u64().unwrap() as usize];
        assert!(pay["name"].as_str().unwrap().ends_with("· payday") && pay["items"][0]["title"] == "Salary", "{}", pay);
        assert!(t["comingUp"].as_array().is_some());
        println!("{}", serde_json::to_string_pretty(&t).unwrap());
    }

    /// The rows the app reads from Supabase give the same figures as the demo fixture itself.
    #[test]
    fn rows_door_matches_fixture() {
        let _t = turn();
        let f: Value = serde_json::from_str(&fixture()).unwrap();
        let rows = json!({ "tx": f["transactions"], "emails": f["card_emails"], "pays": f["card_payments"], "goals": f["goals"], "contribs": f["goal_contributions"],
            "rules": f["rules"], "settings": f["settings"], "lastSync": null, "editRows": { "rules": f["payee_rules"], "notes": f["txn_notes"] } });
        load_rows(&rows.to_string(), AT);
        let a = screen("today", "{}");
        load_fixture(&fixture(), AT);
        assert_eq!(a, screen("today", "{}"));
    }

    fn get(name: &str, args: Value) -> Value { serde_json::from_str(&screen(name, &args.to_string())).unwrap() }
    fn doit(name: &str, args: Value) -> Value { serde_json::from_str(&act(name, &args.to_string())).unwrap() }

    /// Spending on the demo: the ring shares out to a whole, the categories add up to the month, and every month opens.
    #[test]
    fn spend_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        let s = get("spend", json!({}));
        assert!(s.get("error").is_none(), "{}", s);
        assert_eq!(s["ym"], "2026-12");
        let ring = s["ring"].as_array().unwrap();
        assert!(!ring.is_empty() && ring.len() <= 6);
        let share: f64 = ring.iter().map(|p| p["share"].as_f64().unwrap()).sum();
        assert!((share - 1.0).abs() < 1e-6);
        assert_eq!(s["six"]["bars"].as_array().unwrap().len(), 6);
        assert!(s["cats"][0]["items"].as_array().unwrap().len() >= 1);
        for m in s["months"].as_array().unwrap() {
            let o = get("spend", json!({ "ym": m["ym"] }));
            assert!(o.get("error").is_none(), "{}", o);
            assert_eq!(o["ym"], m["ym"]);
        }
        println!("{}", serde_json::to_string_pretty(&get("spend", json!({ "ym": "2026-11" }))).unwrap());
    }

    /// Adding a payment: it shows in Spending at once, and comes back with the settings to save.
    #[test]
    fn add_a_payment_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        let f = get("addForm", json!({}));
        assert!(f["cats"].as_array().unwrap().iter().any(|c| c == "Groceries"));
        assert!(!f["banks"].as_array().unwrap().is_empty());
        let before = get("spend", json!({}))["total"].as_f64().unwrap();
        let bank = f["banks"][0]["key"].as_str().unwrap().to_string();
        let r = doit("add", json!({ "dir": "out", "amount": "", "date": f["today"] }));
        assert_eq!(r["field"], "amount");
        assert!(r["save"].is_null());
        let r = doit("add", json!({ "dir": "out", "amount": "250", "desc": "Chai and snacks", "cat": "Food & dining", "acct": bank, "date": f["today"] }));
        assert_eq!(r["toast"], "Added ₹250", "{}", r);
        let save = &r["save"];
        assert!(save["settings"]["manual"].as_array().unwrap().iter().any(|m| m["t"] == "Chai and snacks"), "{}", save);
        assert_eq!(get("spend", json!({}))["total"].as_f64().unwrap(), before + 250.0);
        assert!(!doit("pending", json!({}))["save"].is_null());
        let done = doit("saved", json!({ "version": 42 }));
        assert!(done["save"].is_null());
        assert!(doit("pending", json!({}))["save"].is_null());
        // money in, with no words: named after its kind
        let r = doit("add", json!({ "dir": "in", "amount": "500", "kind": "Paid back", "into": bank, "date": f["yesterday"] }));
        assert_eq!(r["toast"], "Added ₹500 in", "{}", r);
        assert!(r["save"]["settings"]["manual"].as_array().unwrap().iter().any(|m| m["t"] == "Paid back"));
        assert_eq!(r["save"]["baseVersion"], 42);
    }

    /// Cards on the demo: every card has a face and a sheet, the overdue Harbour Miles bill shows, and recording its
    /// payment clears it.
    #[test]
    fn cards_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        let c = get("cards", json!({}));
        assert!(c.get("error").is_none(), "{}", c);
        let faces = c["cards"].as_array().unwrap();
        assert!(faces.len() >= 3);
        for f in faces {
            assert_eq!(f["colors"].as_array().unwrap().len(), 3);
            let k = f["key"].as_str().unwrap();
            for name in ["card", "payments", "cardForms"] {
                let one = get(name, json!({ "key": k }));
                assert!(one.get("error").is_none(), "{} {}: {}", name, k, one);
            }
        }
        assert!(c["due"].as_array().unwrap().iter().any(|d| d["key"] == "miles"), "{}", c["due"]);
        let m = get("card", json!({ "key": "miles" }));
        assert_eq!(m["overdue"], true);
        assert_eq!(m["action"]["headTone"], "alert");
        assert_eq!(m["timeline"]["marks"].as_array().unwrap().len(), 4);
        let forms = get("cardForms", json!({ "key": "miles" }));
        let r = doit("pay", json!({ "card": "miles", "amount": forms["pay"]["amount"], "date": forms["today"] }));
        assert!(r["toast"].as_str().unwrap().contains("paid in full"), "{}", r);
        assert!(!r["save"].is_null());
        assert_eq!(get("card", json!({ "key": "miles" }))["overdue"], false);
        // a limit, and then how much of it is in use
        let r = doit("limit", json!({ "card": "miles", "amount": "200000" }));
        assert_eq!(r["toast"], "Limit saved");
        assert!(get("card", json!({ "key": "miles" }))["limitBar"]["title"].as_str().unwrap().starts_with("Using "));
        assert_eq!(doit("limit", json!({ "card": "miles", "amount": "12" }))["field"], "amount");
        // the app's demo moment (Store.DEMO_AT, 8 Dec): the Harbour Miles bill is still overdue there
        load_fixture(&fixture(), 1796704200000);
        assert_eq!(get("card", json!({ "key": "miles" }))["overdue"], true);
        println!("{}", serde_json::to_string_pretty(&get("cards", json!({}))).unwrap());
        println!("{}", serde_json::to_string_pretty(&get("card", json!({ "key": "orbit" }))).unwrap());
    }

    /// Plan on the demo: the planner, flow, calendar, goals, EMIs and subscriptions; a slider moves the split, a goal
    /// takes money, a subscription can be added and taken off.
    #[test]
    fn plan_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        let p = get("plan", json!({}));
        assert!(p.get("error").is_none(), "{}", p);
        let pl = &p["planner"];
        assert_eq!(pl["setUp"], false, "the demo has a take-home");
        assert_eq!(pl["sliders"].as_array().unwrap().len(), 3);
        assert_eq!(p["calendar"]["days"].as_array().unwrap().len(), 35);
        let sip0 = pl["sliders"][1]["v"].as_f64().unwrap();
        let r = doit("plan", json!({ "k": "sip", "v": sip0 + 1000.0 }));
        assert!(r.get("error").is_none(), "{}", r);
        assert!(!r["save"].is_null());
        let p2 = get("plan", json!({}));
        assert_eq!(p2["planner"]["sliders"][1]["v"].as_f64().unwrap(), sip0 + 1000.0);
        assert_eq!(p2["planner"]["edited"], true);
        doit("planReset", json!({}));
        assert_eq!(get("plan", json!({}))["planner"]["edited"], false);
        // the other salary, kept by the phone
        if pl["views"].is_array() {
            let n = get("plan", json!({ "view": "next" }));
            assert_eq!(n["planner"]["view"], "next");
        }
        // once a salary is sent and its card bills are paid (or it's nearly payday), Plan offers the next two; a pick that dropped off becomes the nearest one
        assert_eq!(load_fixture(&fixture(), AT + 4 * 86_400_000), r#"{"ok":true}"#);   // 8 December: November's still has card bills to pay
        let p8 = get("plan", json!({}))["planner"].clone();
        assert_eq!(p8["views"], json!([{ "value": "cur", "label": "This month · 30 Nov" }, { "value": "next", "label": "Next · 31 Dec" }]));
        assert_eq!(p8["bank"], json!([{ "title": "In the bank before it came in", "detail": "₹46,931 is there now", "text": "₹5,220", "out": false }]));
        assert_eq!(load_fixture(&fixture(), AT + 23 * 86_400_000), r#"{"ok":true}"#);  // 27 December: nearly payday
        let v = |v: &str| get("plan", json!({ "view": v }))["planner"].clone();
        let p = v("");
        assert_eq!(p["views"], json!([{ "value": "next", "label": "Next · 31 Dec" }, { "value": "after", "label": "Then · 29 Jan" }]));
        assert_eq!((v("cur")["view"].as_str(), v("after")["view"].as_str()), (Some("next"), Some("after")));
        // everything on the cards today is December's to pay, whatever its due date, with your bank balance counted in
        let line = |p: &Value, c: &str| p["cards"].as_array().unwrap().iter().find(|x| x["title"] == c).unwrap()["detail"].as_str().unwrap().replace('\u{a0}', " ");
        assert_eq!(line(&v("next"), "Harbour Miles"), "₹18,450 due 1 Dec · ₹12,070 more due 31 Dec");
        assert_eq!(v("next")["cardsNote"], "Everything on your cards today, whatever its due date.");
        assert_eq!(v("next")["bank"], json!([{ "title": "Money in bank", "detail": "your balance now", "text": "₹46,931", "out": false }, { "title": "Still to go before 31 Dec", "detail": "SIP", "text": "−₹8,510", "out": true }]));
        assert_eq!((v("next")["left"].as_str(), v("next")["yours"]["text"].as_str()), (Some("₹1,23,021"), Some("₹41,338")));
        // money a friend paid back is yours, until you say on it that it was for a card's bill
        let (id, tx) = get("activity", json!({ "f": "in", "limit": 1000 }))["days"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone())
            .map(|r| { let id = r["id"].as_str().unwrap().to_string(); let t = get("tx", json!({ "key": id })); (id, t) }).find(|(_, t)| t["paidBack"] == true).expect("a payback in the demo");
        assert_eq!((tx["backFor"].as_str(), tx["backCards"][0]["label"].as_str(), tx["backCards"][1]["label"].as_str()), (Some(""), Some("Something else"), Some("Lotus Orbit")), "{}", tx);
        let save = |card: &str| { let r = doit("txSave", json!({ "id": id, "what": "spend", "cat": tx["cat"], "paidBack": true, "backFor": card, "note": tx["note"] })); assert!(r.get("error").is_none(), "{}", r); };
        save(tx["backCards"][1]["value"].as_str().unwrap()); assert_eq!(get("tx", json!({ "key": id }))["backFor"], tx["backCards"][1]["value"]);
        save(""); assert_eq!(get("tx", json!({ "key": id }))["backFor"], ""); assert_eq!(get("tx", json!({ "key": id }))["paidBack"], true);
        // and January's has none yet
        assert_eq!((v("after")["cards"].clone(), v("after")["bank"].clone()), (json!([]), json!([])));
        assert_eq!(v("after")["cardsNote"], "No card bills yet. What you spend on cards after 31 Dec is paid from this salary.");
        let dec = v("next")["sliders"].clone();
        doit("plan", json!({ "k": "family", "v": 15000, "view": "after" }));
        assert_eq!(v("after")["sliders"][0]["v"], 15000.0);
        assert_eq!(v("next")["sliders"], dec, "the two salaries are planned apart");
        doit("planReset", json!({ "view": "after" }));
        assert_eq!(load_fixture(&fixture(), AT), r#"{"ok":true}"#);
        // goals
        let r = doit("addGoal", json!({ "name": "Laptop", "target": "120000", "start": "0", "date": "2027-12-01", "prio": "2" }));
        assert_eq!(r["toast"], "Goal added", "{}", r);
        let gl = get("plan", json!({}))["goals"]["list"].clone();
        let g = gl.as_array().unwrap().iter().find(|g| g["name"] == "Laptop").unwrap().clone();
        let mv = get("goalMove", json!({ "key": g["id"] }));
        assert_eq!(mv["name"], "Laptop");
        assert_eq!(doit("move", json!({ "goal": g["id"], "amount": "5000", "date": mv["today"] }))["toast"], "Moved");
        // this month's amount: the plan's, then your own (the card says so), then back
        assert_eq!(g["canSet"], true);
        let gm = get("goalMonth", json!({ "key": g["id"] }));
        assert_eq!(gm["name"], "Laptop");
        assert!(gm["note"].as_str().unwrap().contains("on track"), "{}", gm);
        assert_eq!(gm["mine"], false);
        let r = doit("setGoalMonth", json!({ "id": g["id"], "amount": "3000" }));
        assert!(r["toast"].as_str().unwrap().ends_with("₹3,000 for Laptop"), "{}", r);
        let gm2 = get("goalMonth", json!({ "key": g["id"] }));
        assert_eq!((gm2["mine"].clone(), gm2["amount"].clone()), (json!(true), json!("3000")));
        let card = get("plan", json!({}))["goals"]["list"].as_array().unwrap().iter().find(|x| x["name"] == "Laptop").unwrap().clone();
        assert!(card["line"].as_str().unwrap().contains("₹3,000 (your amount)"), "{}", card["line"]);
        assert!(doit("setGoalMonth", json!({ "id": g["id"], "amount": "-1" })).get("error").is_some());
        assert!(doit("setGoalMonth", json!({ "id": g["id"], "amount": "" }))["toast"].as_str().unwrap().starts_with("Back to the plan's"));
        assert_eq!(get("goalMonth", json!({ "key": g["id"] }))["mine"], false);
        assert!(doit("addGoal", json!({ "name": "", "target": "x" })).get("error").is_some());
        // subscriptions
        let r = doit("saveSub", json!({ "name": "Streamy", "amount": "199", "every": "month", "first": "2026-12-20", "on": "bank" }));
        assert_eq!(r["toast"], "Subscription added", "{}", r);
        let subs = get("plan", json!({}))["subs"].clone();
        let s = subs["list"].as_array().unwrap().iter().find(|s| s["name"] == "Streamy").unwrap().clone();
        let one = get("sub", json!({ "key": s["key"] }));
        assert!(one["mine"].is_string(), "{}", one);
        assert!(get("subForm", json!({ "key": one["mine"] }))["name"] == "Streamy");
        for x in subs["list"].as_array().unwrap() {
            let one = get("sub", json!({ "key": x["key"] }));
            assert!(one.get("error").is_none() && one.get("gone").is_none(), "{}", one);
        }
        println!("{}", serde_json::to_string_pretty(&p).unwrap());
    }

    /// Activity, Rewards, Trips and Settings on the demo: each screen and its sheets open, and their changes work.
    #[test]
    fn other_pages_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        // Activity: filters, a search, a day at a time
        let a = get("activity", json!({}));
        assert!(a.get("error").is_none(), "{}", a);
        assert!(a["n"].as_u64().unwrap() > 60 && a["more"].is_string(), "{}", a["n"]);
        let rows: usize = a["days"].as_array().unwrap().iter().map(|d| d["rows"].as_array().unwrap().len()).sum();
        assert_eq!(rows, 60);
        let inn = get("activity", json!({ "f": "in", "limit": 1000 }));
        assert!(inn["days"].as_array().unwrap().iter().all(|d| d["rows"].as_array().unwrap().iter().all(|r| r["tone"] == "pos")));
        let swig = get("activity", json!({ "q": "swiggy" }));
        assert!(swig["n"].as_u64().unwrap() >= 1);
        assert_eq!(get("activity", json!({ "cat": "Food" }))["active"][0]["label"], "Food");
        // Cards: which card, and only that card's payments; the card isn't said twice
        assert_eq!(a["cards"], json!([]), "only under Cards");
        let all = get("activity", json!({ "f": "cards", "limit": 1000 }));
        let picks = all["cards"].as_array().unwrap();
        assert!(picks.len() >= 3 && picks[0] == json!({ "value": "", "label": "All cards" }), "{}", all["cards"]);
        let mut sum = 0;
        for c in &picks[1..] {
            let one = get("activity", json!({ "f": "cards", "card": c["value"], "limit": 1000 }));
            assert_eq!((&one["active"], &one["cards"]), (&json!([]), &all["cards"]));
            for r in one["days"].as_array().unwrap().iter().flat_map(|d| d["rows"].as_array().unwrap()) {
                assert!(r["detail"].as_str().unwrap().starts_with(&format!("{} · ", c["label"].as_str().unwrap())), "{} in {}", r["detail"], c["label"]);
            }
            sum += one["n"].as_u64().unwrap();
        }
        assert_eq!(sum, all["n"].as_u64().unwrap(), "every card payment is under one of the cards");
        assert_eq!(get("activity", json!({ "card": picks[1]["value"] }))["active"][0]["k"], "card", "from a card's sheet: a chip to take off");
        // Rewards
        let r = get("rewards", json!({}));
        assert!(r.get("error").is_none(), "{}", r);
        if let Some(rows) = r["month"]["rows"].as_array() { for x in rows { let c = get("rewCard", json!({ "key": x["g"] })); assert!(c.get("gone").is_none(), "{}", c); } }
        if let Some(rows) = r["wallet"]["rows"].as_array() {
            for x in rows { let p = get("pts", json!({ "key": x["g"] })); assert!(p.get("gone").is_none(), "{}", p); }
            if let Some(g) = rows.first().map(|x| x["g"].clone()) {
                assert_eq!(doit("ptsBalance", json!({ "g": g, "amount": "12500" }))["toast"], "Balance saved");
                assert_eq!(doit("ptsBalance", json!({ "g": g, "amount": "lots" }))["field"], "amount");
            }
        }
        let q = get("rewSearch", json!({ "q": "Swiggy order 600" }));
        assert!(q.get("error").is_none() && !q["understood"].as_str().unwrap().is_empty(), "{}", q);
        assert!(q["answer"]["head"].is_string() || q["answer"]["card"].is_string(), "{}", q["answer"]);
        let q2 = get("rewSearch", json!({ "q": "Swiggy order 600", "amt": 2000, "online": false }));
        assert_eq!(q2["sp"]["amt"], 2000.0);
        assert_eq!(doit("setRew", json!({ "k": "prime", "v": false }))["toast"], "");
        assert_eq!(get("rewards", json!({}))["prefs"]["prime"], false);
        // Trips
        let t = get("trips", json!({}));
        assert!(t.get("error").is_none(), "{}", t);
        let n0 = t["trip"]["nights"].as_i64().unwrap();
        assert_eq!((t["trip"]["from"]["name"].as_str(), t["trip"]["to"]["name"].as_str()), (Some("Delhi"), Some("Goa")));
        // the place search, a new destination, and every way to book opening with its steps
        assert_eq!(get("places", json!({ "q": "bombay" }))["rows"][0]["name"], "Mumbai");
        assert!(get("places", json!({}))["rows"].as_array().unwrap().len() > 6 && get("places", json!({ "q": "zzzz" }))["rows"].as_array().unwrap().is_empty());
        for to in ["jaipur-in", "tokyo-jp", "lima-pe", "agra-in"] {
            doit("setTrip", json!({ "k": "to", "v": to }));
            let t = get("trips", json!({}));
            assert_eq!(t["trip"]["to"]["id"], to);
            for b in t["book"].as_array().unwrap() {
                assert!(b["best"].is_object(), "{}", b);
                for w in std::iter::once(&b["best"]).chain(b["ways"].as_array().unwrap()).chain(b["later"].as_array().unwrap()) {
                    let x = get("tripWay", json!({ "key": format!("{}|{}", b["what"].as_str().unwrap(), w["id"].as_str().unwrap()) }));
                    assert!(x["steps"].as_array().map(|s| !s.is_empty()).unwrap_or(false), "{} {}", w, x);
                }
            }
        }
        // the trip as a goal on Plan, once
        let g = get("trips", json!({}))["goal"].clone();
        assert_eq!((g["on"].as_bool(), g["button"].as_str()), (Some(false), Some("Make it a goal")), "{}", g);
        assert!(doit("tripGoal", json!({}))["toast"].as_str().unwrap().starts_with("On Plan: ₹"));
        assert_eq!(get("trips", json!({}))["goal"]["on"], true);
        let p = get("plan", json!({}));
        assert!(p["goals"]["list"].as_array().unwrap().iter().any(|g| g["name"] == "Trip to Agra"), "{}", p["goals"]);
        for (page, ids) in [("plan", vec!["flow", "cal", "goals", "emis", "subs"]), ("rewards", vec!["month", "wallet", "missed", "next", "prefs"])] {
            let f = get(page, json!({}))["folds"].clone();
            for id in ids { assert!(f[id]["line"].as_str().unwrap_or("").len() > 3, "{} {}: {}", page, id, f); }
        }
        // limits: all saved together, or none if one is wrong
        assert_eq!(doit("setLimits", json!({ "all": { "Food & dining": "100", "Shopping": "" } }))["toast"], "Limits saved");
        let sp = get("spend", json!({}));
        assert_eq!(sp["cats"].as_array().unwrap().iter().find(|c| c["name"] == "Food & dining").unwrap()["limit"]["tone"], "alert", "{}", sp["cats"]);
        assert!(doit("setLimits", json!({ "all": { "Food & dining": "500", "Investments": "5" } })).get("error").is_some());
        let l = get("limits", json!({}));
        assert_eq!(l["rows"].as_array().unwrap().iter().find(|c| c["cat"] == "Food & dining").unwrap()["limit"], "100", "{}", l);
        doit("setTrip", json!({ "k": "swap", "v": true }));
        assert_eq!(get("trips", json!({}))["trip"]["from"]["id"], "agra-in");
        doit("resetTrip", json!({}));
        doit("setTrip", json!({ "k": "nights", "v": n0 + 1 }));
        assert_eq!(get("trips", json!({}))["trip"]["nights"].as_i64().unwrap(), n0 + 1);
        for x in t["best"]["rows"].as_array().unwrap().iter().chain(t["get"]["rows"].as_array().unwrap()) {
            let c = get("tripCard", json!({ "key": x["id"] }));
            assert!(c.get("gone").is_none(), "{}", c);
        }
        assert!(get("tripForms", json!({}))["everyday"].is_string());
        assert_eq!(doit("tripIncome", json!({ "amount": "1800000" }))["toast"], "Saved");
        doit("resetTrip", json!({}));
        assert_eq!(get("trips", json!({}))["trip"]["touched"], false);
        // Settings
        let s = get("settings", json!({}));
        assert!(s.get("error").is_none(), "{}", s);
        let b = get("balances", json!({}));
        if let Some(p) = b["parts"].as_array().and_then(|p| p.first()) {
            let r = doit("setBalances", json!({ "values": { p["key"].as_str().unwrap(): "45000" } }));
            assert!(r["toast"].as_str().unwrap().ends_with("balance set"), "{}", r);
            let b = get("balances", json!({}));
            let p0 = &b["parts"][0];
            assert_eq!(p0["set"], true, "{}", b);
            assert_eq!(p0["now"], "₹45,000", "{}", b);
            assert_eq!(p0["checkedToday"], true, "{}", b);
            assert!(p0["from"].as_str().unwrap().starts_with("You entered ₹45,000"), "{}", b);
            let r = doit("confirmBalance", json!({ "key": p["key"] }));
            assert!(r["toast"].as_str().unwrap().ends_with("balance checked"), "{}", r);
            assert!(doit("confirmBalance", json!({ "key": "nope" })).get("error").is_some());
        }
        assert!(doit("setBalances", json!({ "values": {} })).get("error").is_some());
        assert!(get("csv", json!({}))["text"].as_str().unwrap().lines().count() > 10);
        let rules = get("rules", json!({}));
        if let Some(r0) = rules["rules"].as_array().and_then(|r| r.first()) {
            let r = doit("delRule", json!({ "pattern": r0["pattern"] }));
            assert_eq!(r["toast"], "Rule removed");
        }
        println!("{}", serde_json::to_string_pretty(&json!({ "rewards": r, "search": q, "trips": t, "settings": s })).unwrap());
    }

    #[test]
    fn writes_are_rest_calls() {
        use money_core::engine::Write;
        let w = write_call(&Write::Unrule { pattern: "swiggy & co".into() });
        assert_eq!(w["path"], "/rest/v1/payee_rules?pattern=eq.swiggy%20%26%20co");
        let w = write_call(&Write::Rule { pattern: "zomato".into(), category: "Food & dining".into() });
        assert_eq!(w["method"], "POST");
        assert!(w["body"].as_str().unwrap().contains("Food & dining"));
    }

    #[test]
    fn bad_input_is_an_error_not_a_crash() {
        let _t = turn();
        assert!(load_rows("not json", 0).contains("error"));
        load_fixture(&fixture(), AT);
        assert!(screen("nope", "{}").contains("error"));
    }

    /// The last forms on the demo: a transaction's sheet, cards, salary, banks and cards, where you stand.
    #[test]
    fn forms_on_the_demo() {
        let _t = turn();
        load_fixture(&fixture(), AT);
        // a transaction: its sheet, a new category with a rule, then back
        let a = get("activity", json!({ "f": "cards", "limit": 1000 }));
        let id = a["days"][0]["rows"][0]["id"].as_str().unwrap().to_string();
        let t = get("tx", json!({ "key": id }));
        assert_eq!(t["mode"], "edit", "{}", t);
        assert!(t["cats"].as_array().unwrap().len() > 5 && t["head"]["amount"].as_str().unwrap().contains('₹'));
        let r = doit("txSave", json!({ "id": id, "what": "spend", "cat": "Health", "always": false, "note": "for the test" }));
        assert!(r.get("error").is_none() && r["toast"] == "Saved", "{}", r);
        assert_eq!(get("tx", json!({ "key": id }))["cat"], "Health");
        // reversed, then undone
        let r = doit("reverse", json!({ "id": id }));
        assert!(r.get("error").is_none(), "{}", r);
        let rev = get("tx", json!({ "key": id }));
        assert!(rev["mode"] == "rev" || rev["rev"]["on"] == true, "{}", rev);
        doit("unreverse", json!({ "id": id }));
        assert_eq!(get("tx", json!({ "key": id }))["mode"], "edit");
        assert_eq!(get("tx", json!({ "key": "nope" }))["gone"], true);
        // a manual payment can be deleted
        assert_eq!(get("tx", json!({ "key": "m-demo-1" }))["canDelete"], true);
        doit("delTx", json!({ "id": "m-demo-1" }));
        assert_eq!(get("tx", json!({ "key": "m-demo-1" }))["gone"], true);
        // cards: add one, then edit it
        let f = get("addCardForm", json!({}));
        assert!(f["known"]["HDFC"].as_array().unwrap().len() > 0);
        let bad = doit("addCard", json!({ "bank": "HDFC", "name": "", "last4": "12", "stmt": "", "due": "20" }));
        assert!(bad["error"].is_string(), "{}", bad);
        let r = doit("addCard", json!({ "bank": "HDFC", "name": "Test Card", "last4": "9876", "net": "Visa", "stmt": "12", "due": "20", "isNew": true, "limit": "100000" }));
        assert!(r.get("error").is_none(), "{}", r);
        let cards = get("cards", json!({}));
        let g = cards.to_string();
        assert!(g.contains("Test Card"), "the new card is listed");
        let su = get("setup", json!({}));
        let key = su["list"].as_array().unwrap().iter().find(|x| x["title"] == "Test Card").map(|x| x["key"].as_str().unwrap().to_string()).expect("in banks and cards");
        let ed = get("editCard", json!({ "key": key }));
        assert_eq!(ed["name"], "Test Card");
        assert!(get("nextBill", json!({ "stmt": "12", "due": "20" }))["text"].as_str().unwrap().starts_with("Next bill on"));
        let mut e2 = ed.clone();
        e2["g"] = json!(key); e2["name"] = json!("Test Card 2"); e2["more"] = json!("5555");
        let r = doit("editCard", e2);
        assert!(r.get("error").is_none(), "{}", r);
        assert_eq!(get("editCard", json!({ "key": key }))["numbers"].as_array().unwrap().len(), 2);
        // salary: a field, the split, a fixed payment and its removal
        let sa = get("salary", json!({}));
        assert!(sa["take"].as_str().unwrap().starts_with("Take-home"), "{}", sa);
        let r = doit("setSalary", json!({ "k": "rule.savings", "v": "15" }));
        assert!(r.get("error").is_none(), "{}", r);
        assert_eq!(get("salary", json!({}))["values"]["rule.savings"], "15");
        assert!(doit("setSalary", json!({ "k": "rule.from", "v": "soon" }))["error"].is_string());
        let n0 = sa["fixed"].as_array().unwrap().len();
        let r = doit("addFixed", json!({ "name": "Laptop EMI", "amount": "5000", "n": "3", "due": "2027-01-05", "from": "pay" }));
        assert!(r.get("error").is_none(), "{}", r);
        assert_eq!(get("salary", json!({}))["fixed"].as_array().unwrap().len(), n0 + 3);
        doit("delFixed", json!({ "i": n0 }));
        assert_eq!(get("salary", json!({}))["fixed"].as_array().unwrap().len(), n0 + 2);
        // a setup: pasted JSON and base64url both read
        let setup = json!({ "profile": { "banks": [{ "key": "kestrel", "name": "Kestrel" }], "groups": {} } }).to_string();
        let p = get("setup", json!({ "text": setup }));
        assert_eq!(p["incoming"], true);
        assert_eq!(p["list"].as_array().unwrap().len(), 1, "{}", p);
        let b64 = "eyJwcm9maWxlIjp7ImJhbmtzIjpbXSwiZ3JvdXBzIjp7fX19"; // {"profile":{"banks":[],"groups":{}}}
        assert!(get("setup", json!({ "text": b64 })).get("bad").is_none());
        assert!(get("setup", json!({ "text": "hello" }))["bad"].is_string());
        // where you stand, and the bank balance
        let n = get("net", json!({}));
        assert!(n["rows"].as_array().map(|r| r.len() >= 2).unwrap_or(false) || n["none"].is_string(), "{}", n);
        let bk = get("bank", json!({}));
        assert!(bk["pts"].as_array().map(|p| p.len() > 2).unwrap_or(false) || bk["none"].is_string(), "{}", bk);
        println!("{}", serde_json::to_string_pretty(&json!({ "tx": t, "net": n, "salary": sa })).unwrap());
    }
}
