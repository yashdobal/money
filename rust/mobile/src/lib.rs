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
//!                            "pending": nothing, only what's still to save; the card actions in cards.rs act()). Back:
//!                            {toast} or {error, field}, plus what the app sends to your account —
//!                            save: {settings, baseVersion} | null (POST the app function, action "save") and
//!                            writes: [{method, path, body, prefer}] (Supabase REST, for notes and payee rules)
use std::sync::Mutex;

use money_core::{shape, Engine};
use serde_json::{json, Value};

pub mod cards;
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
        _ => cards::act(e, name, args).unwrap_or_else(|| json!({ "error": format!("no action called {}", name), "field": "" })),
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
}
