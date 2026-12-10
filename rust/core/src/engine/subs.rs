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
}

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
                    next_in: days(today, next), charges: g.iter().rev().map(|x| (x.t.ts, x.t.amt)).collect(), auto });
            }
        }
        out.sort_by(|a, b| a.next.cmp(&b.next).then(a.name.cmp(&b.name)));
        let (hid, list): (Vec<Sub>, Vec<Sub>) = out.into_iter().partition(|s| hidden.contains(&s.key));
        let monthly = list.iter().map(|s| s.monthly).sum::<f64>();
        Subs { monthly, yearly: monthly * 12.0, list, hidden: hid }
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
