//! The example page of `lunarlight-dom`, tried by the keyboard alone in the
//! Chrome that is installed here, and read as a screen reader is handed it.
//!
//! `.github/scripts/page.sh` builds the page, serves it and runs these:
//! `LUNARLIGHT_PAGE` is its address. Where no Chrome is on the PATH a test
//! fails in CI, and on a person's own machine says that it was skipped.
//! `LUNARLIGHT_CHROME` names one that is somewhere else.
//!
//! Each test has a browser and a profile of its own. Nothing waits for a
//! length of time: [`comes`] waits for what the page is to come to, and
//! where it does not in time says which part failed, what was expected and
//! what was there.

// The helpers of a test are test code, which clippy does not tell from
// other code outside a test's own body, so the crate says it is one.
#![cfg(test)]

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use lunarlight_browser::Limits;
use lunarlight_browser::cdp::Exposed;
use lunarlight_clock::SystemClock;
use lunarlight_egress_tokio::{Blocking, client};
use lunarlight_shots::{Kind, LOOKS, Tab, find, open, policy, start};
use serde_json::{Value as Json, json};

type Page = Tab<Blocking, SystemClock>;

/// How long anything has to come: far longer than any of it takes, so that
/// a busy runner fails nothing.
const WITHIN: Duration = Duration::from_secs(20);

/// The id of the element that has the focus.
const FOCUS: &str = "document.activeElement.id";

/// The parts of the page Tab stops at, in their order.
const STOPS: [&str; 16] = [
    "turn",
    "order",
    "filter",
    "rows-1",
    "delete",
    "pages-first",
    "late",
    "tabs-one",
    "tabs-one_panel",
    "name",
    "invite",
    "copy",
    "text",
    "save",
    "link",
    "page",
];

/// The platform's own modifier with `s`, which saves the text.
const SAVE: &str = if cfg!(target_os = "macos") {
    "Meta+s"
} else {
    "Control+s"
};

/// The variable `name` of the environment, where it says anything.
fn variable(name: &str) -> Option<OsString> {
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

/// Has `tried` try the page, loaded in a browser of its own named by `name`.
fn on_the_page(name: &str, tried: impl FnOnce(&mut Page)) {
    let Some(chrome) = chrome() else {
        // Written past the harness, which keeps what a test prints.
        let said =
            format!("SKIPPED {name}: no Chrome is on the PATH; LUNARLIGHT_CHROME names one\n");
        std::io::stderr().write_all(said.as_bytes()).unwrap();
        return;
    };
    let address = variable("LUNARLIGHT_PAGE").expect("LUNARLIGHT_PAGE is the page's address");
    let temp = std::env::temp_dir();
    let (running, endpoint) = start(Kind::Chrome, &chrome, &temp, name, LOOKS)
        .unwrap_or_else(|why| panic!("{name}: {why}"));
    let policy = policy(&endpoint).unwrap();
    let sockets = client(policy.clone()).unwrap();
    let most = Limits::default().most_bytes();
    let socket = open(&sockets, &policy, &endpoint, most).unwrap();
    let mut page = Tab::open(socket, SystemClock, WITHIN)
        .unwrap_or_else(|why| panic!("{name}: no tab was opened: {why}"));
    page.go(address.to_str().unwrap())
        .unwrap_or_else(|why| panic!("{name}: the page was not gone to: {why}"));
    comes(
        &mut page,
        "the page as it opens",
        "document.querySelectorAll('#shortcuts tr').length",
        &json!(5),
    );
    tried(&mut page);
    drop(page);
    drop(running);
}

/// What `expression` comes to in the page.
fn now(page: &mut Page, part: &str, expression: &str) -> Json {
    page.evaluate(expression)
        .unwrap_or_else(|why| panic!("{part}: {why}"))
}

/// Waits until `expression` comes to `wanted`, and fails with what there was
/// of `part` instead.
fn comes(page: &mut Page, part: &str, expression: &str, wanted: &Json) {
    let same = format!("JSON.stringify({expression}) === JSON.stringify({wanted})");
    if let Err(why) = page.until(&same) {
        let found = now(page, part, expression);
        panic!("{part}: expected {wanted}, and there was {found} ({why})");
    }
}

fn press(page: &mut Page, part: &str, keys: &[&str]) {
    for key in keys {
        page.press(key)
            .unwrap_or_else(|why| panic!("{part}: {key}: {why}"));
    }
}

/// Tabs to the element `id`, and fails where Tab does not come to it in one
/// round of the page.
fn reach(page: &mut Page, id: &str) {
    let mut passed = Vec::new();
    for _ in 0..STOPS.len() * 2 {
        page.press("Tab").unwrap();
        let at = now(page, id, FOCUS);
        if at == id {
            return;
        }
        passed.push(at.to_string());
    }
    panic!(
        "{id}: Tab does not come to it, only to {}",
        passed.join(", ")
    );
}

/// Fails unless the focused element is seen whole: in the window, and in the
/// list's own view where it is a row.
fn is_seen(page: &mut Page, part: &str) {
    let seen = "(() => {
        const at = document.activeElement;
        const box = at.getBoundingClientRect();
        const list = at.closest('#scroller')?.getBoundingClientRect();
        const within = (top, bottom) => box.top >= top - 1 && box.bottom <= bottom + 1;
        const seen = box.height > 0 && within(0, innerHeight) &&
            (list === undefined || within(list.top, list.bottom));
        return seen ? 'seen' : `${at.id} at ${box.top} to ${box.bottom} of ${innerHeight}` +
            (list === undefined ? '' : `, the list at ${list.top} to ${list.bottom}`);
    })()";
    comes(page, &format!("{part}, in view"), seen, &json!("seen"));
}

/// The rows that are drawn whose place is not the one their text says, in a
/// list of all `of` rows, with how many can be reached by Tab.
fn misplaced(of: usize) -> String {
    format!(
        "[[...document.querySelectorAll('#rows > div')].filter((row) => \
         row.textContent !== `Message ${{row.getAttribute('aria-posinset')}}` || \
         row.getAttribute('aria-setsize') !== '{of}').map((row) => row.outerHTML), \
         document.querySelectorAll('#rows > [tabindex=\"0\"]').length]"
    )
}

/// The element of `role` called `name` in `tree`, and what there is of the
/// role where there is none.
fn found<'a>(tree: &'a [Exposed], role: &str, name: &str) -> &'a Exposed {
    let called: Vec<&str> = tree
        .iter()
        .filter(|one| one.role == role)
        .map(|one| one.name.as_str())
        .collect();
    tree.iter()
        .find(|one| one.role == role && one.name == name)
        .unwrap_or_else(|| panic!("no {role} is called {name:?}, only {called:?}"))
}

/// Fails unless each of `states` of `element` is as it is given.
fn has(element: &Exposed, states: &[(&str, &str)]) {
    for (state, wanted) in states {
        assert_eq!(
            element.state(state),
            Some(*wanted),
            "the {} {:?}: its state {state}",
            element.role,
            element.name
        );
    }
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn tab_stops_at_each_part_once_and_each_is_seen() {
    on_the_page("stops", |page| {
        for stop in STOPS {
            press(page, stop, &["Tab"]);
            comes(page, &format!("Tab to {stop}"), FOCUS, &json!(stop));
            if stop != "page" {
                is_seen(page, stop);
            }
        }
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn the_list_is_walked_and_each_row_says_its_place() {
    on_the_page("list", |page| {
        reach(page, "rows-1");
        for (keys, row) in [
            (&["ArrowDown", "ArrowDown"][..], "rows-3"),
            (&["ArrowUp"][..], "rows-2"),
            (&["End"][..], "rows-5000"),
            (&["ArrowDown"][..], "rows-5000"),
        ] {
            press(page, "the list", keys);
            comes(page, &format!("the list at {keys:?}"), FOCUS, &json!(row));
            is_seen(page, row);
        }
        let right = json!([[], 1]);
        comes(page, "the last rows", &misplaced(5_000), &right);

        press(page, "the list", &["PageUp", "PageUp"]);
        let on_the_way = "Number(document.activeElement.id.slice(5)) < 4999";
        comes(page, "the list two pages up", on_the_way, &json!(true));
        is_seen(page, "two pages up");

        // The wheel takes the row out of view, and the row keeps the focus.
        let far = "document.getElementById('scroller').scrollTop = 60000";
        now(page, "the list", far);
        let middle = "[...document.querySelectorAll('#rows > div')].some((row) => \
             Math.abs(Number(row.getAttribute('aria-posinset')) - 2000) < 500)";
        comes(page, "the rows in the middle", middle, &json!(true));
        comes(page, "the rows in the middle", &misplaced(5_000), &right);
        let row = now(page, "the row that is out of view", FOCUS);
        let row: usize = row.as_str().unwrap()["rows-".len()..].parse().unwrap();
        press(page, "the list", &["ArrowDown"]);
        let next = format!("rows-{}", row + 1);
        comes(
            page,
            "the row after the one out of view",
            FOCUS,
            &json!(next),
        );
        is_seen(page, &next);

        press(page, "the list", &["Tab"]);
        comes(page, "the next Tab", FOCUS, &json!("delete"));
        press(page, "the list", &["Shift+Tab"]);
        comes(page, "Tab back into the list", FOCUS, &json!(next));
    });
}

/// Has the page keep in `window.kept` whether the last key was kept from the
/// browser, by a listener after the page's own.
fn hear(page: &mut Page) {
    let hears = "(window.kept = null, addEventListener('keydown', (event) => { \
         window.kept = event.defaultPrevented; }), 0)";
    now(page, "the keys", hears);
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn shift_chooses_rows_and_a_step_past_the_first_leads_to_the_filter() {
    const CHOSEN: &str = "[document.activeElement.id, \
         [...document.querySelectorAll('#rows > [aria-selected=\"true\"]')].map((row) => \
         Number(row.id.slice(5)))]";
    on_the_page("chosen", |page| {
        reach(page, "rows-1");
        for (keys, at, chosen) in [
            (
                &["Shift+ArrowDown", "Shift+ArrowDown"][..],
                "rows-3",
                &[1, 2, 3][..],
            ),
            (&["Shift+ArrowUp"][..], "rows-2", &[1, 2][..]),
            (&["ArrowDown", "ArrowDown"][..], "rows-4", &[1, 2][..]),
            (&["Shift+ArrowDown"][..], "rows-5", &[1, 2, 4, 5][..]),
            (&["Space"][..], "rows-5", &[1, 2, 4][..]),
            (&["Enter"][..], "rows-5", &[5][..]),
            (&["Shift+Home"][..], "rows-1", &[1, 2, 3, 4, 5][..]),
            (&["Shift+ArrowUp"][..], "rows-1", &[1, 2, 3, 4, 5][..]),
            (&["ArrowUp"][..], "filter", &[1, 2, 3, 4, 5][..]),
        ] {
            press(page, "the list", keys);
            let part = format!("the rows that are chosen, at {keys:?}");
            comes(page, &part, CHOSEN, &json!([at, chosen]));
        }
        press(page, "the filter", &["Tab"]);
        comes(page, "Tab back into the list", FOCUS, &json!("rows-1"));
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn links_in_a_list_stay_links_and_a_step_past_an_end_leads_on() {
    on_the_page("links", |page| {
        reach(page, "pages-first");
        press(page, "the links", &["ArrowDown"]);
        comes(page, "the next link", FOCUS, &json!("pages-second"));
        let tree = page.tree().unwrap();
        found(&tree, "list", "Pages");
        let rows = tree.iter().filter(|one| one.role == "listitem").count();
        assert_eq!(rows, 3, "the rows of the links");
        let link = found(&tree, "link", "The second page");
        has(link, &[("focused", "true")]);
        press(page, "the links", &["ArrowUp", "ArrowUp"]);
        comes(page, "past the first link", FOCUS, &json!("delete"));
        press(page, "the links", &["Tab", "End"]);
        comes(page, "the last link", FOCUS, &json!("pages-third"));
        // The browser follows it by itself, as it does any link.
        press(page, "the links", &["Enter"]);
        comes(
            page,
            "the link that is followed",
            "location.hash",
            &json!("#third"),
        );
        press(page, "the links", &["ArrowDown"]);
        comes(page, "past the last link", FOCUS, &json!("late"));
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_shortcut_leaves_a_select_its_keys_and_may_be_declined() {
    const KEPT: &str = "[window.kept, document.activeElement.id]";
    const NEXT: &str = "Alt+ArrowDown";
    on_the_page("declined", |page| {
        hear(page);
        reach(page, "filter");
        press(page, "the filter", &["x"]);
        let none = "document.querySelectorAll('#rows > div').length";
        comes(page, "a filter that leaves none", none, &json!(0));
        press(page, "the filter", &[NEXT]);
        let left = json!([false, "filter"]);
        comes(page, "the shortcut that is declined", KEPT, &left);
        press(page, "the filter", &["Backspace"]);
        comes(page, "every message", &misplaced(5_000), &json!([[], 1]));
        press(page, "the filter", &[NEXT]);
        let done = json!([true, "rows-1"]);
        comes(page, "the shortcut in a text field", KEPT, &done);
        press(page, "the list", &["Shift+Tab", "Shift+Tab"]);
        comes(page, "the select", FOCUS, &json!("order"));
        press(page, "the select", &[NEXT]);
        let left = json!([false, "order"]);
        comes(page, "the shortcut in a select", KEPT, &left);
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_shortcut_of_leptos_may_be_declined() {
    const KEPT: &str = "[window.kept, window.acted]";
    on_the_page("joined", |page| {
        let joined = "import('./built/joined_page.js').then(async (joined) => {
            await joined.default();
            window.acted = 0;
            joined.shortcut('Alt+ArrowUp', () => { window.acted += 1; return window.takes; });
            return 'listening';
        })";
        assert_eq!(now(page, "the shortcut", joined), "listening");
        // What keeps the answer is to hear of the key after that listener.
        hear(page);
        press(page, "the page", &["Alt+ArrowUp"]);
        comes(
            page,
            "the shortcut that is declined",
            KEPT,
            &json!([false, 1]),
        );
        now(page, "the shortcut", "window.takes = true");
        press(page, "the page", &["Alt+ArrowUp"]);
        comes(page, "the shortcut that is done", KEPT, &json!([true, 2]));
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn late_content_takes_the_focus_only_from_where_it_was() {
    const LATE: &str = "[document.getElementById('late-state').textContent, \
         document.activeElement.id]";
    const COMES: &str = "(window.arrives(), 0)";
    on_the_page("late", |page| {
        // What waits for a time waits for this test instead.
        let waits = "(window.setTimeout = (then) => { window.arrives = then; return 1; }, 0)";
        now(page, "the wait", waits);
        reach(page, "late");
        press(page, "the content", &["Enter"]);
        let coming = json!(["It is on its way", "late"]);
        comes(page, "the content that is waited for", LATE, &coming);
        now(page, "the content", COMES);
        let there = json!(["It is there", "late-title"]);
        comes(page, "the content that came", LATE, &there);

        // A person who went on stays where they are.
        reach(page, "late");
        press(page, "the content", &["Enter"]);
        comes(page, "the content asked for again", LATE, &coming);
        press(page, "the content", &["Tab"]);
        comes(page, "Tab from it", FOCUS, &json!("tabs-one"));
        now(page, "the content", COMES);
        let stayed = json!(["It is there", "tabs-one"]);
        comes(page, "the content that came late", LATE, &stayed);

        // Where the focus is nowhere it is the page's to move.
        reach(page, "late");
        press(page, "the content", &["Enter"]);
        comes(page, "the content asked for once more", LATE, &coming);
        now(page, "the focus", "(document.activeElement.blur(), 0)");
        comes(page, "the focus that is nowhere", FOCUS, &json!("page"));
        now(page, "the content", COMES);
        comes(page, "the content with the focus nowhere", LATE, &there);
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_page_asks_its_own_machine_while_the_browser_is_offline() {
    on_the_page("offline", |page| {
        let asked = "import('./built/asked_page.js').then(async (asked) => {
            await asked.default();
            window.asked = asked.asked;
            return [navigator.onLine, await window.asked('/index.html')];
        })";
        let online = json!([true, "200"]);
        assert_eq!(now(page, "the server", asked), online);
        // As a browser says it on a machine with no network, which reaches a
        // server of its own all the same.
        let offline = "(Object.defineProperty(navigator, 'onLine', { value: false }), 0)";
        now(page, "the network", offline);
        let asked = "window.asked('/index.html').then((answer) => [navigator.onLine, answer])";
        assert_eq!(now(page, "the server", asked), json!([false, "200"]));
    });
}

/// Closes the open question by Escape, and waits for the page to have heard:
/// the browser gives the focus back at once and tells the page after, and
/// until then the page's shortcuts are the dialog's.
fn give_up(page: &mut Page) {
    let hears = "(window.heard = false, document.getElementById('sure').addEventListener(\
         'close', () => { window.heard = true; }, { once: true }), 0)";
    now(page, "the dialog", hears);
    press(page, "the dialog", &["Escape"]);
    comes(page, "the dialog closed", "window.heard", &json!(true));
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_page_that_is_come_back_to_is_where_it_was_left() {
    // The row Tab reaches, and how far down the list's view it stands.
    const AT: &str = "(() => {
        const row = document.querySelector('#rows > [tabindex=\"0\"]');
        const top = document.getElementById('scroller').getBoundingClientRect().top;
        return [row.id, Math.round(row.getBoundingClientRect().top - top)];
    })()";
    // A page that was made anew has no mark that was put on the one before.
    const ANEW: &str = "['left' in window, \
         document.querySelectorAll('#rows > [tabindex=\"0\"]').length]";
    on_the_page("back", |page| {
        reach(page, "rows-1");
        press(
            page,
            "the list",
            &["End", "PageUp", "ArrowUp", "ArrowUp", "ArrowDown"],
        );
        is_seen(page, "the row the page is left at");
        let left = now(page, "the row the page is left at", AT);
        let row = left[0].as_str().unwrap().to_owned();
        let place: u32 = row["rows-".len()..].parse().unwrap();
        assert!((4_900..5_000).contains(&place), "{row} is not near the end");

        for way in ["back", "a reload"] {
            now(page, way, "window.left = true");
            if way == "back" {
                page.go("about:blank").unwrap();
                let history = page.ask("Page.getNavigationHistory", &json!({})).unwrap();
                let current = history["currentIndex"].as_u64().unwrap();
                let before = usize::try_from(current).unwrap() - 1;
                let entry = json!({ "entryId": history["entries"][before]["id"] });
                page.ask("Page.navigateToHistoryEntry", &entry).unwrap();
            } else {
                page.ask("Page.reload", &json!({})).unwrap();
            }
            page.event("Page.frameNavigated")
                .unwrap_or_else(|why| panic!("{way}: {why}"));
            let part = format!("the page after {way}");
            comes(page, &part, ANEW, &json!([false, 1]));
            comes(page, &format!("the list after {way}"), AT, &left);
            let part = format!("the rows after {way}");
            comes(page, &part, &misplaced(5_000), &json!([[], 1]));
            reach(page, &row);
            is_seen(page, &part);
            comes(page, &format!("Tab after {way}"), AT, &left);
        }
        press(page, "the list", &["ArrowDown"]);
        let next = format!("rows-{}", place + 1);
        comes(page, "the row after it", FOCUS, &json!(next));
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_dialog_gives_the_focus_back_and_a_row_that_is_gone_to_its_neighbour() {
    const DIALOG: &str = "[document.getElementById('sure').open, document.activeElement.id]";
    const NOTICE: &str = "document.getElementById('notices').textContent.trim()";
    on_the_page("dialog", |page| {
        reach(page, "rows-1");
        press(
            page,
            "the list",
            &["ArrowDown", "ArrowDown", "Tab", "Enter"],
        );
        let open = json!([true, "sure-cancel"]);
        comes(page, "the dialog as it opens", DIALOG, &open);
        is_seen(page, "the dialog's button");

        // Behind an open dialog nothing acts.
        let active = "document.querySelector('#rows > [tabindex=\"0\"]').id";
        press(page, "the dialog", &["j"]);
        comes(page, "the dialog at a shortcut", DIALOG, &open);
        comes(page, "the list behind it", active, &json!("rows-3"));

        give_up(page);
        let closed = json!([false, "delete"]);
        comes(page, "the dialog after Escape", DIALOG, &closed);

        press(page, "the dialog", &["Enter", "Shift+Tab"]);
        let button = "document.activeElement.textContent";
        comes(page, "Tab back in the dialog", button, &json!("Delete"));
        press(page, "the dialog", &["Enter"]);
        let neighbour = json!([false, "rows-4"]);
        comes(page, "the row after the one deleted", DIALOG, &neighbour);
        comes(page, "the notice", NOTICE, &json!("Message 3 deleted"));
        let size = "document.activeElement.getAttribute('aria-setsize')";
        comes(page, "the rows that are left", size, &json!("4999"));

        // Asked for on a row and given up, the focus is on that row again.
        press(page, "the list", &["Delete"]);
        comes(page, "the dialog asked for on a row", DIALOG, &open);
        give_up(page);
        comes(page, "the row it was asked for on", DIALOG, &neighbour);

        // The last row has none after it.
        press(page, "the list", &["End", "Delete"]);
        comes(page, "the dialog by its shortcut", DIALOG, &open);
        press(page, "the dialog", &["Shift+Tab", "Enter"]);
        let neighbour = json!([false, "rows-4999"]);
        comes(page, "the row before the last one", DIALOG, &neighbour);
        is_seen(page, "the row before the last one");
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_filter_keeps_the_focus_and_hands_the_row_on() {
    on_the_page("filter", |page| {
        reach(page, "rows-1");
        press(page, "the list", &["ArrowDown", "Tab"]);
        reach(page, "filter");
        press(page, "the filter", &["4", "9"]);
        let left = (1..=5_000).filter(|row: &u32| row.to_string().contains("49"));
        let left = left.count();
        let state = "[document.activeElement.id, document.getElementById('notices').textContent, \
             document.querySelector('#rows > [tabindex=\"0\"]')?.id ?? null]";
        let said = json!(["filter", format!("{left} messages"), "rows-49"]);
        comes(page, "the filter", state, &said);
        press(page, "the filter", &["Tab"]);
        comes(page, "Tab from the filter", FOCUS, &json!("rows-49"));
        let place = "['aria-posinset', 'aria-setsize'].map((name) => \
             document.activeElement.getAttribute(name))";
        let first = json!(["1", left.to_string()]);
        comes(page, "the row that is left", place, &first);

        press(page, "the filter", &["Shift+Tab", "x"]);
        let none = json!(["filter", "0 messages", null]);
        comes(page, "a filter that leaves none", state, &none);
        press(page, "the filter", &["Tab"]);
        comes(page, "Tab past an empty list", FOCUS, &json!("delete"));
        press(
            page,
            "the filter",
            &["Shift+Tab", "Backspace", "Backspace", "Backspace"],
        );
        let all = json!(["filter", "5000 messages", "rows-1"]);
        comes(page, "the filter once it is empty", state, &all);
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_shortcut_in_a_text_needs_a_modifier_and_waits_for_a_composition() {
    const TEXT: &str = "[document.getElementById('text').value, \
         document.getElementById('text-state').textContent, document.activeElement.id]";
    on_the_page("text", |page| {
        reach(page, "text");
        press(page, "the text", &["j", "g", "t"]);
        let typed = json!(["jgt", "Not saved", "text"]);
        comes(page, "letters typed in the text", TEXT, &typed);
        press(page, "the text", &[SAVE]);
        let saved = json!(["jgt", "Saved", "text"]);
        comes(page, "the shortcut with a modifier", TEXT, &saved);

        page.compose("に").unwrap();
        let composing = json!(["jgtに", "Not saved", "text"]);
        comes(page, "the text while it is composed", TEXT, &composing);
        press(page, "the composition", &[SAVE]);
        // Were the key to have acted, it would have before it was answered.
        let after = now(page, "the composition", TEXT);
        assert_eq!(after, composing, "the shortcut during a composition");
        page.insert("日本").unwrap();
        let written = json!(["jgt日本", "Not saved", "text"]);
        comes(page, "the text once it is composed", TEXT, &written);
        press(page, "the text", &[SAVE]);
        let saved = json!(["jgt日本", "Saved", "text"]);
        comes(page, "the shortcut after the composition", TEXT, &saved);

        // Outside a text the letters are shortcuts. Tab came by the first row
        // on its way to the text, so that one is active and the next follows.
        press(page, "the page", &["Tab", "j"]);
        comes(page, "a letter outside a text", FOCUS, &json!("rows-2"));
        press(page, "the page", &["g", "t"]);
        comes(page, "two letters in turn", FOCUS, &json!("text"));
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn arrows_go_the_way_the_tabs_are_shown() {
    const TABS: &str = "[document.activeElement.id, \
         [...document.querySelectorAll('[role=tabpanel]:not([hidden])')].map((one) => one.id)]";
    on_the_page("tabs", |page| {
        reach(page, "turn");
        press(page, "the page", &["Enter"]);
        let direction = "getComputedStyle(document.getElementById('tabs')).direction";
        comes(page, "the page that was turned", direction, &json!("rtl"));
        reach(page, "tabs-one");
        for (key, tab) in [
            ("ArrowLeft", "two"),
            ("ArrowRight", "one"),
            ("ArrowRight", "three"),
        ] {
            press(page, "the tabs", &[key]);
            let shown = json!([format!("tabs-{tab}"), [format!("tabs-{tab}_panel")]]);
            let part = format!("the tabs from right to left, at {key}");
            comes(page, &part, TABS, &shown);
        }
        reach(page, "turn");
        press(page, "the page", &["Enter"]);
        reach(page, "tabs-three");
        press(page, "the tabs", &["ArrowLeft"]);
        let shown = json!(["tabs-two", ["tabs-two_panel"]]);
        comes(page, "the tabs from left to right", TABS, &shown);
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_text_that_is_not_saved_is_asked_about() {
    const DIALOG: &str = "[document.getElementById('leave').open, document.activeElement.id]";
    const OPENING: &str = "Page.javascriptDialogOpening";
    on_the_page("leaving", |page| {
        reach(page, "text");
        press(page, "the text", &["a", "Tab", "Tab", "Enter"]);
        let open = json!([true, "leave-stay"]);
        comes(page, "the question at a link", DIALOG, &open);
        press(page, "the question", &["Escape"]);
        comes(
            page,
            "the link after Escape",
            DIALOG,
            &json!([false, "link"]),
        );

        // The browser answers this once its own question is.
        let blank = json!({ "url": "about:blank" });
        page.tell("Page.navigate", &blank).unwrap();
        let asked = page
            .event(OPENING)
            .unwrap_or_else(|why| panic!("the browser's question: {why}"));
        assert_eq!(asked["type"], "beforeunload", "the browser's question");
        let stay = json!({ "accept": false });
        page.ask("Page.handleJavaScriptDialog", &stay).unwrap();
        let text = "document.getElementById('text').value";
        comes(page, "the text the person stayed for", text, &json!("a"));

        // Once it is saved nobody asks.
        press(page, "the text", &["Shift+Tab", "Enter"]);
        let state = "document.getElementById('text-state').textContent";
        comes(page, "the text once it is saved", state, &json!("Saved"));
        page.go("about:blank")
            .unwrap_or_else(|why| panic!("leaving a text that is saved: {why}"));
        comes(
            page,
            "the page that was gone to",
            "location.href",
            &json!("about:blank"),
        );
    });
}

/// Has the browser grant or deny the page the permission `name`.
fn permit(page: &mut Page, name: &str, setting: &str) {
    let origin = now(page, name, "location.origin");
    let asked = json!({ "permission": { "name": name }, "setting": setting, "origin": origin });
    page.ask("Browser.setPermission", &asked)
        .unwrap_or_else(|why| panic!("{name} {setting}: {why}"));
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn a_link_is_copied_or_selected_for_the_person_to_copy() {
    // What came of it, what is selected of the field, and what has the focus.
    const COPIED: &str = "(() => {
        const field = document.getElementById('invite');
        const selected = field.value.slice(field.selectionStart, field.selectionEnd);
        return [document.getElementById('copy-state').textContent, selected,
            document.activeElement.id];
    })()";
    const LINK: &str = "https://example.com/join";
    const CLIPBOARD: &str = "navigator.clipboard.readText()";
    on_the_page("copy", |page| {
        // A tab nobody looks at has no focus of its own.
        let focused = json!({ "enabled": true });
        page.ask("Emulation.setFocusEmulationEnabled", &focused)
            .unwrap();
        permit(page, "clipboard-read", "granted");
        permit(page, "clipboard-write", "granted");
        reach(page, "copy");
        // Tab selects a field's text as it comes to it.
        let nothing = "document.getElementById('invite').setSelectionRange(0, 0)";
        now(page, "the link", nothing);
        press(page, "the copy", &["Enter"]);
        let copied = json!(["copied", "", "copy"]);
        comes(page, "the link that is copied", COPIED, &copied);
        assert_eq!(now(page, "the clipboard", CLIPBOARD), LINK);

        now(page, "another text", "navigator.clipboard.writeText('-')");
        permit(page, "clipboard-write", "denied");
        press(page, "the copy that is refused", &["Enter"]);
        let refused = json!(["refused", LINK, "invite"]);
        comes(page, "the link that is refused", COPIED, &refused);
        assert_eq!(now(page, "the clipboard", CLIPBOARD), "-");

        // As on a page that came by plain http from another machine.
        let none = "Object.defineProperty(navigator, 'clipboard', { value: undefined }), 0";
        now(page, "no clipboard", none);
        now(page, "the link", nothing);
        press(page, "the link", &["Tab", "Enter"]);
        let missing = json!(["missing", LINK, "invite"]);
        comes(page, "the link with no clipboard", COPIED, &missing);
    });
}

#[test]
#[ignore = "it needs Chrome, and the page page.sh builds and serves at LUNARLIGHT_PAGE"]
fn each_part_has_its_role_its_name_and_its_states() {
    const HELP: &str = "A name with an x in it is taken, one with a ? is not answered.";
    on_the_page("tree", |page| {
        let tree = page.tree().unwrap();
        let notices = tree.iter().filter(|one| one.role == "status");
        let said: Vec<_> = notices
            .map(|one| (one.state("live"), one.state("atomic")))
            .collect();
        assert!(
            said.contains(&(Some("polite"), Some("true"))),
            "no region reads notices aloud, only {said:?}"
        );
        found(&tree, "textbox", "Only messages with");
        let list = found(&tree, "listbox", "Five thousand messages");
        has(
            list,
            &[("orientation", "vertical"), ("multiselectable", "true")],
        );
        let row = found(&tree, "option", "Message 1");
        has(row, &[("focusable", "true"), ("selected", "false")]);
        let tabs = found(&tree, "tablist", "Chapters");
        has(tabs, &[("orientation", "horizontal")]);
        has(found(&tree, "tab", "One"), &[("selected", "true")]);
        has(found(&tree, "tab", "Two"), &[("selected", "false")]);
        found(&tree, "tabpanel", "One");
        let name = found(&tree, "textbox", "Name");
        has(name, &[("required", "true"), ("invalid", "false")]);
        assert_eq!(name.description, HELP, "the help of the name");
        found(&tree, "textbox", "Text");

        // A row that is chosen says so.
        reach(page, "rows-1");
        press(page, "the list", &["Space"]);
        let chosen = "document.activeElement.getAttribute('aria-selected')";
        comes(page, "the row that is chosen", chosen, &json!("true"));
        let tree = page.tree().unwrap();
        let row = found(&tree, "option", "Message 1");
        has(row, &[("selected", "true"), ("focused", "true")]);

        // An open dialog is all there is.
        press(page, "the list", &["Tab", "Enter"]);
        comes(page, "the dialog", FOCUS, &json!("sure-cancel"));
        let tree = page.tree().unwrap();
        let dialog = found(&tree, "alertdialog", "Delete the message?");
        has(dialog, &[("modal", "true")]);
        assert_eq!(dialog.description, "It cannot be brought back.");
        let behind = tree.iter().any(|one| one.role == "listbox");
        assert!(!behind, "the list is handed over behind an open dialog");
        press(page, "the dialog", &["Escape"]);

        // What is wrong with a name is said with it, before its help.
        comes(page, "the dialog after Escape", FOCUS, &json!("delete"));
        reach(page, "name");
        // The page keeps what it says from here on, since the check is over
        // before a busy runner may have looked at it.
        let listening = "(window.said = [], new MutationObserver(() => \
             said.push(document.getElementById('notices').textContent)).observe(\
             document.getElementById('notices'), { childList: true }), said.length)";
        assert_eq!(now(page, "the notices", listening), 0);
        press(page, "the name", &["a", "x"]);
        let state = "[document.getElementById('name-state').textContent, \
             document.getElementById('notices').textContent]";
        let taken = json!(["checked", "Somebody has that name"]);
        comes(page, "the name that is taken", state, &taken);
        let first = now(page, "the name while it is checked", "said[0]");
        assert_eq!(first, "Checking the name");
        let tree = page.tree().unwrap();
        let name = found(&tree, "textbox", "Name");
        has(name, &[("invalid", "true"), ("focused", "true")]);
        assert_eq!(name.value, "ax", "what the name holds");
        assert_eq!(
            name.description,
            format!("Somebody has that name {HELP}"),
            "what is wrong with the name"
        );
    });
}
