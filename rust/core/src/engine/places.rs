//! Places for Trips: the list in data/places.txt, a search over it, and what a flight between any two of them costs in
//! Air India points or KrisFlyer miles, or roughly in rupees.

use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub id: String, pub name: String, pub cc: String, pub area: String, pub lat: f64, pub lon: f64, pub ai: bool, pub sq: bool, also: Vec<String> }
impl Place {
    pub fn india(&self) -> bool { self.cc == "IN" }
    pub fn country(&self) -> &'static str { country_name(&self.cc) }
    /// "Kerala, India", "Japan".
    pub fn sub(&self) -> String { if self.area.is_empty() || self.area == self.name { self.country().into() } else { format!("{}, {}", self.area, self.country()) } }
}

pub fn country_name(cc: &str) -> &'static str {
    const N: &str = "IN India|LK Sri Lanka|MV Maldives|NP Nepal|BD Bangladesh|BT Bhutan|PK Pakistan|AF Afghanistan|AE UAE|QA Qatar|OM Oman|BH Bahrain|KW Kuwait|SA Saudi Arabia|JO Jordan|IL Israel|LB Lebanon|IQ Iraq|IR Iran|TR Turkey|AZ Azerbaijan|GE Georgia|AM Armenia|KZ Kazakhstan|UZ Uzbekistan|KG Kyrgyzstan|SG Singapore|TH Thailand|MY Malaysia|ID Indonesia|VN Vietnam|KH Cambodia|LA Laos|MM Myanmar|PH Philippines|BN Brunei|TL Timor-Leste|JP Japan|KR South Korea|CN China|HK Hong Kong|MO Macau|TW Taiwan|MN Mongolia|AU Australia|NZ New Zealand|FJ Fiji|PF French Polynesia|MU Mauritius|SC Seychelles|RE Reunion|ZA South Africa|KE Kenya|TZ Tanzania|RW Rwanda|UG Uganda|ET Ethiopia|ZW Zimbabwe|NA Namibia|MG Madagascar|NG Nigeria|GH Ghana|SN Senegal|EG Egypt|MA Morocco|TN Tunisia|DZ Algeria|GB UK|IE Ireland|FR France|NL Netherlands|BE Belgium|LU Luxembourg|DE Germany|CH Switzerland|AT Austria|IT Italy|ES Spain|PT Portugal|GR Greece|CZ Czechia|HU Hungary|PL Poland|SK Slovakia|SI Slovenia|HR Croatia|RS Serbia|BA Bosnia|AL Albania|ME Montenegro|RO Romania|BG Bulgaria|DK Denmark|SE Sweden|NO Norway|FI Finland|IS Iceland|EE Estonia|LV Latvia|LT Lithuania|MT Malta|CY Cyprus|RU Russia|UA Ukraine|US USA|CA Canada|MX Mexico|CU Cuba|BS Bahamas|JM Jamaica|DO Dominican Republic|CR Costa Rica|PA Panama|CO Colombia|EC Ecuador|PE Peru|BO Bolivia|CL Chile|AR Argentina|BR Brazil";
    N.split('|').find_map(|x| x.split_once(' ').filter(|(k, _)| *k == cc).map(|(_, n)| n)).unwrap_or("")
}

pub fn places() -> &'static [Place] {
    static P: OnceLock<Vec<Place>> = OnceLock::new();
    P.get_or_init(|| include_str!("../../data/places.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let f: Vec<&str> = l.split('|').collect();
        Place { id: format!("{}-{}", norm(f[0]).replace(' ', "-"), f[1].to_lowercase()), name: f[0].into(), cc: f[1].into(), area: f[2].into(),
            lat: f[3].parse().expect("lat"), lon: f[4].parse().expect("lon"), ai: f[5].contains('a'), sq: f[5].contains('s'),
            also: f[6].split(',').filter(|x| !x.is_empty()).map(norm).collect() }
    }).collect())
}
pub fn place(id: &str) -> Option<&'static Place> { places().iter().find(|p| p.id == id) }
/// The place a plan saved before places existed meant by its country.
pub fn place_of_country(id: &str) -> Option<&'static Place> {
    place(match id { "jp" => "tokyo-jp", "th" => "bangkok-th", "sg" => "singapore-sg", "vn" => "ho-chi-minh-city-vn", "id" => "bali-id", "ae" => "dubai-ae", "mv" => "male-mv", "lk" => "colombo-lk",
        "kr" => "seoul-kr", "gb" => "london-gb", "fr" => "paris-fr", "us" => "san-francisco-us", "au" => "sydney-au", _ => return None })
}

/// Lower case, letters and digits only, single spaces; the accents people type taken off.
fn norm(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c { 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c };
        if c == '\'' || c == '.' || c == '’' { continue; }
        if c.is_alphanumeric() { o.push(c); } else if !o.ends_with(' ') && !o.is_empty() { o.push(' '); }
    }
    o.trim_end().into()
}
/// One slip allowed (a letter wrong, missing, extra, or two swapped).
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len() > b.len() { return near2(&b, &a); }
    near2(&a, &b)
}
fn near2(s: &[char], l: &[char]) -> bool {
    if l.len() - s.len() > 1 { return false; }
    let i = s.iter().zip(l).take_while(|(x, y)| x == y).count();
    if i == s.len() { return true; }
    if s.len() == l.len() { s[i + 1..] == l[i + 1..] || (i + 1 < s.len() && s[i] == l[i + 1] && s[i + 1] == l[i] && s[i + 2..] == l[i + 2..]) } else { s[i..] == l[i + 1..] }
}
/// The places that fit what you typed, best first: by name, by another name, by state or country, then allowing one slip.
pub fn find_places(q: &str, max: usize) -> Vec<&'static Place> {
    let q = norm(q);
    if q.is_empty() { return vec![]; }
    let words = |s: &str| s.split(' ').any(|w| w.starts_with(&q));
    let mut hits: Vec<(u8, bool, usize, &'static Place)> = places().iter().enumerate().filter_map(|(i, p)| {
        let n = norm(&p.name);
        let r = if n == q { 0 } else if p.also.contains(&q) { 1 } else if n.starts_with(&q) { 2 } else if p.also.iter().any(|a| a.starts_with(&q)) { 3 }
            else if words(&n) || norm(&p.area).starts_with(&q) || norm(p.country()).starts_with(&q) { 4 } else if p.also.iter().any(|a| words(a)) { 5 }
            else if q.len() >= 4 && (near(&q, &n) || p.also.iter().any(|a| near(&q, a))) { 6 } else { return None };
        Some((r, !(p.ai || p.sq), i, p))
    }).collect();
    hits.sort_by_key(|h| (h.0, h.1, h.2));
    hits.into_iter().take(max).map(|h| h.3).collect()
}

/// Kilometres between two places, over the ground.
pub fn km(a: &Place, b: &Place) -> f64 {
    let r = std::f64::consts::PI / 180.0;
    let h = ((b.lat - a.lat) * r / 2.0).sin().powi(2) + (a.lat * r).cos() * (b.lat * r).cos() * ((b.lon - a.lon) * r / 2.0).sin().powi(2);
    12742.0 * h.sqrt().asin()
}
pub fn domestic(a: &Place, b: &Place) -> bool { a.cc == b.cc }

/// A round trip for one, in rupees: a rough figure by distance, to start from until you type the fare you see.
pub fn fare_guess(a: &Place, b: &Place, cabin: &str) -> f64 {
    let d = km(a, b); let j = cabin == "j";
    let one = if domestic(a, b) { (2500.0 + 2.6 * d) * if j { 3.0 } else { 1.0 } } else { (4500.0 + 3.7 * d) * if j { 3.3 } else { 1.0 } };
    (one * 2.0 / 500.0).round() * 500.0
}
/// Taxes and fees still paid in cash on a points ticket, both ways for one: a rough figure.
pub fn tax_guess(a: &Place, b: &Place) -> f64 { if a.india() && b.india() { 1200.0 } else { (fare_guess(a, b, "y") * 0.15 / 100.0).round() * 100.0 } }

/// One way for one person, between the airports the airline uses for the two places.
#[derive(Clone, Debug, PartialEq)]
pub struct Award { pub y: f64, pub j: Option<f64>,
    /// worked out from nearby prices rather than read for this route
    pub approx: bool, pub from: &'static Place, pub to: &'static Place, pub via: Option<&'static str> }
impl Award { pub fn of(&self, cabin: &str) -> Option<f64> { if cabin == "j" { self.j } else { Some(self.y) } } }

const REACH: f64 = 900.0;
fn closest(p: &'static Place, max: f64, ok: impl Fn(&Place) -> bool) -> Option<&'static Place> {
    if ok(p) { return Some(p); }
    places().iter().filter(|x| ok(x)).map(|x| (km(p, x), x)).filter(|(d, _)| *d <= max).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}

const EUROPE: [&str; 36] = ["GB", "IE", "FR", "NL", "BE", "LU", "DE", "CH", "AT", "IT", "ES", "PT", "GR", "CZ", "HU", "PL", "SK", "SI", "HR", "RS", "BA", "AL", "ME", "RO", "BG", "DK", "SE", "NO", "FI", "IS", "EE", "LV", "LT", "MT", "CY", "MK"];
/// The nearest place that fits, in the same country when there's one.
fn gateway(p: &'static Place, ok: impl Fn(&Place) -> bool) -> Option<&'static Place> { closest(p, 1200.0, |x| x.cc == p.cc && ok(x)).or_else(|| closest(p, REACH, ok)) }
/// Air India's price regions from India (one-way starting prices since 1 April 2026).
fn ai_region(p: &Place) -> Option<&'static str> {
    Some(match p.cc.as_str() {
        "IN" => "in", "LK" | "BD" | "NP" | "MV" => "sa", "AE" | "QA" | "SA" | "BH" | "KW" | "OM" | "MU" => "gulf",
        "VN" if p.lat > 18.0 => "ea", "SG" | "TH" | "ID" | "MY" | "PH" | "VN" => "sea", "JP" | "KR" | "HK" | "CN" => "ea",
        "US" | "AU" => "usau", "CA" => "ca", c if EUROPE.contains(&c) => "eu", _ => return None })
}
fn ai_price(region: &str) -> (f64, f64) {
    match region { "sa" => (10000.0, 40000.0), "gulf" | "sea" => (12000.0, 50000.0), "ea" => (30000.0, 90000.0), "eu" => (35000.0, 100000.0), "usau" => (40000.0, 130000.0), _ => (50000.0, 130000.0) }
}
/// Air India within India, one way in economy: (points, not a price we've read for this route).
fn ai_domestic(a: &Place, b: &Place) -> (f64, bool) {
    const READ: [(&str, &str, f64); 8] = [("Bengaluru", "Chennai", 1500.0), ("Delhi", "Chandigarh", 3000.0), ("Delhi", "Guwahati", 6000.0), ("Goa", "Hyderabad", 2500.0),
        ("Delhi", "Goa", 5000.0), ("Mumbai", "Rajkot", 3000.0), ("Delhi", "Srinagar", 7000.0), ("Mumbai", "Kochi", 5500.0)];
    if let Some(r) = READ.iter().find(|r| (r.0 == a.name && r.1 == b.name) || (r.1 == a.name && r.0 == b.name)) { return (r.2, false); }
    let d = km(a, b);
    (if d < 600.0 { 3000.0 } else if d < 1200.0 { 5500.0 } else { 6500.0 }, true)
}
/// The Indian cities its price for `to` is read from.
fn ai_starts(region: &str, to: &str) -> &'static [&'static str] {
    match (region, to) {
        ("sa", "Colombo" | "Dhaka") => &["Delhi", "Mumbai"],
        ("gulf", _) => &["Delhi", "Mumbai", "Kozhikode", "Kannur", "Lucknow", "Kochi"],
        ("sea", "Singapore") => &["Delhi", "Mumbai", "Chennai"], ("sea", "Bangkok") | ("ea", "Tokyo") | ("usau", "New York") | ("ca", "Toronto") => &["Delhi", "Mumbai"],
        ("eu", "London") => &["Delhi", "Mumbai", "Bengaluru", "Ahmedabad", "Amritsar"],
        _ => &["Delhi"],
    }
}
/// Air India points, for a trip with an end in India.
pub fn air_india(from: &'static Place, to: &'static Place) -> Option<Award> {
    if !from.india() && !to.india() { return None; }
    if from.india() && to.india() {
        let (a, b) = (closest(from, 400.0, |x| x.ai && x.india())?, closest(to, 400.0, |x| x.ai && x.india())?);
        // flying isn't worth it for a short way, or when the airport is as far as half the journey
        let d = km(from, to);
        if a.id == b.id || d < 200.0 || km(from, a).max(km(to, b)) > d / 2.0 { return None; }
        let (y, approx) = ai_domestic(a, b);
        return Some(Award { y, j: None, approx, from: a, to: b, via: None });
    }
    let (home, away) = if from.india() { (from, to) } else { (to, from) };
    let region = ai_region(away)?;
    let out = gateway(away, |x| x.ai && ai_region(x) == Some(region))?;
    let start = closest(home, 400.0, |x| x.ai && x.india())?;
    let (y, j) = ai_price(region);
    let starts = ai_starts(region, &out.name);
    // from a city its price isn't read from: the flight to Delhi on top
    let (hop, via) = if starts.contains(&start.name.as_str()) { (0.0, None) } else { (ai_domestic(start, place("delhi-in")?).0, Some("Delhi")) };
    let (f, t) = if from.india() { (start, out) } else { (out, start) };
    Some(Award { y: y + hop, j: Some(j + hop), approx: hop > 0.0, from: f, to: t, via })
}

/// KrisFlyer's zones (Singapore Airlines award chart, 1 November 2025).
fn kf_zone(p: &Place) -> Option<usize> {
    Some(match p.cc.as_str() {
        "SG" => 1, "MY" | "ID" | "BN" => 2, "PH" | "TH" | "VN" | "MM" | "KH" | "LA" => 3,
        "CN" if p.name == "Beijing" || p.name == "Shanghai" => 5, "CN" | "HK" | "TW" => 4, "IN" | "LK" | "MV" | "NP" | "BD" => 6, "JP" | "KR" => 7,
        "AU" if p.name == "Perth" || p.name == "Darwin" => 8, "AU" | "NZ" => 9, "AE" | "SA" | "QA" | "OM" | "BH" | "KW" | "TR" | "ZA" | "NA" | "ZW" => 10,
        "US" if p.lon < -100.0 => 12, "US" => 13, c if EUROPE.contains(&c) => 11, _ => return None })
}
/// One-way Saver awards in thousands of miles, zone by zone (0: not on the chart, or only on one non-stop flight).
pub const KF_Y: [[f64; 13]; 13] = [
    [0.0, 8.0, 13.0, 15.5, 20.5, 19.0, 25.5, 20.5, 29.0, 32.0, 44.0, 44.0, 46.0],
    [8.0, 8.5, 13.5, 16.0, 21.0, 20.0, 27.0, 21.5, 30.5, 33.5, 46.0, 46.0, 48.5],
    [13.0, 13.5, 0.0, 0.0, 0.0, 20.0, 27.0, 21.5, 30.5, 33.5, 46.0, 46.0, 48.5],
    [15.5, 16.0, 0.0, 0.0, 0.0, 25.0, 0.0, 21.5, 30.0, 46.5, 51.5, 0.0, 57.0],
    [20.5, 21.0, 0.0, 0.0, 0.0, 36.0, 0.0, 32.0, 40.0, 46.5, 51.0, 0.0, 0.0],
    [19.0, 20.0, 20.0, 25.0, 36.0, 0.0, 42.0, 32.0, 42.0, 0.0, 0.0, 55.0, 65.5],
    [25.5, 27.0, 27.0, 0.0, 0.0, 42.0, 0.0, 37.0, 44.5, 58.5, 55.0, 0.0, 0.0],
    [20.5, 21.5, 21.5, 21.5, 32.0, 32.0, 37.0, 0.0, 0.0, 46.5, 52.5, 61.0, 66.5],
    [29.0, 30.5, 30.5, 30.0, 40.0, 42.0, 44.5, 0.0, 0.0, 62.5, 63.0, 0.0, 71.5],
    [32.0, 33.5, 33.5, 46.5, 46.5, 0.0, 58.5, 46.5, 62.5, 0.0, 0.0, 69.0, 0.0],
    [44.0, 46.0, 46.0, 51.5, 51.0, 0.0, 55.0, 52.5, 63.0, 0.0, 0.0, 0.0, 0.0],
    [44.0, 46.0, 46.0, 0.0, 0.0, 55.0, 0.0, 61.0, 0.0, 69.0, 0.0, 0.0, 0.0],
    [46.0, 48.5, 48.5, 57.0, 0.0, 65.5, 0.0, 66.5, 71.5, 0.0, 0.0, 0.0, 0.0]];
pub const KF_J: [[f64; 13]; 13] = [
    [0.0, 22.0, 25.0, 35.5, 45.0, 45.0, 54.5, 42.5, 72.0, 68.0, 108.5, 112.5, 117.0],
    [22.0, 23.0, 26.5, 36.5, 46.5, 47.5, 57.0, 44.5, 75.5, 70.5, 114.0, 117.5, 122.5],
    [25.0, 26.5, 0.0, 0.0, 0.0, 47.5, 57.0, 44.5, 75.5, 70.5, 114.0, 117.5, 122.5],
    [35.5, 36.5, 0.0, 0.0, 0.0, 62.0, 0.0, 44.5, 77.0, 100.0, 128.0, 0.0, 134.0],
    [45.0, 46.5, 0.0, 0.0, 0.0, 78.5, 0.0, 68.0, 100.0, 102.0, 123.0, 0.0, 0.0],
    [45.0, 47.5, 47.5, 62.0, 78.5, 0.0, 88.0, 75.0, 100.0, 0.0, 0.0, 133.0, 147.5],
    [54.5, 57.0, 57.0, 0.0, 0.0, 88.0, 0.0, 79.0, 108.5, 112.5, 135.0, 0.0, 0.0],
    [42.5, 44.5, 44.5, 44.5, 68.0, 75.0, 79.0, 0.0, 0.0, 102.0, 131.5, 137.5, 150.0],
    [72.0, 75.5, 75.5, 77.0, 100.0, 100.0, 108.5, 0.0, 0.0, 124.0, 141.0, 0.0, 157.0],
    [68.0, 70.5, 70.5, 100.0, 102.0, 0.0, 112.5, 102.0, 124.0, 0.0, 0.0, 162.5, 0.0],
    [108.5, 114.0, 114.0, 128.0, 123.0, 0.0, 135.0, 131.5, 141.0, 0.0, 0.0, 0.0, 0.0],
    [112.5, 117.5, 117.5, 0.0, 0.0, 133.0, 0.0, 137.5, 0.0, 162.5, 0.0, 0.0, 0.0],
    [117.0, 122.5, 122.5, 134.0, 0.0, 147.5, 0.0, 150.0, 157.0, 0.0, 0.0, 0.0, 0.0]];
/// KrisFlyer miles between any two zones on Singapore Airlines' chart.
pub fn krisflyer(from: &'static Place, to: &'static Place) -> Option<Award> {
    let (a, b) = (kf_zone(from)?, kf_zone(to)?);
    let y = KF_Y[a - 1][b - 1]; let j = KF_J[a - 1][b - 1];
    if y == 0.0 || domestic(from, to) { return None; }
    let near = |p: &'static Place, z: usize| gateway(p, |x| x.sq && kf_zone(x) == Some(z));
    let (f, t) = (near(from, a)?, near(to, b)?);
    Some(Award { y: y * 1000.0, j: Some(j * 1000.0), approx: false, from: f, to: t, via: if a == 1 || b == 1 { None } else { Some("Singapore") } })
}
pub fn award(prog: &str, from: &'static Place, to: &'static Place) -> Option<Award> { match prog { "ai" => air_india(from, to), "kf" => krisflyer(from, to), _ => None } }

/// A room for a night in US dollars (budget, mid-range, comfortable) where no page was read for the country: a rough guess.
pub fn room_guess(p: &Place) -> [f64; 3] {
    match p.cc.as_str() {
        "IN" | "NP" | "BD" | "BT" | "PK" => [16.0, 42.0, 120.0],
        "KH" | "LA" | "MM" | "PH" | "MY" | "BN" | "TL" | "UZ" | "KG" | "KZ" | "GE" | "AM" | "AZ" | "EG" | "TN" | "DZ" | "BO" => [18.0, 45.0, 120.0],
        "QA" | "SA" | "OM" | "BH" | "KW" | "JO" | "TR" => [38.0, 75.0, 180.0],
        "HK" | "MO" | "TW" | "CN" | "MN" => [35.0, 85.0, 200.0],
        "CA" | "NZ" => [80.0, 150.0, 330.0], "CH" | "IS" | "NO" | "IE" | "DK" => [90.0, 170.0, 350.0], "SC" | "PF" | "BS" => [90.0, 180.0, 450.0],
        c if EUROPE.contains(&c) => [50.0, 105.0, 230.0], _ => [35.0, 80.0, 180.0],
    }
}
