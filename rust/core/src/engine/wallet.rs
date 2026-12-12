//! How the cards look and stand, shared by the website (rust/app/src/cards.rs) and the phone (rust/mobile): each
//! card's face colours, where its bill stands, the interest-free days if you spend on it today.
use super::{CardState, Engine};
use crate::time::{self, Ms};

/// Card faces: eight deep colours, so no two of your cards look alike. Each card gets the one its bank or name suggests
/// (Regalia Gold gold, a metal card graphite, Axis burgundy, HDFC ocean …), and if another card already has it, the
/// next free one. A face picked in the card's profile (0–3: steel, teal, gold, rose) still wins.
pub const FACES: [([&str; 3], &str); 8] = [
    (["#2C4FB8", "#1B3378", "#0C1A45"], "#F2F5FC"),   // 0 sapphire
    (["#1F7A62", "#125142", "#082A22"], "#EEF7F4"),   // 1 emerald
    (["#B58B43", "#7E5F26", "#3E2D10"], "#FFF8E8"),   // 2 gold
    (["#9A1F43", "#64122B", "#300914"], "#FCEEF1"),   // 3 burgundy
    (["#45474D", "#25262A", "#0F1012"], "#F5F5F3"),   // 4 graphite
    (["#5B3FB0", "#3A2775", "#1B1238"], "#F3EFFC"),   // 5 violet
    (["#C4561E", "#8A3812", "#451A07"], "#FFF1E8"),   // 6 copper
    (["#1E6BB0", "#134879", "#08233D"], "#EAF5FB"),   // 7 ocean
];
/// The face each card account gets (see FACES).
pub fn face_map(e: &Engine) -> std::collections::HashMap<String, usize> {
    let mut out = std::collections::HashMap::new();
    let mut used = [false; 8];
    for k in &e.group_order {
        let p = e.profile.get("groups").and_then(|g| g.get(k));
        let picked = p.and_then(|p| p.get("face")).and_then(|v| v.as_f64()).filter(|f| *f >= 0.0 && *f < 4.0).map(|f| [4, 1, 2, 3][f as usize]);
        let g = e.groups.get(k);
        let text = format!("{} {} {} {}", k, g.map(|g| g.short.as_str()).unwrap_or(""), g.map(|g| g.sub.as_str()).unwrap_or(""), g.map(|g| g.issuer.as_str()).unwrap_or("")).to_lowercase();
        let has = |w: &[&str]| w.iter().any(|x| text.contains(x));
        let brand = if has(&["gold"]) { 2 } else if has(&["aurum", "metal", "black", "infinia", "reserve", "magnus", "onecard"]) { 4 }
            else if has(&["amazon"]) { 0 } else if has(&["axis", "kotak", "idfc", "indusind"]) { 3 } else if has(&["hsbc", "icici"]) { 6 }
            else if has(&["hdfc", "yes"]) { 7 } else if has(&["sbi"]) { 0 } else if has(&["tata", "neu", "flipkart", "au "]) { 5 } else { 0 };
        let f = picked.unwrap_or_else(|| if !used[brand] { brand } else { [0, 1, 2, 3, 5, 6, 7, 4].into_iter().find(|i| !used[*i]).unwrap_or(brand) });
        used[f] = true;
        out.insert(k.clone(), f);
    }
    out
}

pub fn limit_of(e: &Engine, g: &str) -> Option<f64> { e.overrides.get(&format!("limit|{}", g)).and_then(|v| v.as_f64()) }
/// Where a card stands: owe, overdue, the due date that matters, and the badge (words, tone).
pub struct Standing { pub owe: bool, pub overdue: bool, pub due: Ms, pub badge: (String, &'static str) }
pub fn standing(c: &CardState) -> Standing {
    let owe = !c.pre_first && c.billed_left >= 0.5;
    let overdue = owe && c.due_in < 0;
    let due = if c.prev_unpaid >= 0.5 { c.c.prev_due } else { c.c.due };
    let badge = if c.pre_first { ("No bill yet".into(), "") } else if c.billed < 0.5 && c.prev_unpaid < 0.5 { ("Nothing billed".into(), "pos") } else if !owe { ("Paid".into(), "pos") }
        else if overdue { ("Overdue".into(), "alert") }
        else { (match c.due_in { 0 => "Due today".into(), 1 => "Due tomorrow".into(), n => format!("Due in {} days", n) }, if c.due_in <= 3 { "alert" } else if c.due_in <= 5 { "warn" } else { "" }) };
    Standing { owe, overdue, due, badge }
}
/// Spend today and you pay it on the next statement's due date: the days in between.
pub fn float_days(today: Ms, c: &CardState) -> i32 { time::days(today, c.c.next_due) }
pub fn carrying(c: &CardState) -> bool { c.prev_unpaid >= 0.5 || (!c.pre_first && c.billed_left >= 0.5 && c.due_in < 0) }

