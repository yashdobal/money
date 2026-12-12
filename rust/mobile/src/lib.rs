//! The engine inside the Android app (com.yashdobal.money.core.Engine): the same Rust engine as the website and the
//! server, built for the phone (libmoney.so). The app hands it your rows and asks for a screen; every figure and
//! sentence on a screen comes back from here as JSON, so the phone shows exactly what the website shows.
//!
//!   loadRows(rows, now)      rows as the app reads them from Supabase —
//!                            {tx, emails, pays, goals, contribs, rules, settings, lastSync, editRows: {rules, notes} | null}
//!                            (the same selects as rust/app/src/api.rs); now in ms since 1970, 0 for the phone's clock
//!   loadFixture(json, now)   the made-up demo (tools/demo/demo-fixture.json), for the demo build and tests
//!   screen(name, args)       a screen's JSON (see views.rs); errors come back as {error}
use std::sync::Mutex;

use money_core::{shape, Engine};
use serde_json::{json, Value};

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
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join("tools/demo/demo-fixture.json")).unwrap()
    }
    const AT: i64 = 1796400000000; // 2026-12-04

    /// Today on the demo: the engine's own Safe to spend, tiles and chart, and nothing panics.
    #[test]
    fn today_on_the_demo() {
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
        let f: Value = serde_json::from_str(&fixture()).unwrap();
        let rows = json!({ "tx": f["transactions"], "emails": f["card_emails"], "pays": f["card_payments"], "goals": f["goals"], "contribs": f["goal_contributions"],
            "rules": f["rules"], "settings": f["settings"], "lastSync": null, "editRows": { "rules": f["payee_rules"], "notes": f["txn_notes"] } });
        load_rows(&rows.to_string(), AT);
        let a = screen("today", "{}");
        load_fixture(&fixture(), AT);
        assert_eq!(a, screen("today", "{}"));
    }

    #[test]
    fn bad_input_is_an_error_not_a_crash() {
        assert!(load_rows("not json", 0).contains("error"));
        load_fixture(&fixture(), AT);
        assert!(screen("nope", "{}").contains("error"));
    }
}
