//! Whether one of several writers wins, on a service that runs in many places at once.
//!
//! Fastly promises it, and no other test here can show it. To check it:
//!
//! 1. Build the service: `cargo build --release --example race --target wasm32-wasip1`.
//! 2. Deploy `target/wasm32-wasip1/release/examples/race.wasm` to a Compute service made
//!    for this test alone. Link it to an empty KV store with the name `lunarlight-test`.
//!    The service writes what anyone asks it to.
//! 3. Run `LUNARLIGHT_FASTLY_SERVICE=https://<its domain> cargo test --test service --
//!    --ignored`. It needs curl, and leaves 200 keys in the store.
//! 4. Delete the service and its store.
//!
//! A failure means that a write was lost. A pass means that none was lost this time.
//!
//! CI runs it in Viceroy (`tests/viceroy.mjs`, which `standalone.sh` runs), on the
//! service built from the same example and a local KV store of that name. Viceroy
//! checks a generation and then writes, as two steps, so a race there is lost by
//! Viceroy and not by this crate. There, with `LUNARLIGHT_FASTLY_ONE_AT_A_TIME` set,
//! the writers write one after another: that proves that the adapter makes a key once,
//! replaces it only under the versionstamp it holds, and tells each writer that lost,
//! against a store and not a double. Only a deployed service proves the race.

#![cfg(not(target_family = "wasm"))]

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

const KEYS: usize = 200;

#[test]
#[ignore = "it needs a service, in Viceroy (tests/viceroy.mjs) or deployed to Fastly"]
fn of_writers_in_many_places_one_wins() {
    let service = std::env::var("LUNARLIGHT_FASTLY_SERVICE").unwrap();
    let at_once = std::env::var_os("LUNARLIGHT_FASTLY_ONE_AT_A_TIME").is_none();
    // The versionstamps of those who won, of 16 that write to `key` at once, or one
    // after another where the store cannot hold a race.
    let winners = |key: &str, expected: &str| -> Vec<String> {
        let url = format!("{service}/{key}/[1-16]{expected}");
        let mut curl = Command::new("curl");
        curl.args(["--silent", "--show-error", "--fail"]);
        if at_once {
            curl.args(["--parallel", "--parallel-immediate"]);
        }
        let ran = curl.arg(&url).output().unwrap();
        assert!(ran.status.success(), "{ran:?}");
        let said = String::from_utf8(ran.stdout).unwrap();
        let won = said.lines().filter_map(|line| line.strip_prefix("won "));
        won.map(str::to_owned).collect()
    };
    let run = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_millis();
    let keys: Vec<String> = (0..KEYS).map(|key| format!("{run}-{key}")).collect();
    let made: Vec<_> = keys.iter().map(|key| winners(key, "")).collect();
    // Fastly takes one write per second to each key.
    sleep(Duration::from_secs(2));
    let replaced = keys.iter().zip(&made).filter_map(|(key, made)| {
        let stamp = made.first()?;
        Some(winners(key, &format!("/{stamp}")))
    });
    let replaced: Vec<_> = replaced.collect();
    for (what, winners) in [("made", made), ("replaced", replaced)] {
        let won = winners.iter().filter(|won| !won.is_empty()).count();
        // At once, Fastly may refuse a writer of a key past its one write a second;
        // one after another, the first writer of each key wins.
        let least = if at_once { KEYS / 2 + 1 } else { KEYS };
        assert!(won >= least, "only {won} keys were {what}");
        let lost = winners.iter().filter(|won| won.len() > 1).count();
        assert_eq!(lost, 0, "keys that more than one writer {what}");
    }
}
