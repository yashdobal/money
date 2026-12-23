//! A monthly limit for a kind of spending ("Food & dining", ₹10,000), kept in overrides.limits; how much of it is used,
//! for Spending and for the alert at 80% (supabase/functions/_shared/alerts.ts, through rust/server).

use super::*;
use crate::time::{ym_add, ym_of};

/// An alert goes out once this much of a limit is used.
pub const LIMIT_WARN: f64 = 80.0;

#[derive(Clone, Debug, PartialEq)]
pub struct LimitRow { pub cat: String, pub limit: f64, pub spent: f64 }
impl LimitRow {
    pub fn pct(&self) -> f64 { self.spent / self.limit * 100.0 }
    /// "" while there's room, "warn" from 80%, "alert" once it's past the limit.
    pub fn tone(&self) -> &'static str { if self.spent > self.limit + 0.5 { "alert" } else if self.pct() >= LIMIT_WARN { "warn" } else { "" } }
    /// "82% of ₹10,000", or "₹400 over ₹10,000".
    pub fn words(&self) -> String {
        if self.tone() == "alert" { format!("{} over {}", crate::fmt::money(self.spent - self.limit), crate::fmt::money(self.limit)) } else { format!("{}% of {}", self.pct().floor() as i64, crate::fmt::money(self.limit)) }
    }
}
/// What the sheet where limits are set says first.
pub const ABOUT_LIMITS: &str = "Set the most you want to spend on something in a month. You get an alert at 80% of it, and one more if you go over. Leave a box empty for no limit.";
/// A row of the sheet where limits are set: what went on it this month, and in a usual month.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitChoice { pub cat: String, pub limit: Option<f64>, pub spent: f64, pub usual: Option<f64> }
impl LimitChoice {
    /// "₹4,200 this month · usually ₹6,000"
    pub fn words(&self) -> String { format!("{} this month{}", crate::fmt::money(self.spent), self.usual.map(|u| format!(" · usually {}", crate::fmt::money(u))).unwrap_or_default()) }
}

impl Engine {
    pub fn limit_of(&self, cat: &str) -> Option<f64> {
        self.overrides.get("limits").and_then(|l| l.get(cat)).and_then(|v| v.as_f64()).filter(|v| v.is_finite() && *v >= 1.0)
    }
    /// Set a category's monthly limit; an empty amount (or 0) takes it off. "" when it's saved, or what's wrong.
    pub fn set_limit(&mut self, cat: &str, amount: &str) -> String {
        if !CATS.contains(&cat) || not_spending(cat) { return "Pick a kind of spending.".into(); }
        let typed: String = amount.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect(); // "₹1,500" is 1500
        let v = if amount.trim().is_empty() { 0.0 } else { parse_float(&typed) };
        if !v.is_finite() || v < 0.0 { return "Enter an amount in rupees.".into(); }
        let mut o = self.overrides.get("limits").and_then(|l| l.as_object()).cloned().unwrap_or_default();
        if v < 1.0 { o.remove(cat); } else { o.insert(cat.into(), jnum(crate::fmt::round(v))); }
        if o.is_empty() { self.overrides.remove("limits"); } else { self.overrides.insert("limits".into(), Value::Object(o)); }
        self.changed();
        String::new()
    }
    /// The limits sheet: every amount at once, saved only when they're all right.
    pub fn set_limits(&mut self, all: &[(String, String)]) -> String {
        let was = self.overrides.get("limits").cloned();
        for (c, a) in all {
            let e = self.set_limit(c, a);
            if !e.is_empty() {
                match was { Some(w) => { self.overrides.insert("limits".into(), w); } None => { self.overrides.remove("limits"); } }
                return format!("{}: {}", c, e);
            }
        }
        String::new()
    }
    /// What counts towards each category in a month: the same figures as Spending's categories.
    fn cat_totals(&self, ym: &str) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for x in self.tx_for(Some(ym), false).iter().filter(|x| x.t.out() && x.t.counted) { *m.entry(x.t.cat.clone()).or_insert(0.0) += x.t.amt; }
        m
    }
    /// The limits you've set, fullest first.
    pub fn limit_rows(&self, ym: &str) -> Vec<LimitRow> {
        if self.overrides.get("limits").is_none() { return vec![]; }
        let t = self.cat_totals(ym);
        let mut v: Vec<LimitRow> = CATS.iter().filter_map(|c| self.limit_of(c).map(|limit| LimitRow { cat: c.to_string(), limit, spent: t.get(*c).copied().unwrap_or(0.0) })).collect();
        v.sort_by(|a, b| b.pct().total_cmp(&a.pct()));
        v
    }
    /// Every kind of spending, the ones you spend most on first; a usual month is the middle one of the last three.
    pub fn limit_choices(&self) -> Vec<LimitChoice> {
        let ym = ym_of(self.now());
        let now = self.cat_totals(&ym);
        let have = self.months();
        let past: Vec<HashMap<String, f64>> = (1..=3).map(|i| ym_add(&ym, -i)).filter(|k| have.contains(k)).map(|k| self.cat_totals(&k)).collect();
        let mut v: Vec<LimitChoice> = CATS.iter().filter(|c| !not_spending(c) && !c.contains("unknown")).map(|c| {
            let mut p: Vec<f64> = past.iter().map(|m| m.get(*c).copied().unwrap_or(0.0)).collect(); p.sort_by(f64::total_cmp);
            LimitChoice { cat: c.to_string(), limit: self.limit_of(c), spent: now.get(*c).copied().unwrap_or(0.0), usual: if p.is_empty() { None } else { Some(p[(p.len() - 1) / 2 + (p.len() - 1) % 2]) } }
        }).collect();
        v.sort_by(|a, b| b.usual.unwrap_or(0.0).max(b.spent).total_cmp(&a.usual.unwrap_or(0.0).max(a.spent)));
        v
    }
    /// This month's limits, for the server's alerts (rupees).
    pub fn limits_model(&self) -> Value {
        let ym = ym_of(self.now());
        Value::Array(self.limit_rows(&ym).into_iter().map(|r| serde_json::json!({ "cat": r.cat, "ym": ym, "limit": crate::fmt::round(r.limit), "spent": crate::fmt::round(r.spent) })).collect())
    }
}
