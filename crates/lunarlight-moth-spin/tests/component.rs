//! A small application served by two instances of Spin at once, with its
//! queue consumed and its job run from Spin's cron trigger; and the shared
//! suite every host is held to, asked of its application served in Spin.

use lunarlight_testkit::hosted::Unconforming;

/// Serves the application in Spin over `database`: `postgres` for the
/// server at the address `LUNARLIGHT_TEST_POSTGRES` holds, which CI's
/// Postgres service is, and any other word for Spin's own SQLite.
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in Spin"
)]
fn served_over(database: &str) -> Result<(), Unconforming> {
    lunarlight_testkit::conforms_in_node!("tests/spin.mjs", env!("CARGO_TARGET_TMPDIR"), database)
}

#[test]
#[ignore = "it needs node, spin and its cron trigger"]
fn an_application_is_served_and_ticked_in_spin_over_its_sqlite() {
    served_over("sqlite").unwrap();
}

#[test]
#[ignore = "it needs node, spin, its cron trigger and a Postgres server"]
fn an_application_is_served_and_ticked_in_spin_over_postgres() {
    served_over("postgres").unwrap();
}

#[test]
#[ignore = "it needs node and spin"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in Spin"
)]
fn the_shared_suite_is_answered_by_a_component_in_spin() {
    lunarlight_testkit::conforms_in_node!("tests/conformance.mjs", env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
}
