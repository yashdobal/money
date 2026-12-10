//! Subscriptions: charges that come back on a schedule — the same payee, about the same amount, every month (or every
//! 28 days, 3 months, 6 months, a year). Worked out from the transactions, nothing to set up: a payee's charges are
//! put in groups of about the same amount (so a ₹129 plan and a one-off ₹50 purchase at the same shop stay apart),
//! and a group whose charges are evenly spaced is a subscription. One that hasn't charged for well over its period has
//! stopped and isn't listed. You can hide one that isn't a subscription (overrides "subsHidden": its key).
use super::*;
use crate::time::{add_days, days, on_day, parts, sod};

/// One subscription, as Plan shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sub {
    /// Stays the same when the price changes: the payee, and how often.
    pub key: String,
    /// The payee, as the latest charge reads.
    pub name: String,
    pub cat: String,
    /// The latest charge.
    pub amt: f64,
    /// The price before, when it changed (by more than 3%: a dollar charge drifting with the rate isn't a new price), and
    /// the first charge at the new price.
    pub was: Option<f64>,
    pub since: Option<Ms>,
    /// How often, in words ("month", "28 days", "3 months", "6 months", "year"), and in days (a month counts 30).
    pub every: &'static str,
    pub period: i32,
    /// What it comes to a month.
    pub monthly: f64,
    /// Where it's paid from: the card's account (card: its key) or the bank.
    pub on: String,
    pub card: Option<String>,
    pub last: Ms,
    /// The next charge, if it keeps the pattern; next_in: days from today (below 0: late).
    pub next: Ms,
    pub next_in: i32,
    /// Every charge, newest first.
    pub charges: Vec<(Ms, f64)>,
    /// Charged by an auto-debit (an e-mandate or UPI AutoPay).
    pub auto: bool,
    /// Added by you (overrides "subsMine"); its key is "mine|<id>".
    pub mine: bool,
}

/// How often a subscription charges, as the form offers it: (words, days).
pub const SUB_EVERY: [(&str, i32); 5] = [("month", 30), ("28 days", 28), ("3 months", 91), ("6 months", 182), ("year", 365)];
fn months_of(every: &str) -> Option<i32> { match every { "month" => Some(1), "3 months" => Some(3), "6 months" => Some(6), "year" => Some(12), _ => None } }
/// A schedule's k-th charge from its first: the same day of the month (or the month's last day), or every 28 days.
fn nth_charge(first: Ms, every: &str, period: i32, k: i32) -> Ms {
    match months_of(every) { Some(m) => { let p = parts(first); on_day(p.y, p.m + m * k, p.d) } None => add_days(first, period * k) }
}

/// A subscription you added: its name, what it charges, how often, a day it charges and where it's paid from.
#[derive(Clone, Debug, PartialEq)]
pub struct MySub { pub id: String, pub name: String, pub amt: f64, pub every: String, pub first: Ms, pub on: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subs {
    pub list: Vec<Sub>,
    /// The ones you said aren't subscriptions.
    pub hidden: Vec<Sub>,
    /// The listed ones, a month and a year.
    pub monthly: f64,
    pub yearly: f64,
}

/// The payee a subscription is filed under: the first word of the payee that says who it is ("netflix" for
/// "Netflix.com (USD 15.49 at Rs 86.45)" and "NETFLIX ENTERTAINMENT SERVICES"), two words for the big names that sell many
/// things ("google play", "google one", "amazon prime").
pub fn sub_payee(desc: &str) -> String {
    let l = desc.to_lowercase();
    let l = l.split(" · ").next().unwrap_or("");
    let mut s = String::new();
    let mut depth = 0;
    for ch in l.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            _ if depth > 0 => {}
            c if c.is_alphabetic() => s.push(c),
            _ => s.push(' '),
        }
    }
    const SKIP: [&str; 28] = ["upi", "autopay", "auto", "debit", "mandate", "emandate", "si", "ach", "nach", "recurring", "payment", "pvt", "ltd",
        "private", "limited", "india", "in", "www", "com", "the", "to", "by", "razorpay", "payu", "billdesk", "cashfree", "pg", "bill"];
    const BIG: [&str; 14] = ["google", "amazon", "apple", "microsoft", "tata", "jio", "reliance", "bharti", "airtel", "hdfc", "icici", "sbi", "axis", "adobe"];
    let w: Vec<&str> = s.split_whitespace().filter(|w| w.len() > 1 && !SKIP.contains(w)).collect();
    match w.as_slice() {
        [] => String::new(),
        [a, b, ..] if BIG.contains(a) => format!("{} {}", a, b),
        [a, ..] => a.to_string(),
    }
}

/// An auto-debit's own words in a payee: an e-mandate, UPI AutoPay, a standing instruction.
fn auto_words(desc: &str) -> bool {
    let l = desc.to_lowercase();
    ["(auto-debit)", "mandate", "autopay", "auto pay", "standing instruction", "recurring", " nach", " ach "].iter().any(|w| l.contains(w))
}

/// How often a run of gaps (in days) repeats, if it does: (words, days, a month counts 30).
fn cadence(gaps: &[i32]) -> Option<(&'static str, i32)> {
    if gaps.is_empty() { return None; }
    let mut g = gaps.to_vec();
    g.sort();
    let med = g[g.len() / 2];
    let (lo, hi) = (g[0], g[g.len() - 1]);
    // each gap one period, or two (a charge whose alert never came)
    let fits = |a: i32, b: i32| gaps.iter().all(|&x| (a..=b).contains(&x) || (2 * a..=2 * b).contains(&x)) && gaps.iter().any(|&x| (a..=b).contains(&x));
    if (27..=29).contains(&med) && hi - lo <= 2 && hi <= 30 { return Some(("28 days", 28)); }
    if (27..=34).contains(&med) && fits(26, 35) { return Some(("month", 30)); }
    if (84..=98).contains(&med) && fits(82, 99) { return Some(("3 months", 91)); }
    if (175..=190).contains(&med) && fits(170, 192) { return Some(("6 months", 182)); }
    if (350..=380).contains(&med) && fits(345, 385) { return Some(("year", 365)); }
    None
}

impl Engine {
    pub fn subs_model(&self) -> Subs {
        let today = self.today();
        let hidden: HashSet<String> = self.overrides.get("subsHidden").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        const NOT: [&str; 7] = ["Transfers to people", "Investments", "Cash & transfers", "Money in", "Refunds", "Card payment", "Income"];
        let emi = Regex::new(r"(?i)\bEMI\b").unwrap();
        // the charges, by payee
        let mut by: BTreeMap<String, Vec<Row>> = BTreeMap::new();
        for x in self.tx_for(None, false) {
            let t = &x.t;
            if !t.out() || !t.counted || x.is_pay || x.own || x.for_other || x.planned.is_some() || x.refunded.is_some() { continue; }
            if NOT.contains(&t.cat.as_str()) || emi.is_match(&t.desc) || t.ts > self.now() { continue; }
            let k = sub_payee(&t.desc);
            if k.is_empty() { continue; }
            by.entry(k).or_default().push(x);
        }
        let mut out: Vec<Sub> = vec![];
        let mut keys: HashSet<String> = HashSet::new();
        for (payee, mut rows) in by {
            // groups of about the same amount (within 20% of the group's smallest)
            rows.sort_by(|a, b| a.t.amt.partial_cmp(&b.t.amt).unwrap_or(std::cmp::Ordering::Equal));
            let mut groups: Vec<Vec<Row>> = vec![];
            for x in rows {
                match groups.last_mut() { Some(g) if x.t.amt <= g[0].t.amt * 1.2 + 1.0 => g.push(x), _ => groups.push(vec![x]) }
            }
            for mut g in groups {
                g.sort_by_key(|x| x.t.ts);
                // one a day (a charge and its copy)
                g.dedup_by(|b, a| sod(a.t.ts) == sod(b.t.ts));
                if g.len() < 2 { continue; }
                let gaps: Vec<i32> = g.windows(2).map(|w| days(w[0].t.ts, w[1].t.ts)).collect();
                let Some((every, period)) = cadence(&gaps) else { continue };
                let last = g.last().unwrap();
                let auto = g.iter().any(|x| auto_words(&x.t.desc));
                let billish = g.iter().any(|x| x.t.cat == "Bills & subscriptions");
                let amts: Vec<f64> = g.iter().map(|x| x.t.amt).collect();
                let steady = amts.iter().all(|a| (a - last.t.amt).abs() <= 0.02 * last.t.amt + 1.0);
                // evenly spaced charges can be chance: it takes a bill, an auto-debit or the very same amount each time, and a
                // monthly one with only two charges has to be a bill or an auto-debit
                if !(billish || auto || steady) { continue; }
                if period <= 30 && g.len() < 3 && !(billish || auto) { continue; }
                // stopped: nothing for well over a period
                let since = days(last.t.ts, today);
                if since > period + (period / 4).max(10) { continue; }
                let p = parts(last.t.ts);
                let next = if every == "month" { on_day(p.y, p.m + 1, p.d) } else if every == "3 months" { on_day(p.y, p.m + 3, p.d) }
                    else if every == "6 months" { on_day(p.y, p.m + 6, p.d) } else if every == "year" { on_day(p.y + 1, p.m, p.d) } else { add_days(sod(last.t.ts), period) };
                let amt = last.t.amt;
                let newest: Vec<&Row> = g.iter().rev().collect();
                let j = newest.iter().position(|x| (x.t.amt - amt).abs() > 0.03 * amt);
                let (was, since) = match j { Some(j) => (Some(newest[j].t.amt), Some(newest[j - 1].t.ts)), None => (None, None) };
                let monthly = match every { "28 days" => amt * 365.0 / 28.0 / 12.0, "3 months" => amt / 3.0, "6 months" => amt / 6.0, "year" => amt / 12.0, _ => amt };
                let on = match &last.card { Some(c) => self.card_short(c), None => self.bank_of(&last.t.account).map(|b| b.name.clone()).unwrap_or_else(|| last.t.account.clone()) };
                let mut key = format!("{}|{}", payee, every);
                let mut n = 2;
                while keys.contains(&key) { key = format!("{}|{}|{}", payee, every, n); n += 1; }
                keys.insert(key.clone());
                // "Netflix.com (USD 15.49 at Rs 86.45)" → "Netflix.com"
                let name = Regex::new(r"\s*\([^)]*\)").unwrap().replace_all(&last.t.desc, "").trim().to_string();
                out.push(Sub { key, name, cat: last.t.cat.clone(), amt, was, since, every, period, monthly, on, card: last.card.clone(), last: last.t.ts, next,
                    next_in: days(today, next), charges: g.iter().rev().map(|x| (x.t.ts, x.t.amt)).collect(), auto, mine: false });
            }
        }
        // the ones you added: on their own schedule, with the charges that look like them; one found from the pattern
        // for the same payee gives way to yours
        let mine = self.my_subs();
        if !mine.is_empty() {
            let theirs: HashSet<String> = mine.iter().map(|m| sub_payee(&m.name)).filter(|k| !k.is_empty()).collect();
            out.retain(|x| !theirs.contains(x.key.split('|').next().unwrap_or("")));
            let rows: Vec<Row> = self.tx_for(None, false).into_iter().filter(|x| x.t.out() && x.t.ts <= self.now() && !x.is_pay && !x.own).collect();
            for m in mine {
                let k = sub_payee(&m.name);
                let mut charges: Vec<(Ms, f64)> = if k.is_empty() { vec![] } else {
                    rows.iter().filter(|x| sub_payee(&x.t.desc) == k && (x.t.amt - m.amt).abs() <= 0.25 * m.amt + 1.0).map(|x| (x.t.ts, x.t.amt)).collect()
                };
                charges.sort_by(|a, b| b.0.cmp(&a.0));
                charges.dedup_by(|b, a| sod(a.0) == sod(b.0));
                let period = SUB_EVERY.iter().find(|e| e.0 == m.every).map(|e| e.1).unwrap_or(30);
                let every = SUB_EVERY.iter().find(|e| e.0 == m.every).map(|e| e.0).unwrap_or("month");
                // the next charge on the schedule from today on
                let mut kk = 0;
                let mut next = nth_charge(m.first, every, period, 0);
                while next < today && kk < 2000 { kk += 1; next = nth_charge(m.first, every, period, kk); }
                let monthly = match every { "28 days" => m.amt * 365.0 / 28.0 / 12.0, "3 months" => m.amt / 3.0, "6 months" => m.amt / 6.0, "year" => m.amt / 12.0, _ => m.amt };
                let (on, card) = match m.on.as_str() {
                    "" | "other" => ("Other".to_string(), None),
                    "bank" => (if self.banks.len() == 1 { self.banks[0].name.clone() } else { "Bank".into() }, None),
                    g if self.groups.contains_key(g) => (self.card_short(g), Some(g.to_string())),
                    o => (o.to_string(), None),
                };
                out.push(Sub { key: format!("mine|{}", m.id), name: m.name.clone(), cat: "Bills & subscriptions".into(), amt: m.amt, was: None, since: None, every, period, monthly,
                    on, card, last: charges.first().map(|c| c.0).unwrap_or(0), next, next_in: days(today, next), charges, auto: false, mine: true });
            }
        }
        out.sort_by(|a, b| a.next.cmp(&b.next).then(a.name.cmp(&b.name)));
        let (hid, list): (Vec<Sub>, Vec<Sub>) = out.into_iter().partition(|s| hidden.contains(&s.key));
        let monthly = list.iter().map(|s| s.monthly).sum::<f64>();
        Subs { monthly, yearly: monthly * 12.0, list, hidden: hid }
    }

    /// The subscriptions you added (overrides "subsMine").
    pub fn my_subs(&self) -> Vec<MySub> {
        self.overrides.get("subsMine").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| Some(MySub {
            id: v.get("id")?.as_str()?.to_string(), name: v.get("name")?.as_str()?.to_string(), amt: v.get("amt")?.as_f64()?,
            every: v.get("every").and_then(|x| x.as_str()).unwrap_or("month").to_string(),
            first: v.get("first").and_then(|x| x.as_str()).and_then(time::parse_iso)?, on: v.get("on").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        })).collect()).unwrap_or_default()
    }
    /// Add a subscription by hand (id None) or change one; "" when it's saved, otherwise what to fix.
    /// on: a card's key, "bank" or "other".
    pub fn save_sub(&mut self, id: Option<&str>, name: &str, amt: &str, every: &str, first: &str, on: &str) -> String {
        let name = name.trim();
        if name.is_empty() { return "Give it a name, like Netflix.".into(); }
        let amt = parse_float(amt);
        if !(amt > 0.0) || amt > 1e7 { return "Enter what it charges, like 649.".into(); }
        if !SUB_EVERY.iter().any(|e| e.0 == every) { return "Pick how often it charges.".into(); }
        if !time::is_iso(first) { return "Pick the date it charges next.".into(); }
        let mut list: Vec<Value> = self.overrides.get("subsMine").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let id = match id { Some(i) => i.to_string(), None => { let now = self.now(); super::act::fresh_id("s", now, &list) } };
        let row = serde_json::json!({ "id": id, "name": name, "amt": jnum(amt), "every": every, "first": first, "on": on });
        match list.iter().position(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) { Some(i) => list[i] = row, None => list.push(row) }
        self.overrides.insert("subsMine".into(), Value::Array(list));
        self.changed();
        String::new()
    }
    pub fn del_sub(&mut self, id: &str) {
        let mut list: Vec<Value> = self.overrides.get("subsMine").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        list.retain(|x| x.get("id").and_then(|v| v.as_str()) != Some(id));
        if list.is_empty() { self.overrides.remove("subsMine"); } else { self.overrides.insert("subsMine".into(), Value::Array(list)); }
        self.changed();
    }
    /// Hide a subscription that isn't one, or show it again.
    pub fn hide_sub(&mut self, key: &str, hide: bool) {
        let mut keys: Vec<Value> = self.overrides.get("subsHidden").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        keys.retain(|k| k.as_str() != Some(key));
        if hide { keys.push(Value::from(key)); }
        if keys.is_empty() { self.overrides.remove("subsHidden"); } else { self.overrides.insert("subsHidden".into(), Value::Array(keys)); }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payees() {
        assert_eq!(sub_payee("Netflix.com (USD 15.49 at Rs 86.45)"), "netflix");
        assert_eq!(sub_payee("NETFLIX ENTERTAINMENT SERVICES"), "netflix");
        assert_eq!(sub_payee("Google Play"), "google play");
        assert_eq!(sub_payee("GOOGLE ONE"), "google one");
        assert_eq!(sub_payee("Spotify India UPI AutoPay"), "spotify");
        assert_eq!(sub_payee("VOICEBOX.IO (auto-debit)"), "voicebox");
        assert_eq!(sub_payee("123 / 456"), "");
    }
    #[test]
    fn cadences() {
        assert_eq!(cadence(&[31, 30, 31, 30]), Some(("month", 30)));
        assert_eq!(cadence(&[28, 28, 28]), Some(("28 days", 28)));
        assert_eq!(cadence(&[31, 61, 30]), Some(("month", 30)), "a missed alert");
        assert_eq!(cadence(&[92]), Some(("3 months", 91)));
        assert_eq!(cadence(&[365]), Some(("year", 365)));
        assert_eq!(cadence(&[3, 12, 30]), None);
        assert_eq!(cadence(&[61, 62]), None, "every two months isn't a month");
    }
}
