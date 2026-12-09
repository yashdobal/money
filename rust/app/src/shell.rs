//! The frame around the screens: the title (tap it for the list of pages) and the line under it ("Emails checked just
//! now"), the eye and refresh in one glass capsule and Settings beside it, the three floating glass buttons at the foot
//! (Cards, Today, the list of pages with Add a payment), the sideways page push, and sheets.
//! On a laptop (WIDE): a sidebar with the pages, Safe to spend and the sync line; a header with the page's actions
//! (Add payment among them); sheets open as a panel on the right.

use crate::kit::*;
use crate::sheets::SheetBody;
use crate::state::*;
use crate::today::Today;
use dioxus::prelude::*;

pub const TABS: [(&str, &str); 7] = [("Today", "today"), ("Plan", "plan"), ("Cards", "cards"), ("Spending", "spend"), ("Activity", "activity"), ("Trips", "trips"), ("Rewards", "rewards")];

#[component]
pub fn Shell() -> Element {
    let tab = TAB();
    let mut prev = use_signal(|| 0usize);
    let mut shown_tab = use_signal(|| 0usize);
    // which way the page and the pill move: towards the tab you picked
    let dir = if tab >= prev() { "r" } else { "l" };
    use_effect(move || { let t = TAB(); if t != shown_tab() { prev.set(shown_tab()); shown_tab.set(t); } });
    let title = if tab == 7 { "Settings" } else { TABS[tab].0 };
    // the "… min ago" under the title stays true as time passes
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move { loop { gloo_timers::future::TimeoutFuture::new(30_000).await; tick += 1; } });
    let _ = tick();
    let mut feed = FEED();
    if feed.tone == "ok" && !*DEMO.read() { if let Some(t) = CHECKED_AT() { feed.text = format!("Emails checked {}", eng(|e| e.ago(t))); } }
    // a screen's blocks rise in on its first visit only; coming back, it's simply there
    let seen = VISITED.read().contains(&tab);
    use_effect(move || { let t = TAB(); if !VISITED.peek().contains(&t) { VISITED.write().insert(t); } });
    let busy = BUSY();
    let hidden = HIDDEN();
    let wide = WIDE();
    let screen = rsx! {
        main { key: "{tab}", class: if seen { "screen push-{dir} seen" } else { "screen push-{dir}" },
            match tab { 0 => rsx! { Today {} }, 1 => rsx! { crate::plan::Plan {} }, 2 => rsx! { crate::cards::Cards {} }, 3 => rsx! { crate::spend::Spend {} }, 4 => rsx! { crate::activity::Activity {} }, 5 => rsx! { crate::trips::Trips {} }, 6 => rsx! { crate::rewards::Rewards {} }, 7 => rsx! { crate::settings::Settings {} }, t => rsx! { Soon { name: TABS[t].0.to_string() } } }
        }
    };
    if wide {
        let today = eng(|e| e.today());
        return rsx! {
            div { class: "app wide",
                Dock { tab, from: prev(), feed: feed.clone() }
                div { class: "main",
                    header { class: "top",
                        div { class: "top-l",
                            h1 { key: "{tab}", class: "title", "{title}" }
                            div { class: "top-sub", "{money_core::time::fmt_long(today)}" }
                        }
                        div { class: "top-r",
                            button { class: "round", title: if hidden { "Show amounts" } else { "Hide amounts" }, aria_label: if hidden { "Show amounts" } else { "Hide amounts" }, onclick: move |_| set_hidden(!hidden),
                                Icon { name: if hidden { "eyeOff".to_string() } else { "eye".to_string() }, size: 20.0 } }
                            button { class: if busy { "round spin" } else { "round" }, title: "Read new emails", aria_label: "Refresh", onclick: move |_| { dioxus::core::spawn_forever(async { refresh().await; }); },
                                Icon { name: "refresh".to_string(), size: 20.0 } }
                            button { class: "btn b-solid add-top", title: "Add a payment (N)", aria_label: "Add a payment", onclick: move |_| *SHEET.write() = Some("add".into()),
                                Icon { name: "plus".to_string(), size: 18.0, sw: 2.2 } span { "Add payment" } kbd { "N" } }
                        }
                    }
                    {screen}
                }
                SheetHost {}
                ToastHost {}
            }
        };
    }
    let menu = MENU();
    rsx! {
        div { class: if menu { "app menu-open" } else { "app" },
            header { class: "top",
                div { class: "top-l",
                    // the page's name opens the list of pages, as the grid button does
                    button { class: "title-btn", aria_label: "Pages", aria_expanded: "{menu}", onclick: move |_| toggle_menu(),
                        h1 { key: "{tab}", class: "title push-{dir}", "{title}" }
                        span { class: if menu { "title-chev up" } else { "title-chev" }, Icon { name: "down".to_string(), size: 22.0, sw: 2.6 } }
                    }
                    div { class: "feed f-{feed.tone}", i {} span { "{feed.text}" } }
                }
                div { class: "top-r",
                    div { class: "glass-grp",
                        button { class: "gb", aria_label: if hidden { "Show amounts" } else { "Hide amounts" }, onclick: move |_| { haptic("tick"); set_hidden(!hidden) },
                            Icon { name: if hidden { "eyeOff".to_string() } else { "eye".to_string() }, size: 21.0 } }
                        button { class: if busy { "gb spin" } else { "gb" }, aria_label: "Refresh", onclick: move |_| { if !busy { haptic("tap"); } dioxus::core::spawn_forever(async { refresh().await; }); },
                            Icon { name: "refresh".to_string(), size: 21.0 } }
                    }
                    button { class: if tab == 7 { "round set-btn on" } else { "round set-btn" }, aria_label: "Settings", onclick: move |_| go_tab(7), Icon { name: "settings".to_string(), size: 21.0 } }
                }
            }
            {screen}
            Dock { tab, from: prev(), feed: feed.clone() }
            SheetHost {}
            ToastHost {}
        }
    }
}

/// The list of pages (from the grid button or the page's name): open or not.
pub static MENU: GlobalSignal<bool> = Signal::global(|| false);
fn toggle_menu() { let open = !*MENU.peek(); haptic(if open { "tap" } else { "tick" }); *MENU.write() = open; }
pub fn close_menu() { if *MENU.peek() { *MENU.write() = false; } }

/// A tab that doesn't exist (never reached: every tab has its screen).
#[component]
fn Soon(name: String) -> Element {
    rsx! { div { class: "page", Panel { title: name.clone(), kind: "w", Note { "Nothing here." } } } }
}

/// The bottom of the phone: three round glass buttons floating over the page (Cards, Today in the middle, and the grid
/// that lists every page, with Add a payment at its foot). Open, the list rises above the grid button, nearest first,
/// and the grid turns into ✕; the page behind dims and a tap anywhere on it closes the list.
#[component]
fn Dock(tab: usize, from: usize, feed: Feed) -> Element {
    if WIDE() { return rsx! { Sidebar { tab, feed } }; }
    let _ = from;
    let menu = MENU();
    // top to bottom; the last is nearest your thumb
    let pages: [(usize, &str, &str); 8] = [(7, "Settings", "settings"), (6, "Rewards", "rewards"), (5, "Trips", "trips"), (4, "Activity", "activity"),
        (3, "Spending", "spend"), (2, "Cards", "cards"), (1, "Plan", "plan"), (0, "Today", "today")];
    rsx! {
        nav { class: "dock fbar",
            if menu { div { class: "menu-scrim", onclick: move |_| close_menu() } }
            div { class: "fb-row",
            if menu {
                div { class: "menu", role: "menu",
                    for (k, (i, name, icon)) in pages.into_iter().enumerate() {
                        button { key: "{i}", class: if i == tab { "mi on" } else { "mi" }, role: "menuitem", aria_label: "{name}", style: "--k:{8 - k}",
                            onclick: move |_| { close_menu(); go_tab(i) },
                            span { class: "mi-l", "{name}" }
                            span { class: "mi-ic", Icon { name: icon.to_string(), size: 22.0 } }
                        }
                    }
                    // adding a payment: last, nearest your thumb, in the accent colour
                    button { key: "add", class: "mi mi-add", role: "menuitem", aria_label: "Add a payment", style: "--k:0",
                        onclick: move |_| { close_menu(); haptic("tap"); *SHEET.write() = Some("add".into()) },
                        span { class: "mi-l", "Add payment" }
                        span { class: "mi-ic", Icon { name: "plus".to_string(), size: 24.0, sw: 2.2 } }
                    }
                }
            }
            button { class: if tab == 2 && !menu { "fb on" } else { "fb" }, aria_label: "Cards", onclick: move |_| { close_menu(); go_tab(2) },
                Icon { name: "card".to_string(), size: 24.0, sw: 1.9 } }
            button { class: if tab == 0 && !menu { "fb fb-mid on" } else { "fb fb-mid" }, aria_label: "Today", onclick: move |_| { close_menu(); go_tab(0) },
                Icon { name: "today".to_string(), size: 28.0, sw: 1.9 } }
            button { class: if menu { "fb fb-menu open" } else { "fb fb-menu" }, aria_label: if menu { "Close pages" } else { "Pages" }, aria_expanded: "{menu}", onclick: move |_| toggle_menu(),
                if menu { Icon { name: "close".to_string(), size: 24.0, sw: 2.1 } } else { Icon { name: "grid".to_string(), size: 23.0, sw: 0.0 } } }
            }
        }
    }
}

/// On a laptop: the app's name, the pages (with their keys, 1–7), then at the foot Safe to spend, the sync line and
/// Settings. Kept as nav.dock, the same bar as the phone's, so the pages answer to the same names.
#[component]
fn Sidebar(tab: usize, feed: Feed) -> Element {
    rsx! {
        nav { class: "dock side",
            div { class: "side-brand", i { "₹" } b { "Money" } }
            div { class: "side-nav",
                for (i, (name, icon)) in TABS.iter().enumerate() {
                    button { key: "{i}", class: if i == tab { "tab on" } else { "tab" }, aria_label: "{name}", title: "{name} ({i + 1})", onclick: move |_| go_tab(i),
                        Icon { name: icon.to_string(), size: 20.0 } span { "{name}" } kbd { "{i + 1}" }
                    }
                }
            }
            div { class: "side-gap" }
            SafeMini {}
            div { class: "side-feed f-{feed.tone}", i {} span { "{feed.text}" } }
            button { class: if tab == 7 { "tab side-set on" } else { "tab side-set" }, aria_label: "Settings", onclick: move |_| go_tab(7),
                Icon { name: "settings".to_string(), size: 20.0 } span { "Settings" }
            }
        }
    }
}

/// Safe to spend in the sidebar, on every page: the figure, a day's worth and the days to payday. Opens Today, or on
/// Today how it's worked out.
#[component]
fn SafeMini() -> Element {
    let _ = VER();
    let (state, total, per_day, days, tone) = memo("safe-mini", |e| {
        let c = e.all_cards();
        let h = e.hero_model(&c);
        (h.state, h.tiles.rest.total, h.tiles.rest.per_day, h.tiles.rest.days as i64, h.tone.clone())
    });
    if state != "ok" { return rsx! {} }
    rsx! {
        button { class: "safe-mini", title: "How Safe to spend is worked out", onclick: move |_| { if *TAB.peek() == 0 { *SHEET.write() = Some("explain".into()); } else { go_tab(0); } },
            span { class: "sm-l", "Safe to spend" }
            b { class: "sm-v {tone_class(&tone)}", {shown(&amt(money_core::fmt::round(total)))} }
            span { class: "sm-s", {shown(&format!("{} a day · {}", amt(per_day), plural(days, "day")))} }
        }
    }
}

/// The screens opened since the app started (their blocks don't rise in again).
static VISITED: GlobalSignal<std::collections::HashSet<usize>> = Signal::global(Default::default);

/// Go to a tab: a tick as it changes; tapping the tab you're on takes you back to its top instead. (On a laptop a
/// panel open beside the page closes: it belonged to the page you left.)
fn go_tab(i: usize) {
    if SHEET.peek().is_some() && *TAB.peek() != i { *SHEET.write() = None; }
    if *TAB.peek() == i {
        if let Some(w) = web_sys::window() { if w.scroll_y().unwrap_or(0.0) > 4.0 { haptic("tap"); let o = web_sys::ScrollToOptions::new(); o.set_top(0.0); o.set_behavior(web_sys::ScrollBehavior::Smooth); w.scroll_to_with_scroll_to_options(&o); } }
        return;
    }
    haptic("tick");
    *TAB.write() = i;
}

/// A sheet over the screen: slides up, closes on the backdrop or ✕ (on a laptop: a panel on the right; Esc closes it).
#[component]
fn SheetHost() -> Element {
    let Some(name) = SHEET() else { return rsx! {} };
    let close = move |_| *SHEET.write() = None;
    rsx! {
        div { class: "sheet-wrap",
            div { class: "backdrop", onclick: close }
            div { class: "sheet", role: "dialog",
                div { class: "grab" }
                button { class: "round sheet-x", aria_label: "Close", onclick: close, Icon { name: "close".to_string(), size: 20.0 } }
                SheetBody { name: name.clone() }
            }
        }
    }
}

/// Sign in with a code sent to your email.
#[component]
pub fn SignIn() -> Element {
    let mut email = use_signal(|| ls_get("money-rs-email").unwrap_or_default());
    let mut code = use_signal(String::new);
    let mut sent = use_signal(|| false);
    let mut msg = use_signal(String::new);
    let mut working = use_signal(|| false);
    let send = move |_| {
        let e = email().trim().to_lowercase();
        if !e.contains('@') { msg.set("Type the email you use for Money.".into()); return; }
        working.set(true); msg.set(String::new());
        spawn(async move {
            match crate::api::send_code(&e).await { Ok(()) => { sent.set(true); msg.set(format!("We sent a 6-digit code to {}.", e)); } Err(x) => msg.set(x) }
            working.set(false);
        });
    };
    let check = move |_| {
        let (e, c) = (email().trim().to_lowercase(), code().trim().to_string());
        if c.len() < 6 { msg.set("The code has 6 digits.".into()); return; }
        working.set(true); msg.set(String::new());
        spawn(async move {
            match crate::api::verify(&e, &c).await { Ok(s) => signed_in(s), Err(x) => msg.set(x) }
            working.set(false);
        });
    };
    rsx! {
        div { class: "signin",
            div { class: "si-card",
                h1 { "Money" }
                p { class: "si-sub", "Sign in with the email you use for Money" }
                if !sent() {
                    input { class: "field", r#type: "email", placeholder: "you@example.com", autocomplete: "email", value: "{email}", oninput: move |e| email.set(e.value()) }
                    button { class: "btn b-solid big", disabled: working(), onclick: send, if working() { "Sending…" } else { "Email me a code" } }
                } else {
                    input { class: "field code", inputmode: "numeric", autocomplete: "one-time-code", placeholder: "6-digit code", maxlength: "8", value: "{code}", oninput: move |e| code.set(e.value()) }
                    button { class: "btn b-solid big", disabled: working(), onclick: check, if working() { "Checking…" } else { "Sign in" } }
                    button { class: "btn b-link", onclick: move |_| { sent.set(false); code.set(String::new()); }, "Use a different email" }
                }
                if !msg().is_empty() { p { class: "si-msg", "{msg}" } }
                p { class: "si-foot", "We email you a 6-digit code. No password to remember." }
            }
        }
    }
}
