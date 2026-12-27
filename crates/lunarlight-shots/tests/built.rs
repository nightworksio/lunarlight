//! An app `lunarlight-bundle` built, opened in the Chrome that is installed
//! here from the application that serves it, under the policy it is served
//! with: it starts, it answers a key, and the browser has nothing to say.
//!
//! `.github/scripts/built.sh` builds the app, serves it and runs this:
//! `LUNARLIGHT_BUILT` is each way it was built with its address, parted by
//! spaces.

// The helpers of a test are test code, which clippy does not tell from
// other code outside a test's own body, so the crate says it is one.
#![cfg(test)]

mod chrome;

use serde_json::{Value as Json, json};

use crate::chrome::{Page, comes, now, opened, press, variable};

/// What the page says of itself.
const STATE: &str = "document.getElementById('state').textContent";

/// Fails where the browser wrote anything in its console since the page was
/// gone to: a refusal by the policy, a file that is missing, an error, or a
/// line of the page's.
///
/// The browser keeps what it wrote and hands it over once it is asked, the
/// first first. So the last of each kind is this test's own, and nothing is
/// before it.
fn is_silent(page: &mut Page, way: &str) {
    let own = "(console.log('the end'), \
         setTimeout(() => { throw new Error('the end'); }), \
         fetch('/the-end').then((answer) => answer.status))";
    assert_eq!(now(page, way, own), 404, "{way}: a file that is not there");
    page.ask("Runtime.enable", &json!({})).unwrap();
    let said = first(page, way, "Runtime.consoleAPICalled");
    assert_eq!(said["args"][0]["value"], "the end", "{way}: {said}");
    let thrown = first(page, way, "Runtime.exceptionThrown");
    let what = &thrown["exceptionDetails"]["exception"]["description"];
    let what = what.as_str().unwrap_or_default();
    assert!(what.starts_with("Error: the end"), "{way}: {thrown}");
    page.ask("Log.enable", &json!({})).unwrap();
    let entry = first(page, way, "Log.entryAdded");
    let url = entry["entry"]["url"].as_str().unwrap_or_default();
    assert!(url.ends_with("/the-end"), "{way}: {entry}");
}

/// The first event `name`.
fn first(page: &mut Page, way: &str, name: &str) -> Json {
    page.event(name)
        .unwrap_or_else(|why| panic!("{way}: {name}: {why}"))
}

#[test]
#[ignore = "it needs Chrome, and the apps built.sh builds and serves at LUNARLIGHT_BUILT"]
fn a_built_app_starts_under_its_policy_and_answers_a_key() {
    let named = variable("LUNARLIGHT_BUILT").expect("LUNARLIGHT_BUILT names the apps");
    let named = named.into_string().unwrap();
    let ways: Vec<_> = named
        .split_whitespace()
        .map(|one| one.split_once('=').unwrap())
        .collect();
    assert_eq!(
        ways.iter().map(|(way, _)| *way).collect::<Vec<_>>(),
        ["library", "under", "binary"]
    );
    for (way, address) in ways {
        opened(way, Some(address), |page| {
            comes(page, way, STATE, &json!("started"));
            press(page, way, &["k"]);
            comes(page, way, STATE, &json!("answered k"));

            let policy = "fetch(location.href).then((answer) => \
                 answer.headers.get('content-security-policy'))";
            let policy = now(page, way, policy);
            let scripts = "script-src 'self' 'wasm-unsafe-eval';";
            assert!(
                policy.as_str().unwrap_or_default().contains(scripts),
                "{way}: {policy}"
            );

            // The start, the glue, its snippet and the module, each once,
            // though a page may have them fetched ahead.
            let below = if way == "under" { "/assets/" } else { "/" };
            let fetched = format!(
                "performance.getEntriesByType('resource')\
                 .map((one) => new URL(one.name).pathname)\
                 .filter((path) => /\\.(js|wasm)$/.test(path))\
                 .map((path) => path.startsWith('{below}') && path.split('.').pop()).sort()"
            );
            let whole = json!(["js", "js", "js", "wasm"]);
            comes(page, &format!("{way}: what is fetched"), &fetched, &whole);
            is_silent(page, way);
        });
    }
}
