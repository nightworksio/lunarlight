//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read, those of each platform under
//! its name: every bound, address, opcode and close code, and every wait
//! in milliseconds.

use std::time::Duration;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, discord, slack};

/// `wait` in milliseconds, the unit every twin counts a wait in.
fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap()
}

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": { "bytes": limits.most_bytes(), "depth": limits.most_depth() },
            "discord": {
                "AFRESH_FROM": millis(discord::AFRESH_FROM),
                "AFRESH_SPREAD": millis(discord::AFRESH_SPREAD),
                "BEAT": millis(discord::BEAT),
                "DISPATCH": discord::DISPATCH,
                "DOMAIN": discord::DOMAIN,
                "ENDING_CLOSE": discord::ENDING_CLOSE,
                "FATAL": discord::FATAL,
                "GATEWAY": discord::GATEWAY,
                "HEARTBEAT": discord::HEARTBEAT,
                "HEARTBEAT_ACK": discord::HEARTBEAT_ACK,
                "HELLO": discord::HELLO,
                "HELLO_WITHIN": millis(discord::HELLO_WITHIN),
                "IDENTIFY": discord::IDENTIFY,
                "INVALID_SESSION": discord::INVALID_SESSION,
                "MOST_PAYLOAD_BYTES": discord::MOST_PAYLOAD_BYTES,
                "MOST_SENT": discord::MOST_SENT,
                "RATE_WINDOW": millis(discord::RATE_WINDOW),
                "RECONNECT": discord::RECONNECT,
                "RESUME": discord::RESUME,
                "RESUMING_CLOSE": discord::RESUMING_CLOSE,
                "SHORTEST_BEAT": millis(discord::SHORTEST_BEAT),
                "UNRESUMABLE": discord::UNRESUMABLE,
            },
            "slack": {
                "API": lunarlight_slack::API,
                "CLOSE": slack::CLOSE,
                "DOMAIN": slack::DOMAIN,
                "HELLO_WITHIN": millis(slack::HELLO_WITHIN),
                "LINK_DISABLED": slack::LINK_DISABLED,
                "LONGEST_LIFETIME": millis(slack::LONGEST_LIFETIME),
                "MOST_ANSWER_BYTES": slack::MOST_ANSWER_BYTES,
                "MOST_CODE": lunarlight_slack::MOST_CODE,
                "OPEN": slack::OPEN,
                "REFUSED": lunarlight_slack::TOKEN,
                "RENEW_BEFORE": millis(slack::RENEW_BEFORE),
                "SHORTEST_LIFETIME": millis(slack::SHORTEST_LIFETIME),
            },
        }))
        .unwrap();
}
