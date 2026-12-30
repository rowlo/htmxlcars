//! The theme that a client chose, as in Theme.java. The server remembers it for each client until it stops.

use axum::http::{HeaderMap, header};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::{LazyLock, Mutex};

/// In the order in which the button in the bottom bar goes through them.
pub const NAMES: &[&str] = &[
    "uss-na",
    "voyager",
    "year-2357",
    "year-2369",
    "year-2375",
    "year-2379",
    "crt-green",
    "crt-amber",
    "andorian",
    "ferengi",
    "klingon",
    "nx01",
    "cardassian",
    "romulan",
    "vulcan",
    "default",
];

static CHOSEN: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Mutex::default);

// The client whose request this thread answers. A handler renders without an await, so it stays on its thread.
thread_local!(static CLIENT: RefCell<Option<String>> = const { RefCell::new(None) });

/// Tells the clients apart by a cookie, and returns the one to set for a new client.
pub fn recognize(headers: &HeaderMap) -> Option<String> {
    let cookies = headers.get(header::COOKIE).and_then(|value| value.to_str().ok()).unwrap_or("");
    let known = cookies.split(';').find_map(|cookie| cookie.trim().strip_prefix("htmxlcars-gallery=")).map(str::to_string);
    let new = known.is_none();
    let client = known.unwrap_or_else(|| format!("{:016x}", RandomState::new().hash_one(NAMES)));
    CLIENT.set(Some(client.clone()));
    new.then(|| format!("htmxlcars-gallery={client}; Path=/; HttpOnly; SameSite=Lax"))
}

/// The theme this client chose, or `initial`, the one of the page itself, as long as it chose none.
pub fn current(initial: &str) -> &str {
    let chosen = CLIENT.with_borrow(|client| CHOSEN.lock().ok()?.get(client.as_ref()?).copied());
    chosen.unwrap_or(initial)
}

/// The theme after `theme`, the first one after the last.
pub fn next(theme: &str) -> &'static str {
    NAMES[NAMES.iter().position(|name| *name == theme).map_or(0, |at| (at + 1) % NAMES.len())]
}

/// Puts every page of this client on `theme` and returns it. A name that is no theme changes nothing.
pub fn choose(theme: Option<&str>) -> &'static str {
    let known = NAMES.iter().find(|name| Some(**name) == theme);
    CLIENT.with_borrow(|client| {
        if let (Some(client), Some(name), Ok(mut chosen)) = (client, known, CHOSEN.lock()) {
            chosen.insert(client.clone(), name);
        }
    });
    current("voyager")
}
