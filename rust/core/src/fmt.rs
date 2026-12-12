//! Numbers and text the way JavaScript does them in the app: Math.round, toLocaleString("en-IN") (1,23,456),
//! and string slices counted in characters.

/// JavaScript's Math.round: halves go up (Math.round(-2.5) is -2).
pub fn round(x: f64) -> f64 { (x + 0.5).floor() }

/// Indian digit grouping of a whole number: 1234567 → "12,34,567".
pub fn group_in(n: u64) -> String {
    let s = n.to_string();
    if s.len() <= 3 { return s; }
    let (head, tail) = s.split_at(s.len() - 3);
    let mut parts: Vec<String> = Vec::new();
    let hb = head.as_bytes();
    let mut i = hb.len();
    while i > 0 {
        let start = i.saturating_sub(2);
        parts.push(head[start..i].to_string());
        i = start;
    }
    parts.reverse();
    format!("{},{}", parts.join(","), tail)
}
/// toLocaleString("en-IN") of a number (at most 3 decimals, trailing zeros dropped).
pub fn locale_in(x: f64) -> String {
    let neg = x < 0.0;
    let a = (x.abs() * 1000.0).round() / 1000.0;
    let whole = a.trunc() as u64;
    let frac = ((a - a.trunc()) * 1000.0).round() as u64;
    let mut s = group_in(whole);
    if frac > 0 {
        let f = format!("{:03}", frac);
        s.push('.');
        s.push_str(f.trim_end_matches('0'));
    }
    if neg { format!("-{}", s) } else { s }
}
/// "₹1,23,456" (whole rupees); a minus sign for less than zero: "−₹500".
pub fn money(n: f64) -> String {
    format!("{}₹{}", if n < 0.0 { "−" } else { "" }, group_in(round(n.abs()) as u64))
}
/// "₹1,234.50".
pub fn money2(n: f64) -> String {
    let c = (n.abs() * 100.0).round() as u64;
    format!("{}₹{}.{:02}", if n < 0.0 { "-" } else { "" }, group_in(c / 100), c % 100)
}
/// s.slice(0, n) in characters.
pub fn take(s: &str, n: usize) -> String { s.chars().take(n).collect() }
pub fn plural(n: i64, word: &str) -> String { format!("{} {}{}", n, word, if n == 1 { "" } else { "s" }) }
/// "a, b and c".
pub fn and_list(a: &[String]) -> String {
    match a.len() {
        0 => String::new(),
        1 => a[0].clone(),
        n => format!("{} and {}", a[..n - 1].join(", "), a[n - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indian() {
        assert_eq!(group_in(999), "999");
        assert_eq!(group_in(1000), "1,000");
        assert_eq!(group_in(123456), "1,23,456");
        assert_eq!(group_in(12345678), "1,23,45,678");
        assert_eq!(money(-500.4), "−₹500");
        assert_eq!(money(2869.83), "₹2,870");
        assert_eq!(money2(2869.5), "₹2,869.50");
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(locale_in(1999.5), "1,999.5");
    }
}

/* ---------------- names ---------------- */
use regex::Regex;
use std::sync::OnceLock;

/// A payee as a title: "AMAZON WEB SERVICES (USD 24.85 at Rs 86.44)" → ("Amazon Web Services", "USD 24.85 at ₹86.44").
pub fn nice(desc: &str) -> (String, String) {
    static PRE: OnceLock<Regex> = OnceLock::new();
    static FX: OnceLock<Regex> = OnceLock::new();
    static CAPS: OnceLock<Regex> = OnceLock::new();
    let pre = PRE.get_or_init(|| Regex::new(r"(?i)^(NEFT|IMPS|RTGS)(\s+(CR|DR))?[\s\-/:]+").unwrap());
    let fx = FX.get_or_init(|| Regex::new(r"(?i)^(.*?)\s*\(([A-Z]{3})\s+([\d.,]+)\s+at\s+Rs\.?\s*([\d.,]+)\)\s*$").unwrap());
    let caps = CAPS.get_or_init(|| Regex::new(r"[A-Z]{3}").unwrap());
    let mut t = pre.replace(desc.trim(), "").to_string();
    let mut extra = String::new();
    if let Some(c) = fx.captures(&t.clone()) { extra = format!("{} {} at ₹{}", c[2].to_uppercase(), &c[3], &c[4]); t = c[1].to_string(); }
    if t.chars().count() > 4 && t == t.to_uppercase() && caps.is_match(&t) {
        let mut out = String::new(); let mut start = true;
        for ch in t.to_lowercase().chars() { if start && ch.is_ascii_lowercase() { out.extend(ch.to_uppercase()); } else { out.push(ch); } start = !ch.is_alphanumeric() && ch != '_'; }
        t = out;
    }
    // banks cut long names off mid-way: "LILAVATI HOSPITAL AND \\" reads "Lilavati Hospital"
    let t = tidy_end(&t);
    (if t.is_empty() { desc.to_string() } else { t }, extra)
}
/// The end of a cut-off name: stray \\ / - * , . : ; | and a dangling "and", "&", "of", "the", "for".
fn tidy_end(t: &str) -> String {
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let before = t.clone();
        t = t.trim_end_matches(|c: char| c.is_whitespace() || "\\/-*,:;|".contains(c)).to_string();
        for w in [" and", " &", " of", " the", " for"] {
            if t.len() > w.len() + 3 && t.to_lowercase().ends_with(w) { t.truncate(t.len() - w.len()); }
        }
        if t == before { break; }
    }
    t
}

/// A short amount for a chart: ₹950, ₹12k, ₹1.25L.
pub fn compact(n: f64) -> String {
    let v = n.abs(); let s = if n < 0.0 { "−" } else { "" };
    if v < 1000.0 { return format!("{}₹{}", s, round(v)); }
    if v < 1e5 { let k = v / 1000.0; return format!("{}₹{}k", s, if k < 10.0 { round(k * 10.0) / 10.0 } else { round(k) }); }
    let l = v / 1e5; format!("{}₹{}L", s, if l < 10.0 { round(l * 100.0) / 100.0 } else { round(l * 10.0) / 10.0 })
}
/// "Nov" for "2026-11".
pub fn ym_short(ym: &str) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    M[ym.get(5..7).and_then(|m| m.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12) - 1].to_string()
}
/// An exact amount, paise and all when there are any: "₹1,234.50", "₹980". sign "out" puts a − in front, "in" a +.
pub fn exact_s(n: f64, sign: &str) -> String {
    let v = n.abs();
    let c = (v * 100.0).round() as u64;
    let body = if c % 100 != 0 { format!("₹{}.{:02}", group_in(c / 100), c % 100) } else { format!("₹{}", group_in(round(v) as u64)) };
    let s = match sign { "out" if v >= 0.5 => "−", "in" if v >= 0.5 => "+", _ => "" };
    format!("{}{}", s, body)
}
