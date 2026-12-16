use super::*;

const ADDRESS: &str = "postgres://db.example/notes";

fn named(address: &str) -> Secret<String> {
    Secret::named_if(Some("DATABASE_URL"), address)
}

#[test]
fn a_server_is_held_to_tls_and_keeps_the_name_of_its_address() {
    let server = SpinPostgres::new(&named(ADDRESS));
    assert_eq!(
        server.address.expose(),
        "postgres://db.example/notes?sslmode=require"
    );
    assert_eq!(server.address.name(), Some("DATABASE_URL"));
    assert_eq!(server.roots, None);
}

#[test]
fn a_server_within_its_timeouts_writes_them_into_its_address() {
    let server = SpinPostgres::new(&named(ADDRESS))
        .trusting("roots")
        .within(Duration::from_millis(1_500), Duration::from_micros(2_500))
        .unwrap();
    assert_eq!(
        server.address.expose(),
        "postgres://db.example/notes?sslmode=require&connect_timeout=2&options=-c%20statement_timeout%3D3"
    );
    assert_eq!(server.address.name(), Some("DATABASE_URL"));
    assert_eq!(server.roots.as_deref(), Some("roots"));
}

#[test]
fn a_timeout_of_no_time_or_past_what_postgres_holds_is_refused() {
    let past = MOST_TIMEOUT + Duration::from_millis(1);
    for (connect, statement) in [
        (Duration::ZERO, Duration::from_secs(1)),
        (Duration::from_secs(1), Duration::ZERO),
        (past, Duration::from_secs(1)),
        (Duration::from_secs(1), past),
    ] {
        let server = SpinPostgres::new(&named(ADDRESS));
        assert!(
            server.within(connect, statement).is_err(),
            "{connect:?} {statement:?}"
        );
    }
}

#[test]
fn a_server_shows_nothing_of_its_address() {
    let server = SpinPostgres::new(&named("postgres://user:hunter2@db.example/notes"));
    assert_eq!(format!("{server:?}"), "SpinPostgres { .. }");
}
