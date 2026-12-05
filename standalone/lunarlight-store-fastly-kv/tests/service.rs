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
//! A failure means that a write was lost. A pass means that none was lost this time. The
//! test may fail in Viceroy, whose check and write are two steps.

#![cfg(not(target_family = "wasm"))]

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

const KEYS: usize = 200;

#[test]
#[ignore = "it needs a service that is deployed to Fastly"]
fn of_writers_in_many_places_one_wins() {
    let service = std::env::var("LUNARLIGHT_FASTLY_SERVICE").unwrap();
    // The versionstamps of those who won, of 16 that write to `key` at once.
    let winners = |key: &str, expected: &str| -> Vec<String> {
        let url = format!("{service}/{key}/[1-16]{expected}");
        let mut curl = Command::new("curl");
        curl.args(["--silent", "--show-error", "--fail", "--parallel"]);
        let ran = curl.args(["--parallel-immediate", &url]).output().unwrap();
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
        assert!(won > KEYS / 2, "only {won} keys were {what}");
        let lost = winners.iter().filter(|won| won.len() > 1).count();
        assert_eq!(lost, 0, "keys that more than one writer {what}");
    }
}
