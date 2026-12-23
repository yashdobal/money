//! Spending: the month as a ring of categories with its total in the middle, the month in three figures (a day, the
//! biggest, against the month before), the categories, where it went, and six months as bars.

use crate::kit::*;
use crate::state::*;
use dioxus::prelude::*;
use money_core::engine::{CatTotal, LimitRow, MonthBar, ABOUT_LIMITS};
use money_core::time;

/// The month Spending shows ("" = the latest).
pub static MONTH: GlobalSignal<String> = Signal::global(String::new);

#[component]
pub fn Spend() -> Element {
    let _ = VER();
    let months = eng(|e| e.months());
    let ym = if months.contains(&MONTH()) { MONTH() } else { months.first().cloned().unwrap_or_else(|| eng(|e| time::ym_of(e.now()))) };
    let s = eng(|e| e.spend_model(&ym));
    let name = time::ym_name(&ym).split(' ').next().unwrap_or("").to_string();
    let yr = eng(|e| time::year(e.now())).to_string();
    let prev = time::ym_name(&s.prev_ym).split(' ').next().unwrap_or("").to_string();
    let vs = s.vs.map(|v| format!("{}{}% vs {}{}", if v > 0.5 { "▲ " } else if v < -0.5 { "▼ " } else { "" }, money_core::fmt::round(v.abs()) as i64, prev,
        if s.is_cur { format!(" by the {}", time::ordinal(s.up_to)) } else { String::new() }));
    let vs_tone = s.vs.map(|v| if v > 0.5 { "warn" } else if v < -0.5 { "pos" } else { "" }).unwrap_or("");
    let opts: Vec<Opt> = months.iter().take(12).map(|k| opt(k, &if k.get(0..4) == Some(yr.as_str()) { ym_short(k) } else { format!("{} {}", ym_short(k), k.get(2..4).unwrap_or("")) })).collect();
    let big = s.biggest.clone();
    let max_cat = s.cats.first().map(|c| c.amt).unwrap_or(1.0);
    let ym2 = ym.clone();
    // the six months: the latest six, with the month you picked lit; only a month older than those moves the window
    // (tapping a bar used to slide every bar along under your finger)
    let (win, win_avg) = {
        let latest = months.first().cloned().unwrap_or_else(|| ym.clone());
        let base = if latest != ym { eng(|e| e.spend_model(&latest)) } else { s.clone() };
        if base.six.iter().any(|x| x.ym == ym) {
            (base.six.iter().cloned().map(|mut x| { x.cur = x.ym == ym; x }).collect::<Vec<_>>(), base.avg)
        } else { (s.six.clone(), s.avg) }
    };
    let wide = WIDE();
    let months_row = rsx! {
            div { class: "rise span months", style: "--i:0;margin-bottom:10px", Chips { scroll: !wide, small: true, value: ym.clone(), options: opts, onchange: move |k| *MONTH.write() = k } }
    };
    // the blocks stay put when the month changes (they used to be rebuilt and fade in from nothing): the figures roll to
    // the new month and the lists cross-fade
    // the ring with the month's total in it, then the month in three figures
    let (vs_pct, vs_up) = (s.vs.map(|v| money_core::fmt::round(v.abs()) as i64), s.vs.map(|v| v > 0.5).unwrap_or(false));
    let hero = rsx! {
            section { class: "ringbox rise", style: "--i:1",
                Donut { key: "{ym}", cats: s.cats.clone(), total: s.spend, label: time::ym_name(&ym).split(' ').next().unwrap_or("").to_string() }
            }
            section { class: "panel k-w stats3 rise", style: "--i:2",
                div { class: "s3-h", "Expense" }
                div { class: "s3",
                    div { class: "s3-c",
                        span { class: "s3-l", "Per day" }
                        b { class: "s3-v", {shown(&amt(s.per_day))} }
                        span { class: "s3-s", if s.is_cur { {format!("over {}", plural(s.up_to as i64, "day"))} } else { {format!("in {}", name)} } }
                    }
                    if let Some(b) = big.clone() {
                        button { class: "s3-c", onclick: move |_| *SHEET.write() = Some(format!("tx:{}", b.t.id)),
                            span { class: "s3-l", "Biggest" } b { class: "s3-v", {shown(&amt(b.t.amt))} } span { class: "s3-s", "{nice(&b.t.desc).0}" } }
                    } else {
                        div { class: "s3-c", span { class: "s3-l", "Biggest" } b { class: "s3-v", "—" } span { class: "s3-s", "nothing yet" } }
                    }
                    div { class: "s3-c",
                        span { class: "s3-l", "vs {money_core::fmt::take(&prev, 3)}" }
                        if let Some(p) = vs_pct {
                            span { class: if vs_up { "s3-pill up" } else { "s3-pill down" }, if vs_up { "↑ " } else { "↓ " } "{p}%" }
                        } else { b { class: "s3-v", "—" } }
                        span { class: "s3-s", if s.is_cur { {format!("by the {}", time::ordinal(s.up_to))} } else { "whole month" } }
                    }
                }
            }
    };
    let _ = (&vs, vs_tone);
    // limits are for the month you're in
    let limits: Vec<LimitRow> = if s.is_cur { eng(|e| e.limit_rows(&ym)) } else { vec![] };
    let cats = rsx! {
            if !s.cats.is_empty() {
                section { class: "panel k-tray rise cats", style: "--i:3",
                    div { class: "panel-head", h2 { "Categories" } div { class: "grow" } if s.is_cur { button { class: "btn b-link lim-b", onclick: move |_| *SHEET.write() = Some("limits".into()), if limits.is_empty() { "Set limits" } else { "Limits" } } } }
                    div { key: "{ym}", class: "rows swap",
                        for (k, c) in s.cats.iter().cloned().enumerate() {
                            button { key: "{c.name}", class: "row press", onclick: { let (n, m) = (c.name.clone(), ym2.clone()); move |_| show_activity(ActParams { cat: n.clone(), m: m.clone(), ..Default::default() }) },
                                CatIc { cat: c.name.clone() }
                                div { class: "r-main",
                                    div { class: "r-title one", "{c.name}" }
                                    { let l = limits.iter().find(|l| l.cat == c.name).cloned(); match l {
                                        // with a limit, the bar is how much of it is used
                                        Some(l) => { let hue = match l.tone() { "alert" => "var(--alert)".to_string(), "warn" => "var(--warn)".into(), _ => cat_hue(&c.name).to_string() }; rsx! {
                                            div { class: "bar", i { style: "width:{l.pct().min(100.0)}%;background:{hue};animation-delay:{200 + k * 36}ms" } }
                                            div { class: "r-detail lim {tone_class(l.tone())}", {masked(&l.words())} }
                                        } }
                                        None => rsx! { div { class: "bar", i { style: "width:{c.amt / max_cat * 100.0}%;background:{cat_hue(&c.name)};animation-delay:{200 + k * 36}ms" } } },
                                    } }
                                }
                                div { class: "r-right", div { class: "r-val", {shown(&amt(c.amt))} } div { class: "r-sub", "{money_core::fmt::round(c.pct) as i64}%" } }
                            }
                        }
                        if s.card_refunds >= 0.5 { Row { icon: rsx! { CatIc { cat: "Refunds" } }, title: "Refunds back to cards", detail: "taken off the total", value: amt(-s.card_refunds), tone: "pos" } }
                        if s.paybacks >= 0.5 { Row { icon: rsx! { CatIc { cat: "Paid back" } }, title: "Paid back by friends", detail: "taken off the total", value: amt(-s.paybacks), tone: "pos" } }
                    }
                }
            } else {
                Panel { title: "Categories", i: 3, Note { "Nothing spent in {name} yet." } }
            }
    };
    let payees = rsx! {
            if !s.payees.is_empty() {
                section { class: "panel k-tray rise", style: "--i:4",
                    div { class: "panel-head", h2 { "Where it went" } }
                    div { key: "{ym}", class: "rows swap",
                        for (k, p) in s.payees.iter().cloned().enumerate() {
                            Row { key: "{k}", icon: rsx! { CatIc { cat: p.cat.clone() } }, title: nice(&p.name).0, detail: format!("{} · {}", plural(p.n as i64, "payment"), p.cat), value: amt(p.amt),
                                onclick: { let (n, m) = (p.name.clone(), ym.clone()); move |_| show_activity(ActParams { q: n.clone(), m: m.clone(), ..Default::default() }) } }
                        }
                    }
                }
            }
    };
    let six = rsx! {
            Panel { title: "Six months", kind: "w", i: 5, right: win_avg.map(|a| rsx! { span { class: "avg", "average ", {shown(&amt(a))} } }),
                Trend { six: win, avg: win_avg }
            }
    };
    // a laptop: the month's total beside six months, then the categories beside where it went
    if wide {
        return rsx! {
            div { class: "page wide-spend",
                {months_row}
                div { class: "cols", div { class: "col c5", {hero} } div { class: "col c7", {six} {payees} } }
                {cats}
            }
        };
    }
    rsx! { div { class: "page", {months_row} {hero} {cats} {payees} {six} } }
}

/// The categories as a thick ring of rounded pieces with a gap between each, the total in the middle and each bigger
/// category's name floating beside its piece in a pill of its colour. The pieces pop in one after another, clockwise.
#[component]
fn Donut(cats: Vec<CatTotal>, total: f64, label: String) -> Element {
    use std::f64::consts::PI;
    // the box is 340 × 290; the ring sits in its middle
    let (w, h, cx, cy, r0, r1) = (360.0_f64, 300.0_f64, 180.0_f64, 150.0_f64, 64.0_f64, 96.0_f64);
    let pt = |r: f64, a: f64| (cx + r * a.sin(), cy - r * a.cos());
    let f = |p: (f64, f64)| format!("{:.2} {:.2}", p.0, p.1);
    // The ring shares out what the categories add up to. (The figure in the middle is after refunds and money paid
    // back, so it can be less; sharing that out instead ran the ring past a full turn, and the last pieces were drawn
    // over the first.) Six pieces at most: the smallest go together as "Other".
    let pieces: Vec<(String, f64)> = {
        let mut v: Vec<(String, f64)> = cats.iter().filter(|c| c.amt > 0.0).map(|c| (c.name.clone(), c.amt)).collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if v.len() > 6 {
            let rest: f64 = v[5..].iter().map(|x| x.1).sum();
            let other_in_rest = v[5..].iter().any(|x| x.0 == "Other");
            v.truncate(5);
            // into the "Other" category if it's among the five; otherwise a piece of its own
            match v.iter_mut().find(|x| x.0 == "Other") { Some(o) if !other_in_rest => o.1 += rest, _ => v.push(("Other".into(), rest)) }
            v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        }
        v
    };
    let n = pieces.len();
    let tot = pieces.iter().map(|p| p.1).sum::<f64>().max(1.0);
    let gap = if n > 1 { 5.0 / ((r0 + r1) / 2.0) } else { 0.0 };
    // every piece wide enough to see (8 px of colour between the gaps); the bigger ones give up the room, in proportion
    let min = if n > 1 { 8.0 / ((r0 + r1) / 2.0) + gap } else { 0.0 };
    let mut spans: Vec<f64> = pieces.iter().map(|p| p.1 / tot * 2.0 * PI).collect();
    for _ in 0..n {
        let small: Vec<bool> = spans.iter().map(|s| *s < min - 1e-9).collect();
        if !small.iter().any(|x| *x) { break; }
        let fixed = small.iter().filter(|x| **x).count() as f64 * min;
        let rest: f64 = pieces.iter().zip(&small).filter(|(_, s)| !**s).map(|(p, _)| p.1).sum();
        if rest <= 0.0 { break; }
        spans = pieces.iter().zip(&small).map(|(p, s)| if *s { min } else { p.1 / rest * (2.0 * PI - fixed) }).collect();
    }
    let mut a = 0.0_f64;
    let mut segs: Vec<(String, String, f64)> = vec![];
    let mut labels: Vec<(String, String, f64, f64, bool)> = vec![];
    for (c, span) in pieces.iter().zip(spans) {
        let c = CatTotal { name: c.0.clone(), amt: c.1, pct: 0.0 };
        let (a0, a1) = (a + gap / 2.0, a + span - gap / 2.0);
        let mid = a + span / 2.0;
        a += span;
        let hue = cat_hue(&c.name).to_string();
        if n == 1 {
            segs.push((hue.clone(), String::new(), mid));
        } else if a1 - a0 > 0.004 {
            let cr = (8.0_f64).min((r1 - r0) / 2.0).min((a1 - a0) * r0 / 2.0);
            let (dout, din) = (cr / r1, cr / r0);
            let large = if (a1 - a0 - 2.0 * dout) > PI { 1 } else { 0 };
            let d = format!("M{} Q{} {} A{r1} {r1} 0 {large} 1 {} Q{} {} L{} Q{} {} A{r0} {r0} 0 {large} 0 {} Q{} {} Z",
                f(pt(r1 - cr, a0)), f(pt(r1, a0)), f(pt(r1, a0 + dout)), f(pt(r1, a1 - dout)), f(pt(r1, a1)), f(pt(r1 - cr, a1)),
                f(pt(r0 + cr, a1)), f(pt(r0, a1)), f(pt(r0, a1 - din)), f(pt(r0, a0 + din)), f(pt(r0, a0)), f(pt(r0 + cr, a0)));
            segs.push((hue.clone(), d, mid));
        }
        // a name for the pieces big enough to point at (six at most)
        if c.amt / tot >= 0.04 && labels.len() < 6 {
            let (x, y) = pt(r1 + 14.0, mid);
            labels.push((short_cat(&c.name), hue, x, y, x >= cx));
        }
    }
    // each pill stays inside the box, and off the ring: one that would sit on it moves up (or down) clear of it
    for l in labels.iter_mut() {
        let est = l.0.chars().count() as f64 * 7.4 + 24.0;
        if l.4 { l.2 = l.2.min(w - 4.0 - est) } else { l.2 = l.2.max(4.0 + est) }
        let (left, right) = if l.4 { (l.2, l.2 + est) } else { (l.2 - est, l.2) };
        let dx = cx.clamp(left, right) - cx;
        let dy = cy.clamp(l.3 - 14.0, l.3 + 14.0) - cy;
        let clear = r1 + 6.0;
        if (dx * dx + dy * dy).sqrt() < clear {
            let lift = (clear * clear - dx * dx).max(0.0).sqrt() + 14.0;
            l.3 = if l.3 < cy { cy - lift } else { cy + lift };
        }
    }
    // keep the pills on each side apart (30 px), within the box
    for right in [true, false] {
        let mut side: Vec<usize> = (0..labels.len()).filter(|i| labels[*i].4 == right).collect();
        side.sort_by(|a, b| labels[*a].3.partial_cmp(&labels[*b].3).unwrap());
        let mut last = f64::NEG_INFINITY;
        for i in side.iter() { let y = labels[*i].3.max(last + 30.0).max(16.0); labels[*i].3 = y; last = y; }
        let mut next = f64::INFINITY;
        for i in side.iter().rev() { let y = labels[*i].3.min(next - 30.0).min(h - 16.0); labels[*i].3 = y; next = y; }
    }
    rsx! {
        div { class: "donut2",
            svg { view_box: "0 0 {w} {h}", width: "100%", height: "100%",
                if n == 0 { circle { cx: "{cx}", cy: "{cy}", r: "{(r0 + r1) / 2.0}", fill: "none", stroke: "var(--inset2)", stroke_width: "{r1 - r0}" } }
                for (k, (hue, d, _)) in segs.into_iter().enumerate() {
                    if d.is_empty() {
                        circle { key: "{k}", class: "dseg", style: "--k:{k}", cx: "{cx}", cy: "{cy}", r: "{(r0 + r1) / 2.0}", fill: "none", stroke: "{hue}", stroke_width: "{r1 - r0}" }
                    } else {
                        path { key: "{k}", class: "dseg", style: "--k:{k}", d: "{d}", fill: "{hue}" }
                    }
                }
            }
            div { class: "dn2-c", span { "{label}" } b { {shown(&amt(total))} } }
            for (k, (name, hue, x, y, right)) in labels.into_iter().enumerate() {
                span { key: "{name}", class: if right { "dlab r" } else { "dlab l" }, style: "--hue:{hue};left:{x / w * 100.0:.2}%;top:{y / h * 100.0:.2}%;--k:{k}", "{name}" }
            }
        }
    }
}

/// A category's name, short enough to float beside the ring.
fn short_cat(c: &str) -> String {
    match c { "Food & dining" => "Food", "Bills & subscriptions" => "Bills", "Transfers to people" => "Transfers", "Cash & transfers" => "Cash", "Moved to goals" => "Goals",
        "Planned payment" => "Planned", "Entertainment" => "Fun", c => c }.to_string()
}

/// Six months as bars that grow in turn, with the average as a dashed line; tap a month to see it.
#[component]
fn Trend(six: Vec<MonthBar>, avg: Option<f64>) -> Element {
    let max = six.iter().map(|x| x.amt).chain(std::iter::once(avg.unwrap_or(0.0))).chain(std::iter::once(1.0)).fold(0.0_f64, f64::max) * 1.18;
    let h = 150.0;
    let hidden = HIDDEN();
    rsx! {
        div { class: "trend",
            div { class: "tr-bars",
                for (i, x) in six.iter().cloned().enumerate() {
                    button { key: "{x.ym}", class: "tr-col", aria_label: "{time::ym_name(&x.ym)}", onclick: { let (ym, cur) = (x.ym.clone(), x.cur); move |_| { if cur { return; } haptic("tick"); *MONTH.write() = ym.clone() } },
                        div { class: "tr-box", style: "height:{(x.amt / max * h).max(2.0)}px",
                            i { class: if x.cur { "tr-bar cur" } else { "tr-bar" }, style: "animation-delay:{60 + i * 45}ms" }
                            span { class: if x.cur { "tr-v cur" } else { "tr-v" }, if x.amt == 0.0 { "—" } else if hidden { "••" } else { {compact(x.amt)} } }
                        }
                    }
                }
                if let Some(a) = avg { b { class: "tr-avg", style: "bottom:{a / max * h}px" } }
            }
            div { class: "tr-labels", for x in six.iter() { span { key: "{x.ym}", class: if x.cur { "cur" } else { "" }, "{ym_short(&x.ym)}" } } }
        }
    }
}

/// A monthly limit for each kind of spending: all in one list, saved together.
#[component]
pub fn LimitsSheet() -> Element {
    let list = use_hook(|| eng(|e| e.limit_choices()));
    let mut vals = use_signal({ let l = list.clone(); move || l.iter().map(|c| c.limit.map(|v| format!("{}", money_core::fmt::round(v) as i64)).unwrap_or_default()).collect::<Vec<String>>() });
    let mut err = use_signal(String::new);
    let names: Vec<String> = list.iter().map(|c| c.cat.clone()).collect();
    rsx! {
        h2 { class: "sheet-t", "Monthly limits" }
        Note { "{ABOUT_LIMITS}" }
        div { class: "rows plain lim-rows",
            for (k, c) in list.iter().enumerate() {
                div { key: "{c.cat}", class: "row",
                    CatIc { cat: c.cat.clone() }
                    div { class: "r-main", div { class: "r-title", "{c.cat}" } div { class: "r-detail", {masked(&c.words())} } }
                    span { class: "rupees", span { class: "t-soft", "₹" }
                        input { class: "amtf small", inputmode: "numeric", aria_label: "Limit for {c.cat}", placeholder: "none", value: "{vals.read()[k]}",
                            oninput: move |e| { vals.write()[k] = e.value().chars().filter(|c| c.is_ascii_digit()).take(8).collect(); err.set(String::new()); } }
                    }
                }
            }
        }
        if !err().is_empty() { Note { tone: "alert", "{err}" } }
        div { class: "actions",
            button { class: "btn b-solid big", onclick: move |_| {
                let all: Vec<(String, String)> = names.iter().cloned().zip(vals()).collect();
                let m = act(|e| e.set_limits(&all));
                if m.is_empty() { toast("Limits saved", "pos"); *SHEET.write() = None; } else { err.set(m); }
            }, "Save limits" }
        }
    }
}
