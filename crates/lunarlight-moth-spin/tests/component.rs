//! A small application served by two instances of Spin at once, with its
//! queue consumed and its job run from Spin's cron trigger.

#[test]
#[ignore = "it needs node, spin and its cron trigger"]
fn an_application_is_served_and_ticked_in_spin_over_its_sqlite() {
    lunarlight_testkit::conforms_in_node!("tests/spin.mjs", env!("CARGO_TARGET_TMPDIR")).unwrap();
}

/// The server is the one at the address `LUNARLIGHT_TEST_POSTGRES` holds,
/// which CI's Postgres service is.
#[test]
#[ignore = "it needs node, spin, its cron trigger and a Postgres server"]
fn an_application_is_served_and_ticked_in_spin_over_postgres() {
    lunarlight_testkit::conforms_in_node!(
        "tests/spin.mjs",
        env!("CARGO_TARGET_TMPDIR"),
        "postgres"
    )
    .unwrap();
}
