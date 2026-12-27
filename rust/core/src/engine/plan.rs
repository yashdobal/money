//! The salary planner: pay cycles, the salary (expected or credited), your rule's split, card bills a salary pays,
//! fixed payments and goals (engine.js payOn … goalPlan, stillToSetAside).

use super::*;
use crate::time::{add_days, days, iso, local, month_days, on_day, parse_iso, parse_iso_at, parts, sod};

/// In the last days before payday Plan looks ahead: what's still unpaid on your cards moves to the coming salary.
const HAND_OVER: i32 = 7;

/// A pay cycle: payday p0 up to (not including) the next payday p1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cyc { pub p0: Ms, pub p1: Ms, pub upcoming: bool, pub ahead: bool, pub days_left: i32, pub cycle_days: i32, pub day_of: i32 }
impl Cyc { pub fn new(p0: Ms, p1: Ms) -> Cyc { Cyc { p0, p1, upcoming: false, ahead: false, days_left: 0, cycle_days: 0, day_of: 0 } } }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Expected { pub amt: f64, pub stipend: bool, pub partial: bool, pub join: Option<Ms>, pub worked: i32, pub dim: i32, pub assumed: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Salary { pub amt: f64, pub credited: Option<Ms>, pub bank: Option<String>, pub in_balance: bool, pub exp: Expected }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Split { pub amt: f64, pub savings: f64, pub ef: f64, pub family: f64, pub spend: f64, pub cap: f64, pub ef_saved: f64, pub ef_full: bool,
    pub ef_rule: f64, pub ef_take: f64, pub sav_take: f64 }
/// What one card takes from a salary: everything spent on it before that salary came in, whatever its due date.
/// `amt` is your own part of it: what you spent for someone else is off it, whether it's still coming back (`back`) or
/// they've paid you already (`repaid`: it's in your bank, set aside for this card). `left` is what's still to pay. When part of it
/// is on a later bill, `later` is that part, due on `later_due`. `by` is the day the salary came in, once it has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardBill { pub key: String, pub name: String, pub total: f64, pub left: f64, pub due: Ms, pub stmt: Ms, pub billed: bool, pub back: f64, pub amt: f64, pub paid: bool,
    pub later: f64, pub later_due: Ms, pub by: Option<Ms>, pub repaid: f64 }
impl CardBill {
    /// Plan's line under the card's name, and (under its amount) the whole sum when the salary pays only part of it:
    /// "Spent so far · bills 21 Dec · due 10 Jan · ₹900 is coming back from others" and "of ₹900" (the spaces in
    /// "bills 21 Dec" and "due 10 Jan" don't break).
    pub fn lines(&self, hide: bool) -> (String, String) {
        let m = |n: f64| if hide { "••••".to_string() } else { crate::fmt::money(n) };
        // a date and its word stay together ("due 31 Dec"), and a dot with what it follows, so a long line breaks after a dot
        let f = |d: Ms| crate::time::fmt(d).replace(' ', "\u{a0}");
        let mut line = if self.total < 0.5 {
            match self.by { Some(d) => format!("Nothing on it before\u{a0}{}", f(d)),
                None if self.billed => format!("Nothing on the {}\u{a0}bill\u{a0}· due\u{a0}{}", f(self.stmt), f(self.due)),
                None => format!("Nothing spent yet\u{a0}· bills\u{a0}{}\u{a0}· due\u{a0}{}", f(self.stmt), f(self.due)) }
        } else if self.paid && self.by.is_some() { format!("Spent before {}\u{a0}· paid", f(self.by.unwrap())) }
        else if self.later >= 0.5 { format!("{} due\u{a0}{}\u{a0}· {} more due\u{a0}{}", m(self.left - self.later), f(self.due), m(self.later), f(self.later_due)) }
        else if let Some(d) = self.by { format!("Spent before {}\u{a0}· due\u{a0}{}", f(d), f(self.due)) }
        else { format!("{}\u{a0}{}\u{a0}· due\u{a0}{}", if self.billed { "Bill\u{a0}of" } else { "Spent so far\u{a0}· bills" }, f(self.stmt), f(self.due)) };
        if self.by.is_none() && self.paid && self.total >= 0.5 { line += "\u{a0}· paid"; }
        if self.by.is_some() && !self.paid && self.total - self.left >= 0.5 { line += &format!("\u{a0}· {} paid", m(self.total - self.left)); }
        if self.back >= 0.5 { line += &format!("\u{a0}· {} is coming back from others", m(self.back)); }
        if self.repaid >= 0.5 { line += &format!("\u{a0}· others have paid you {}", m(self.repaid)); }
        let of = if self.total >= 0.5 && (self.total - self.amt).abs() >= 0.5 { format!("of {}", m(self.total)) } else { String::new() };
        (line, of)
    }
}
/// The money already in your bank that a salary adds to. Before the salary comes in: your balance now, less what still
/// has to leave before payday. After: what was there when it came in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InBank { pub now: f64, pub to_go: f64, pub to_go_names: Vec<String>, pub adds: f64, pub came: bool,
    /// what others have paid you back for spending still on your cards, and the cards it's for: it goes to those bills
    pub held: f64, pub held_for: Vec<String> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanDef { pub sal: f64, pub family: f64, pub sip: f64, pub ef: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct MonthPlan { pub cyc: Cyc, pub rule: bool, pub sal: Salary, pub amt: f64, pub def: PlanDef, pub family: f64, pub sip: f64, pub ef: f64,
    pub fixed: Vec<Planned>, pub fixed_total: f64, pub cards: Vec<CardBill>, pub cards_total: f64, pub spend: f64, pub split: Option<Split>, pub edited: bool,
    /// Your bank balance's part in it (None for a salary further off, or with no balance entered).
    pub bank: Option<InBank> }
impl MonthPlan {
    /// The salary less its split and fixed payments, before card bills and the bank balance.
    pub fn after_split(&self) -> f64 { self.amt - self.family - self.sip - self.ef - self.fixed_total }
    /// The bank's lines on Plan: (title, detail, amount), for the phone and the website.
    pub fn bank_lines(&self, hide: bool) -> Vec<(String, String, f64)> {
        let Some(b) = &self.bank else { return vec![] };
        let held = (b.held >= 0.5).then(|| ("Others paid you back".to_string(), format!("kept for {}", crate::fmt::and_list(&b.held_for)), -b.held));
        if b.came { let mut v = vec![("In the bank before it came in".to_string(), format!("{} is there now", if hide { "••••".to_string() } else { crate::fmt::money(b.now) }), b.adds + b.held)]; v.extend(held); return v; }
        let mut v = vec![("Money in bank".to_string(), "your balance now".to_string(), b.now)];
        if b.to_go >= 0.5 { v.push((format!("Still to go before {}", time::fmt(self.cyc.p0)), crate::fmt::and_list(&b.to_go_names), -b.to_go)); }
        v.extend(held);
        v
    }
    /// The line over (or in place of) the card bills: which spending this salary pays.
    pub fn cards_note(&self, prev: Ms) -> String {
        if self.cards.iter().all(|c| c.total < 0.5) && self.cards.iter().all(|c| !c.paid) { return if self.sal.credited.is_some() { "Nothing was owed on your cards when it came in.".into() } else { format!("No card bills yet. What you spend on cards after {} is paid from this salary.", time::fmt(prev)) }; }
        match self.sal.credited { Some(d) => format!("Everything you'd spent on cards before {}, whatever its due date.", time::fmt(d)), None => "Everything on your cards today, whatever its due date.".into() }
    }
    /// Everything there is to share out: the salary and what the bank adds to it.
    pub fn pot(&self) -> f64 { self.amt + self.bank.as_ref().map(|b| b.adds).unwrap_or(0.0) }
}
#[derive(Clone, Debug, PartialEq)]
pub struct GoalRow { pub g: Goal, pub saved: f64, pub moved_now: f64, pub need: f64, pub months_left: i32, pub done: bool, pub due: Option<Ms>, pub pct: f64,
    pub by_rule: bool, pub emis: Vec<Planned>, pub next_emi: Option<Planned>,
    /// This month's amount (what `need` suggests, or what you set for the month: `mine`); it stays put all month, and
    /// `short` is the part of it the month's free money doesn't cover (a warning; it doesn't change the amount).
    pub funded: f64, pub short: f64, pub mine: bool,
    /// Next month's amount, catching up on its own: what's still needed ÷ the months left after this one. `next` if this
    /// month's plan gets moved (anything not funded this month moves into it), `next_skip` if nothing more is moved this
    /// month; both from what you've actually moved so far. None in a goal's last month, for the emergency fund and EMIs.
    pub next: Option<f64>, pub next_skip: Option<f64> }
#[derive(Clone, Debug, PartialEq)]
pub struct SetAside { pub name: String, pub kind: String, pub left: f64 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usual { pub amt: f64, pub family: f64, pub sip: f64, pub ef: f64, pub spend: f64, pub ef_full: bool }

impl Engine {
    /// Payday in a month: payDay 0 = the last working day, otherwise that day (31 = the last day).
    pub fn pay_on(&self, y: i32, m: i32) -> Ms {
        let day = self.settings.pay_day;
        if day > 0 { return on_day(y, m, day); }
        let mut d = on_day(y, m, 31);
        while matches!(crate::time::dow(d), 0 | 6) { d = add_days(d, -1); }
        d
    }
    pub fn next_cycle(&self, c: &Cyc) -> Cyc { let p = parts(c.p1); Cyc::new(c.p1, self.pay_on(p.y, p.m + 1)) }
    /// The pay cycle a date falls in.
    pub fn cycle_at(&self, d: Ms) -> Cyc {
        let t = sod(d); let p = parts(t);
        let mut p1 = self.pay_on(p.y, p.m);
        if p1 <= t { p1 = self.pay_on(p.y, p.m + 1); }
        let q = parts(p1);
        Cyc::new(self.pay_on(q.y, q.m - 1), p1)
    }
    /// Payday to payday; on payday itself a new cycle starts.
    pub fn pay_cycle(&self) -> Cyc {
        let now = self.today(); let p = parts(now);
        let mut p1 = self.pay_on(p.y, p.m);
        if p1 <= now { p1 = self.pay_on(p.y, p.m + 1); }
        let q = parts(p1);
        let p0 = self.pay_on(q.y, q.m - 1);
        Cyc { p0, p1, upcoming: false, ahead: false, days_left: days(now, p1).max(1), cycle_days: days(p0, p1).max(1), day_of: days(p0, now) }
    }
    /// Your first salary's date (a year ago when it isn't set).
    pub fn first_payday(&self) -> Ms {
        if let Some(d) = parse_iso(&self.offer.first_payday) { return d; }
        let t = parts(self.today());
        local(t.y - 1, t.m, t.d.min(28))
    }
    /// Pay cycles from the one before your first salary up to one starting within 5 days.
    pub fn plan_cycles(&self) -> Vec<Cyc> {
        let soon = self.now() + 5 * D;
        let mut out = vec![];
        let mut c = self.cycle_at(self.first_payday() - 3 * D);
        let mut i = 0;
        while i < 60 && c.p0 <= soon { out.push(c); c = self.next_cycle(&c); i += 1; }
        out
    }
    pub fn goal_saved_before(&self, g: &Goal, when: Ms) -> f64 {
        g.start + self.contribs.iter().filter(|c| c.goal == g.id && parse_iso_at(&c.date, 12).map(|t| t < when).unwrap_or(false)).map(|c| c.amt).sum::<f64>()
    }
    pub fn pf_on(&self, d: Option<Ms>) -> f64 {
        let full = self.offer.pf * self.offer.basic;
        match d { Some(d) if !self.offer.pf_cap_from.is_empty() && iso(d) >= self.offer.pf_cap_from => full.min(self.offer.pf_cap), _ => full }
    }
    pub fn pt_on(&self, d: Option<Ms>) -> f64 {
        match (d, self.offer.pt_feb) { (Some(d), Some(f)) if parts(d).m == 1 => f, _ => self.offer.pt }
    }
    pub fn take_home_on(&self, d: Ms) -> f64 { crate::fmt::round(self.offer.gross + self.offer.allow - self.pf_on(Some(d)) - self.pt_on(Some(d))) }
    pub fn regular_take_home(&self) -> f64 {
        let now = self.today();
        let d = parse_iso(&self.offer.pf_cap_from).filter(|f| *f > now).unwrap_or(now);
        crate::fmt::round(self.offer.gross + self.offer.allow - self.pf_on(Some(d)) - self.offer.pt)
    }
    pub fn auto_inc(&self) -> bool { self.settings.inc == Some(self.regular_take_home()) }

    /// What a cycle's payday should bring, before the credit shows up.
    pub fn expected_for(&self, cyc: &Cyc) -> Expected {
        let first = self.first_payday();
        let gap = days(first, cyc.p0);
        if gap < -5 { return Expected { amt: self.offer.stipend, stipend: true, ..Default::default() }; }
        if gap > 5 { return Expected { amt: if self.auto_inc() { self.take_home_on(cyc.p0) } else { self.settings.inc0() }, ..Default::default() }; }
        let f = parts(first);
        let m_start = local(f.y, f.m, 1);
        let dim = month_days(f.y, f.m);
        let m_end = local(f.y, f.m, dim);
        let tomorrow = self.today() + D;
        let joined = if time::is_iso(&self.settings.joined) { parse_iso(&self.settings.joined) } else { None };
        let join = joined.unwrap_or(tomorrow.max(m_start));
        let before = if join <= m_start { 0 } else if join > m_end { dim } else { parts(join).d - 1 };
        let worked = (dim - before).min(dim).max(0);
        let fr = worked as f64 / dim as f64;
        let amt = if worked > 0 { crate::fmt::round((self.offer.gross - self.pf_on(Some(cyc.p0))) * fr + self.offer.allow - self.pt_on(Some(cyc.p0))) } else { 0.0 };
        Expected { amt, partial: true, join: Some(join), worked, dim, assumed: joined.is_none(), stipend: false }
    }
    /// The pay that started a cycle: the actual credit if it has arrived, otherwise what's expected.
    pub fn salary_for(&self, cyc: &Cyc) -> Salary {
        let exp = self.expected_for(cyc);
        let (lo, hi) = (cyc.p0 - 5 * D, cyc.p0 + 10 * D);
        let near: Vec<Row> = self.bank_tx().into_iter().filter(|t| self.is_bank(&t.t) && t.t.dir == "in" && !self.self_tx.contains(&t.t.id) && t.t.ts >= lo && t.t.ts <= hi).collect();
        let from_work: Vec<&Row> = near.iter().filter(|t| (t.man && t.t.cat == "Salary") || (t.t.amt >= 1000.0 && self.salary_re.is_match(&format!("{} {}", t.t.desc, t.t.raw)))).collect();
        let mut pool: Vec<&Row> = if !from_work.is_empty() { from_work } else { near.iter().filter(|t| exp.amt != 0.0 && t.t.amt >= 0.7 * exp.amt).collect() };
        pool.sort_by(|a, b| b.t.amt.partial_cmp(&a.t.amt).unwrap());
        if let Some(cr) = pool.first() {
            return Salary { amt: cr.t.amt, credited: Some(cr.t.ts), bank: self.bank_of(&cr.t.account).map(|b| b.key.clone()), in_balance: false, exp };
        }
        // no alert, but you set your salary account's balance on or after payday: it's already in that balance
        let sal_bank = if self.settings.hob.is_some() && self.banks.len() > 1 { self.banks.get(1) } else { self.banks.first() };
        if let Some(b) = sal_bank {
            let set_at = self.settings.get(b.at).unwrap_or(0.0) as Ms;
            if exp.amt != 0.0 && !exp.stipend && set_at >= cyc.p0 && set_at < cyc.p1 {
                return Salary { amt: exp.amt, credited: Some(cyc.p0.max(set_at.min(self.now()))), bank: Some(b.key.clone()), in_balance: true, exp };
            }
        }
        Salary { amt: exp.amt, credited: None, bank: None, in_balance: false, exp }
    }
    pub fn pay_note(&self, sal: &Salary) -> String {
        if sal.in_balance { return "in the balance you set".into(); }
        if let Some(c) = sal.credited { return format!("credited {}", time::fmt(c)); }
        let e = &sal.exp;
        if e.partial { return format!("first salary, {} of {} days{}", e.worked, e.dim, if e.assumed { format!(", if you join {}", time::fmt(e.join.unwrap_or(0))) } else { String::new() }); }
        if e.stipend { "stipend, expected".into() } else { "expected".into() }
    }
    pub fn ef_goal(&self) -> Option<&Goal> { self.goals.iter().find(|g| g.name.to_lowercase().contains("emergency")) }
    /// Splits one salary by the rule. ef_saved = what the emergency fund held before it.
    pub fn split_salary(&self, amt: f64, ef_saved: f64) -> Split {
        let r = &self.rule; let cap = r.ef_cap_x * amt;
        let ef = (r.ef * amt).min((cap - ef_saved).max(0.0));
        let savings = r.savings * amt + (r.ef * amt - ef);
        let family = r.family * amt;
        Split { amt, savings, ef, family, spend: amt - savings - ef - family, cap, ef_saved, ef_full: ef < 0.5, ef_rule: ef, ef_take: 0.0, sav_take: 0.0 }
    }
    pub fn planned_in(&self, cyc: &Cyc) -> Vec<Planned> {
        self.planned.iter().filter(|p| { let d = parse_iso(&p.due).unwrap(); d >= sod(cyc.p0) && d < sod(cyc.p1) }).cloned().collect()
    }
    pub fn split_for(&self, cyc: &Cyc, amt: Option<f64>) -> Split {
        let g = self.ef_goal();
        let mut s = self.split_salary(amt.unwrap_or_else(|| self.salary_for(cyc).amt), g.map(|g| self.goal_saved_before(g, cyc.p0)).unwrap_or(0.0));
        let due = self.planned_in(cyc);
        let mut from_shares: f64 = due.iter().filter(|p| p.from == "savings").map(|p| p.amt).sum();
        let off_top: f64 = due.iter().filter(|p| p.from != "savings").map(|p| p.amt).sum();
        let ef_take = s.ef.min(from_shares); from_shares -= ef_take;
        let sav_take = s.savings.min(from_shares); from_shares -= sav_take;
        s.ef_rule = s.ef; s.ef -= ef_take; s.savings -= sav_take; s.ef_take = ef_take; s.sav_take = sav_take; s.spend = s.spend - off_top - from_shares;
        s
    }
    pub fn rule_on(&self, d: Ms) -> bool { !self.rule.from.is_empty() && parse_iso(&self.rule.from).map(|f| sod(d) >= f).unwrap_or(false) }
    pub fn family_item(&self) -> String { format!("Money to {}", if self.family.is_empty() { "family" } else { &self.family }) }
    pub fn is_family_item(&self, p: &Planned) -> bool { !self.family.is_empty() && p.name.to_lowercase().starts_with(&self.family_item().to_lowercase()) }
    pub fn family_title(&self) -> String {
        if self.family.is_empty() { return "Family".into(); }
        let mut c = self.family.chars();
        match c.next() { Some(f) if f.is_ascii_alphanumeric() || f == '_' => f.to_uppercase().collect::<String>() + c.as_str(), _ => self.family.clone() }
    }
    pub fn emis_for(&self, g: &Goal) -> Vec<Planned> { self.planned.iter().filter(|p| p.goal.as_ref().map(|r| r.is_match(&g.name)).unwrap_or(false)).cloned().collect() }

    /// The salary the planner works on: your first salary until it has started a pay cycle, then this month's.
    pub fn plan_cycle(&self) -> Cyc {
        let c = self.pay_cycle();
        if days(self.first_payday(), c.p0) < -5 { let mut n = self.next_cycle(&c); n.upcoming = true; n } else { c }
    }
    pub fn plan_view_auto(&self) -> &'static str {
        let base = self.plan_cycle();
        if base.upcoming { return "cur"; }
        let mp = self.month_plan(&base);
        // the next salary is in already (a day or two early): this one is over
        if self.live_salary().p0 > base.p0 { return "next"; }
        if mp.sal.credited.is_none() { return "cur"; }
        // nearly payday: what it hasn't paid is the coming one's
        if self.hands_over(&base) { return "next"; }
        // the one you got stays until it's sent (or 3 days on) and what it owes on your cards is paid
        if mp.cards.iter().any(|c| c.left - c.back >= 0.5) { return "cur"; }
        if self.still_to_set_aside(&mp).is_empty() || days(base.p0, self.today()) > 3 { "next" } else { "cur" }
    }
    pub fn plan_cycle_view(&self) -> Cyc {
        let base = self.plan_cycle();
        if base.upcoming { return base; }
        let v = self.plan_view.clone().unwrap_or_else(|| self.plan_view_auto().to_string());
        if v == "next" || v == "after" { let mut n = self.next_cycle(&base); if v == "after" { n = self.next_cycle(&n); } n.ahead = true; n } else { base }
    }
    pub fn plan_key(cyc: &Cyc) -> String { format!("plan|{}", iso(cyc.p0)) }
    /// A goal's month runs from the 1st: what's moved, what's needed and the amount you set all go by it, so this
    /// month's amount is worked out once, on the 1st, and doesn't move with the salary month's figures.
    pub fn goal_month(&self) -> Ms { let p = parts(self.today()); local(p.y, p.m, 1) }
    pub fn goal_month_key(id: &str, ym: &str) -> String { format!("goalMonth|{}|{}", id, ym) }
    /// The amount you set for a goal this month, if you did.
    pub fn goal_month_set(&self, id: &str) -> Option<f64> {
        self.overrides.get(&Self::goal_month_key(id, &crate::time::ym_of(self.goal_month()))).and_then(|v| v.as_f64())
    }
    fn plan_edit(&self, cyc: &Cyc, k: &str) -> Option<f64> {
        self.overrides.get(&Self::plan_key(cyc)).and_then(|o| o.as_object()).and_then(|o| o.get(k)).and_then(|v| v.as_f64())
    }
    /// This month's split (the sliders on Plan), the card bills it pays and the money already in your bank.
    pub fn month_plan(&self, cyc: &Cyc) -> MonthPlan {
        let mut m = self.month_split(cyc);
        m.cards = self.card_bills_for(cyc);
        m.cards_total = m.cards.iter().map(|c| c.amt).sum();
        m.bank = self.in_bank(&m);
        m.spend = m.pot() - m.family - m.sip - m.ef - m.fixed_total - m.cards_total;
        m
    }
    /// The salary and its split on their own.
    pub fn month_split(&self, cyc: &Cyc) -> MonthPlan {
        let sal = self.salary_for(cyc);
        let rule = self.rule_on(cyc.p0);
        let o_sal = self.plan_edit(cyc, "sal");
        let sal_at = self.plan_edit(cyc, "salAt");
        // a salary you set before it came in was an estimate: once it's credited the real amount wins
        let sal_set = o_sal.is_some() && !(sal.credited.is_some() && !(sal_at.map(|a| a > sal.credited.unwrap() as f64).unwrap_or(false)));
        let amt = if sal_set { o_sal.unwrap() } else { sal.amt };
        let due = self.planned_in(cyc);
        let fixed: Vec<Planned> = due.iter().filter(|p| !self.is_family_item(p)).cloned().collect();
        let fixed_total: f64 = fixed.iter().map(|p| p.amt).sum();
        let split = if rule { Some(self.split_for(cyc, Some(amt))) } else { None };
        let def = match &split { Some(s) => PlanDef { sal: sal.amt, family: s.family, sip: s.savings, ef: s.ef },
            None => PlanDef { sal: sal.amt, family: due.iter().filter(|p| self.is_family_item(p)).map(|p| p.amt).sum(), sip: 0.0, ef: 0.0 } };
        let family = self.plan_edit(cyc, "family").unwrap_or(def.family);
        let sip = self.plan_edit(cyc, "sip").unwrap_or(def.sip);
        let ef = self.plan_edit(cyc, "ef").unwrap_or(def.ef);
        let edited = sal_set || ["family", "sip", "ef"].iter().any(|k| self.plan_edit(cyc, k).is_some());
        MonthPlan { cyc: *cyc, rule, sal, amt, def, family, sip, ef, fixed, fixed_total, cards: vec![], cards_total: 0.0,
            spend: amt - family - sip - ef - fixed_total, split, edited, bank: None }
    }
    fn bills_from_salary(&self, cyc: &Cyc) -> bool { iso(cyc.p0) >= self.rule.bills_from }
    pub fn cards_paid_later(&self, cyc: &Cyc) -> bool { iso(cyc.p1) >= self.rule.bills_from }

    /// The salary you're living on: this pay month's, or the next one when it came in a day or two early.
    pub fn live_salary(&self) -> Cyc {
        let cur = self.pay_cycle(); let next = self.next_cycle(&cur);
        if self.salary_for(&next).credited.map(|ts| ts <= self.now()).unwrap_or(false) { next } else { cur }
    }
    /// Payday has come but the money hasn't yet (given up on after 10 days).
    fn awaited(&self, cyc: &Cyc, sal: &Salary) -> bool { sal.credited.is_none() && cyc.p0 <= self.today() && days(cyc.p0, self.today()) <= 10 }
    /// This salary's month is nearly over, so the next one takes on whatever is still owed.
    fn hands_over(&self, live: &Cyc) -> bool { days(self.today(), live.p1) <= HAND_OVER }
    /// When a salary took over your cards: what you spend after this is the next one's. None while it's still to come.
    fn cards_until(&self, cyc: &Cyc) -> Option<Ms> {
        let sal = self.salary_for(cyc);
        match sal.credited {
            Some(ts) => Some(if sal.in_balance { cyc.p0 } else { ts }),
            None => if cyc.p0 > self.today() || self.awaited(cyc, &sal) { None } else { Some(cyc.p0) },
        }
    }
    /// The moment a salary month's bank sums count from: payday, or the day the salary came in if that was earlier.
    pub fn money_from(&self, cyc: &Cyc) -> Ms {
        let sal = self.salary_for(cyc);
        match sal.credited { Some(ts) if !sal.in_balance => sod(ts).min(cyc.p0), _ => cyc.p0 }
    }
    /// The card bills a salary pays: everything spent on your cards before it came in, whatever the due date, and
    /// nothing spent after (that's the next one's). So before payday the coming salary has all you owe on cards today,
    /// and the one after it has none. A bill can hold both: the salaries share it by the day you spent.
    pub fn card_bills_for(&self, cyc: &Cyc) -> Vec<CardBill> {
        let live = self.live_salary();
        if !self.bills_from_salary(cyc) || cyc.p0 < live.p0 { return vec![]; }
        let is_live = cyc.p0 == live.p0;
        let now = self.now();
        // spending up to `from` is an earlier salary's, and after `to` a later one's
        let from: Option<Ms> = if is_live { None } else if cyc.p0 == self.next_cycle(&live).p0 { if self.bills_from_salary(&live) && !self.hands_over(&live) { Some(self.cards_until(&live).unwrap_or(now)) } else { None } } else { Some(now) };
        let to = if is_live { self.cards_until(cyc) } else { None };
        let states = self.all_cards();
        let back = self.owed_back(&states).parts;
        let since = self.money_from(cyc);
        let banked = self.bank_balance().is_some();
        let mut out = vec![];
        for st in &states {
            let g = &st.key; let c = st.c; let cfg = &self.groups[g];
            let added = self.manual_card_tx(g, &st.members);
            let lines: Vec<&Tx> = self.tx.iter().filter(|t| st.members.iter().any(|m| *m == t.account)).chain(added.iter()).collect();
            let spent = |t0: Ms| lines.iter().filter(|t| t.ts > t0).map(|t| if t.out() { t.amt } else { -t.amt }).sum::<f64>().max(0.0);
            let others = |t0: Ms| lines.iter().filter(|t| t.ts > t0 && t.out() && self.note_of(&t.id).map(|n| n.for_someone_else).unwrap_or(false)).map(|t| t.amt).sum::<f64>();
            let repaid_on = self.repaid_on(g);
            let still = |t0: Ms| lines.iter().filter(|t| t.ts > t0 && t.out() && self.note_of(&t.id).map(|n| n.for_someone_else).unwrap_or(false)).map(|t| t.amt - repaid_on.get(&t.id).copied().unwrap_or(0.0)).sum::<f64>();
            // what's owed now, oldest first: an earlier salary's part, this one's, a later one's
            let newer = to.map(|t| spent(t).min(st.owed)).unwrap_or(0.0);
            let older = from.map(|t| (st.owed - spent(t)).max(0.0)).unwrap_or(0.0);
            let left = (st.owed - older - newer).max(0.0);
            // of it, what's on the bill that has closed; the rest is on the next one
            let on_bill = ((st.billed_left - older).max(0.0)).min(left);
            let on_next = left - on_bill;
            // card EMIs the bank will put on the card before this salary comes in
            let emi: Vec<&Tx> = self.scheduled.iter().filter(|t| !is_live && self.card_cfg.get(&t.account).map(|x| x.group == *g).unwrap_or(false)
                && sod(t.ts) < cyc.p0 && (cyc.p0 == self.next_cycle(&live).p0 || sod(t.ts) >= self.cycle_at(add_days(cyc.p0, -1)).p0)).collect();
            let emis: f64 = emi.iter().map(|t| t.amt).sum();
            // paid from this salary already (payments beyond it went to what you've spent since)
            let paid = if is_live {
                let p: f64 = self.eff_payments.iter().filter(|x| x.group == *g && x.ts >= since).map(|x| x.amt).sum();
                (p - to.map(|t| (spent(t) - newer).max(0.0)).unwrap_or(0.0)).max(0.0)
            } else { 0.0 };
            // spent for someone else and coming back: the newest part of it first belongs to the later salary
            let owed_back: f64 = back.iter().filter(|p| p.card == *g).map(|p| p.amt).sum();
            let back_new = to.map(|t| still(t).min(newer)).unwrap_or(0.0).min(owed_back);
            let b = from.map(|t| still(t).min(owed_back)).unwrap_or(owed_back - back_new).min(left);
            // and what they've already paid you for it: it's in your bank, for this bill, not yours to find again
            let all_others = st.others_billed + st.others_unbilled;
            let all_new = to.map(|t| others(t).min(newer)).unwrap_or(0.0).min(all_others);
            let gross = from.map(|t| others(t).min(all_others)).unwrap_or(all_others - all_new).min(left);
            let repaid = if banked { (gross - b).max(0.0) } else { 0.0 };

            let first = cfg.first_stmt.as_deref().and_then(parse_iso).filter(|f| *f > c.next_stmt);
            let (nstmt, ndue) = match first { Some(f) => (f, add_days(f, cfg.due_after)), None => match emi.first().filter(|_| on_next < 0.5) {
                Some(t) => { let x = cycle_for(cfg, sod(t.ts)); (x.next_stmt, x.next_due) } None => (c.next_stmt, c.next_due) } };
            let total = left + emis + paid;
            let mut row = CardBill { key: g.clone(), name: self.card_short(g), total, left: left + emis, back: b, repaid, amt: total - b - repaid, paid: total >= 0.5 && left + emis < 0.5,
                due: ndue, stmt: nstmt, billed: false, by: if is_live { to } else { None }, ..Default::default() };
            if on_bill >= 0.5 {
                row.billed = true; row.stmt = c.stmt; row.due = c.due;
                if on_next + emis >= 0.5 { row.later = on_next + emis; row.later_due = ndue; }
                // a bill from before that one, still unpaid: it comes first, and the rest is "more"
                let overdue = (st.prev_unpaid - older).max(0.0).min(on_bill);
                if overdue >= 0.5 { row.stmt = c.prev_stmt; row.due = c.prev_due; row.later = left + emis - overdue; row.later_due = if on_bill - overdue >= 0.5 { c.due } else { ndue }; if row.later < 0.5 { row.later = 0.0; } }
            } else if total < 0.5 && from.is_none() && st.billed >= 0.5 && !is_live {
                // nothing owed: the bill you've paid
                row.billed = true; row.stmt = c.stmt; row.due = c.due; row.total = st.billed; row.paid = true;
            }
            out.push(row);   // every open card, even at ₹0
        }
        out.sort_by_key(|b| b.due);
        out
    }
    /// The bank balance's part in a salary's plan (see InBank): for the salary you're living on and the one after it.
    fn in_bank(&self, m: &MonthPlan) -> Option<InBank> {
        let bal = self.bank_balance()?.bal;
        let live = self.live_salary(); let cyc = &m.cyc;
        let for_cards: Vec<&CardBill> = m.cards.iter().filter(|c| c.repaid >= 0.5).collect();
        let (held, held_for): (f64, Vec<String>) = (for_cards.iter().map(|c| c.repaid).sum(), for_cards.iter().map(|c| c.name.clone()).collect());
        if cyc.p0 == live.p0 {
            // back to the moment before it came in: today's balance without what has moved since
            let from = self.money_from(cyc);
            let bank: Vec<Row> = self.bank_tx().into_iter().filter(|t| self.is_bank(&t.t) && self.bank_of(&t.t.account).map(|b| self.settings.get(b.ob).is_some()).unwrap_or(false)).collect();
            let moved: f64 = bank.iter().filter(|t| t.t.ts >= from).map(|t| t.t.signed()).sum();
            // the split's transfers made in the days before payday are this salary's too
            let ahead: f64 = bank.iter().filter(|t| t.t.ts >= cyc.p0 - 5 * D && t.t.ts < from && t.t.out() && self.planned_tx.get(&t.t.id).map(|n| *n == self.family_item() || n == "SIP" || n == "Emergency fund").unwrap_or(false)).map(|t| t.t.amt).sum();
            let adds = bal - moved + ahead - if m.sal.in_balance { m.sal.amt } else { 0.0 };
            // only what they paid before it came in is part of that; money since then isn't counted in the first place
            let early: f64 = self.group_order.iter().flat_map(|g| self.paid_back_for(g)).filter(|x| x.0 < from).map(|x| x.1).sum();
            let held = held.min(early);
            return Some(InBank { now: bal, adds: adds - held, came: true, held, held_for, ..Default::default() });
        }
        if cyc.p0 != self.next_cycle(&live).p0 { return None; }
        let sal = self.salary_for(&live);
        if self.awaited(&live, &sal) { return None; }      // it depends on a salary that isn't in yet
        let mut go: Vec<(String, f64)> = vec![];
        let first_ahead = self.plan_cycle().upcoming;
        if !first_ahead && sal.credited.is_some() { for x in self.still_to_set_aside(&self.month_split(&live)) { if !x.kind.is_empty() { go.push((x.name, x.left)); } } }
        let paid: HashSet<&String> = self.planned_tx.values().collect();
        for p in self.planned.iter().filter(|p| !self.is_family_item(p) && !paid.contains(&p.name)) {
            let d = parse_iso(&p.due).unwrap();
            if d >= add_days(self.today(), -7) && d < cyc.p0 { go.push((p.name.clone(), p.amt)); }
        }
        let cards: f64 = if self.hands_over(&live) { 0.0 } else { self.card_bills_for(&live).iter().map(|c| (c.left - c.back).max(0.0)).sum() };
        if cards >= 0.5 { go.push((format!("card bills from the {} salary", time::fmt(live.p0)), cards)); }
        let to_go: f64 = go.iter().map(|x| x.1).sum();
        Some(InBank { now: bal, to_go, to_go_names: go.into_iter().map(|x| x.0).collect(), adds: bal - to_go - held, came: false, held, held_for })
    }
    /// What a month's split still has to take out of your account.
    pub fn still_to_set_aside(&self, mp: &MonthPlan) -> Vec<SetAside> {
        let (lo, hi) = (mp.cyc.p0 - 5 * D, mp.cyc.p1);
        let in_cyc = |ts: Ms| ts >= lo && ts < hi;
        let sent = |name: &str| self.tx.iter().filter(|t| in_cyc(t.ts) && self.planned_tx.get(&t.id).map(|n| n == name).unwrap_or(false)).map(|t| t.amt).sum::<f64>();
        let invested: f64 = self.tx.iter().filter(|t| self.is_bank(t) && t.out() && !self.self_tx.contains(&t.id) && in_cyc(t.ts) && !self.planned_tx.contains_key(&t.id)
            && self.with_rules(t).t.cat == "Investments").map(|t| t.amt).sum();
        let ef_logged: f64 = match self.ef_goal() {
            Some(g) => self.contribs.iter().filter(|c| c.goal == g.id && parse_iso_at(&c.date, 12).map(in_cyc).unwrap_or(false)).map(|c| c.amt).sum(),
            None => 0.0,
        };
        let mut rows = vec![
            SetAside { name: if self.family.is_empty() { "family".into() } else { self.family.clone() }, kind: "family".into(), left: mp.family - sent(&self.family_item()) },
            SetAside { name: "SIP".into(), kind: "sip".into(), left: mp.sip - sent("SIP") - invested },
            SetAside { name: "emergency fund".into(), kind: "ef".into(), left: mp.ef - sent("Emergency fund") - ef_logged },
        ];
        let tail = re_i(r"\s+\d+ of \d+$").unwrap();
        for p in &mp.fixed { rows.push(SetAside { name: tail.replace(&p.name, "").to_string(), kind: String::new(), left: p.amt - sent(&p.name) }); }
        rows.into_iter().map(|mut r| { r.left = r.left.max(0.0); r }).filter(|r| r.left >= 1.0).collect()
    }
    /// Each goal's amount for this month; the month's free money covers them in priority order (goalPlan). A goal
    /// with a date goes by calendar months (goal_month); the emergency fund (by your rule) by the salary month.
    pub fn goal_plan(&self, cyc: &Cyc) -> Vec<GoalRow> {
        let mp = self.month_plan(cyc);
        let ef = if mp.rule { self.ef_goal().cloned() } else { None };
        let mut avail = if mp.rule { mp.sip } else { (mp.spend - self.settings.buffer).max(0.0) };
        let today = self.today();
        let gm = self.goal_month();
        let mut rows: Vec<GoalRow> = self.goals.iter().map(|g| {
            let due0 = parse_iso(&g.date);
            if let (Some(efg), Some(split)) = (&ef, &mp.split) {
                if g.id == efg.id {
                    let saved = self.goal_saved_before(g, i64::MAX / 4);
                    let before = self.goal_saved_before(g, cyc.p0);
                    let target = split.cap;
                    let mut gg = g.clone(); gg.target = target;
                    let rate = if split.ef_rule != 0.0 { split.ef_rule } else { 1.0 };
                    return GoalRow { g: gg, saved, moved_now: saved - before, need: mp.ef, months_left: (((target - saved) / rate).ceil() as i32).max(1), done: saved >= target - 0.5,
                        due: due0, pct: if target != 0.0 { (saved / target * 100.0).min(100.0) } else { 0.0 }, by_rule: true, emis: vec![], next_emi: None, funded: 0.0, short: 0.0, mine: false,
                        next: None, next_skip: None };
                }
            }
            let emis = self.emis_for(g);
            if !emis.is_empty() {
                let paid: f64 = emis.iter().filter(|p| parse_iso(&p.due).unwrap() <= today).map(|p| p.amt).sum();
                let next = emis.iter().find(|p| parse_iso(&p.due).unwrap() > today).cloned();
                let total: f64 = emis.iter().map(|p| p.amt).sum();
                let mut gg = g.clone(); gg.target = total;
                return GoalRow { g: gg, saved: paid, moved_now: 0.0, need: 0.0, months_left: 1, done: next.is_none(), due: parse_iso(&emis.last().unwrap().due),
                    pct: if total != 0.0 { (paid / total * 100.0).min(100.0) } else { 0.0 }, by_rule: false, next_emi: next, emis, funded: 0.0, short: 0.0, mine: false, next: None, next_skip: None };
            }
            let mine: Vec<&Contrib> = self.contribs.iter().filter(|c| c.goal == g.id).collect();
            let saved = g.start + mine.iter().map(|c| c.amt).sum::<f64>();
            // what was in it on the 1st, and the months from this one to the date's: the month's amount comes from these
            let before = g.start + mine.iter().filter(|c| parse_iso_at(&c.date, 12).map(|t| t < gm).unwrap_or(false)).map(|c| c.amt).sum::<f64>();
            let months_left = match due0 { Some(d) => { let (a, b) = (parts(d), parts(gm)); ((a.y - b.y) * 12 + a.m - b.m).max(1) }, None => 1 };
            let done = saved >= g.target - 0.5;
            let need = if done { 0.0 } else { ((g.target - before) / months_left as f64).ceil().max(0.0) };
            // your own amount for the month (never more than the goal still needed on the 1st)
            let set = if done { None } else { self.goal_month_set(&g.id).map(|v| v.min((g.target - before).max(0.0)).max(0.0)) };
            GoalRow { g: g.clone(), saved, moved_now: saved - before, need, months_left, done, due: due0, pct: if g.target != 0.0 { (saved / g.target * 100.0).min(100.0) } else { 0.0 },
                by_rule: false, emis: vec![], next_emi: None, funded: set.unwrap_or(need), short: 0.0, mine: set.is_some(), next: None, next_skip: None }
        }).collect();
        let prio = |g: &Goal| if g.prio == 0.0 { 2.0 } else { g.prio };
        rows.sort_by(|a, b| prio(&a.g).partial_cmp(&prio(&b.g)).unwrap().then(a.due.unwrap_or(0).cmp(&b.due.unwrap_or(0))));
        for p in rows.iter_mut() {
            if p.by_rule || !p.emis.is_empty() { p.funded = p.need; p.short = 0.0; continue; }
            // the month's amount stays as it is; what the free money doesn't cover shows as short
            let covered = p.funded.min(avail); avail -= covered; p.short = p.funded - covered;
            if !p.done && p.months_left > 1 {
                let after = (p.months_left - 1) as f64;
                let left_now = (p.funded - p.moved_now).max(0.0);
                let still = (p.g.target - p.saved).max(0.0);
                p.next = Some(((still - left_now).max(0.0) / after).ceil());
                p.next_skip = Some((still / after).ceil());
            }
        }
        rows
    }
    /// A month with no one-off payments: your salary split by your rule.
    pub fn usual_month(&self) -> Option<Usual> {
        let inc = self.settings.inc0();
        if inc == 0.0 { return None; }
        let s = self.split_salary(inc, self.ef_goal().map(|g| self.goal_saved_before(g, i64::MAX / 4)).unwrap_or(0.0));
        Some(Usual { amt: inc, family: s.family, sip: s.savings, ef: s.ef, spend: s.spend, ef_full: s.ef_full })
    }
    /// A card account's short name: "Bank Gold add-on ·1234" → "Bank Gold".
    pub fn card_short(&self, g: &str) -> String {
        match self.groups.get(g) { Some(gr) => strip_short(&gr.short), None => g.to_string() }
    }
}
pub fn strip_short(s: &str) -> String {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"\s+add-on|\s*·\d{4}").unwrap()).replace_all(s, "").to_string()
}
