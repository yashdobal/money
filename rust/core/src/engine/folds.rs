//! The one line each folded section of Plan and Rewards shows: what's inside, before you open it.

use super::*;
use crate::fmt::{money, plural};

/// A section's line: which section, what it says, and its colour ("" or "warn").
#[derive(Clone, Debug, PartialEq)]
pub struct Fold { pub id: &'static str, pub line: String, pub tone: &'static str }
fn fold(id: &'static str, line: String) -> Fold { Fold { id, line, tone: "" } }

impl Engine {
    pub fn plan_folds(&self) -> Vec<Fold> {
        let mut out = vec![];
        if self.settings.inc0() != 0.0 {
            let mp = self.month_plan(&self.plan_cycle_view());
            out.push(if mp.spend < 0.0 { Fold { id: "flow", line: format!("{} {} more than you have", if mp.cards_total >= 1.0 { "Card bills and the split are" } else { "The split is" }, money(-mp.spend)), tone: "warn" } }
                else { fold("flow", format!("{} of {} is yours to spend", money(mp.spend), money(mp.pot()))) });
        }
        let cards = self.all_cards(); let hero = self.hero_model(&cards);
        let next = self.calendar_events(&cards, hero.f.as_ref()).into_iter().find(|e| e.n >= 0 && !e.soft && e.dot != "stmt");
        out.push(fold("cal", match next { Some(e) => format!("Next: {}, {}", e.title, match e.n { 0 => "today".to_string(), 1 => "tomorrow".into(), n => format!("in {}", plural(n as i64, "day")) }), None => "Nothing in the next few weeks".into() }));
        let goals = self.goal_plan(&self.pay_cycle());
        let (left, short): (f64, f64) = goals.iter().filter(|g| !g.done).fold((0.0, 0.0), |a, g| (a.0 + (g.funded - g.moved_now).max(0.0), a.1 + if g.by_rule { 0.0 } else { g.short }));
        let n = plural(goals.len() as i64, "goal");
        out.push(if goals.is_empty() { fold("goals", "None yet".into()) } else if short >= 1.0 { Fold { id: "goals", line: format!("{} · {} short this month", n, money(short)), tone: "warn" } }
            else if left >= 1.0 { fold("goals", format!("{} · {} still to move this month", n, money(left))) } else { fold("goals", format!("{} · nothing left to move this month", n)) });
        let emis: Vec<_> = self.emi_model(); let on: Vec<_> = emis.iter().filter(|x| x.done < x.tenure).collect();
        out.push(fold("emis", if emis.is_empty() { "None".into() } else if on.is_empty() { "All paid".into() } else { format!("{} running · {} a month", on.len(), money(on.iter().map(|x| x.per).sum())) }));
        let s = self.subs_model();
        out.push(fold("subs", if s.list.is_empty() { "None found yet".into() } else { format!("{} · {} a month", plural(s.list.len() as i64, "subscription"), money(s.monthly)) }));
        out
    }
    pub fn rewards_folds(&self, m: &RewardsModel) -> Vec<Fold> {
        let mut out = vec![];
        let rows: Vec<_> = m.month.iter().filter(|h| h.card.is_some()).collect();
        let n: usize = rows.iter().map(|h| h.n).sum();
        out.push(fold("month", if n == 0 { "No card spending yet".into() } else { format!("About {} from {}", money(rows.iter().map(|h| h.worth.as_ref().map(|w| w.best).unwrap_or(0.0)).sum()), plural(n as i64, "card spend")) }));
        let w = self.wallet_model();
        out.push(fold("wallet", if !w.cards.is_empty() { format!("Worth about {} in all", money(w.worth)) } else { format!("{} cashback this year", money(w.cash_total)) }));
        let x = &m.missed;
        out.push(if x.gap >= 1.0 { Fold { id: "missed", line: format!("{} more was possible", money(x.gap)), tone: "warn" } } else { fold("missed", "You used your best card every time".into()) });
        out.push(fold("next", match m.next.rows.iter().find(|r| r.net > 0.0) { Some(r) => format!("{}, about {} more a year", r.card.name(), money(r.net)), None => "Yours are already the best for your spending".into() }));
        let done = m.goals.iter().filter(|g| g.done >= g.target).count();
        let near = m.goals.iter().filter(|g| g.done < g.target).min_by(|a, b| (a.target - a.done).total_cmp(&(b.target - b.done)));
        out.push(fold("milestones", match near { Some(g) => format!("Closest: {} on {}, {} to go", g.what, g.short, money(g.target - g.done)), None if done > 0 => format!("All {} reached", done), None => String::new() }));
        out.push(fold("prefs", "What a point is worth, and where the rules come from".into()));
        out
    }
}
