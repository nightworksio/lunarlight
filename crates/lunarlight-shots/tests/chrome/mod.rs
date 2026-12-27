//! A page in the Chrome that is installed here, as each test over one opens it.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use lunarlight_browser::Limits;
use lunarlight_clock::SystemClock;
use lunarlight_egress_tokio::{Blocking, client};
use lunarlight_shots::{Kind, LOOKS, Tab, find, open, policy, start};
use serde_json::Value as Json;

pub(crate) type Page = Tab<Blocking, SystemClock>;

/// How long anything has to come: far longer than any of it takes, so that
/// a busy runner fails nothing.
pub(crate) const WITHIN: Duration = Duration::from_secs(20);

/// The variable `name` of the environment, where it says anything.
pub(crate) fn variable(name: &str) -> Option<OsString> {
    std::env::vars_os()
        .find_map(|(key, value)| (key == name).then_some(value))
        .filter(|value| !value.is_empty())
}

/// The Chrome to try the page in, or nothing where this machine has none
/// and is no CI's.
fn chrome() -> Option<PathBuf> {
    let named = variable("LUNARLIGHT_CHROME").map(PathBuf::from);
    let found = named.or_else(|| find(Kind::Chrome, &variable("PATH").unwrap_or_default()));
    assert!(
        found.is_some() || variable("CI").is_none(),
        "no Chrome is on the PATH, and CI does not skip the page"
    );
    found
}

/// Has `tried` try the page at `address`, loaded in a browser of its own named
/// by `name`.
pub(crate) fn opened(name: &str, address: Option<&str>, tried: impl FnOnce(&mut Page)) {
    let Some(chrome) = chrome() else {
        // Written past the harness, which keeps what a test prints.
        let said =
            format!("SKIPPED {name}: no Chrome is on the PATH; LUNARLIGHT_CHROME names one\n");
        std::io::stderr().write_all(said.as_bytes()).unwrap();
        return;
    };
    let address = address.unwrap_or_else(|| panic!("{name}: the script that serves it names it"));
    let temp = std::env::temp_dir();
    let (running, endpoint) = start(Kind::Chrome, &chrome, &temp, name, LOOKS)
        .unwrap_or_else(|why| panic!("{name}: {why}"));
    let policy = policy(&endpoint).unwrap();
    let sockets = client(policy.clone()).unwrap();
    let most = Limits::default().most_bytes();
    let socket = open(&sockets, &policy, &endpoint, most).unwrap();
    let mut page = Tab::open(socket, SystemClock, WITHIN)
        .unwrap_or_else(|why| panic!("{name}: no tab was opened: {why}"));
    page.go(address)
        .unwrap_or_else(|why| panic!("{name}: the page was not gone to: {why}"));
    tried(&mut page);
    drop(page);
    drop(running);
}

/// What `expression` comes to in the page.
pub(crate) fn now(page: &mut Page, part: &str, expression: &str) -> Json {
    page.evaluate(expression)
        .unwrap_or_else(|why| panic!("{part}: {why}"))
}

/// Waits until `expression` comes to `wanted`, and fails with what there was
/// of `part` instead.
pub(crate) fn comes(page: &mut Page, part: &str, expression: &str, wanted: &Json) {
    let same = format!("JSON.stringify({expression}) === JSON.stringify({wanted})");
    if let Err(why) = page.until(&same) {
        let found = now(page, part, expression);
        panic!("{part}: expected {wanted}, and there was {found} ({why})");
    }
}

pub(crate) fn press(page: &mut Page, part: &str, keys: &[&str]) {
    for key in keys {
        page.press(key)
            .unwrap_or_else(|why| panic!("{part}: {key}: {why}"));
    }
}
