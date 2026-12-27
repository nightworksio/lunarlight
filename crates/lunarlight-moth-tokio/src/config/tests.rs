use std::path::Path;

use lunarlight_http::proxy::Forwarding;
use lunarlight_testkit::answered;

use super::*;
use crate::listen::{LISTEN, PORT};
use crate::proxies::{FORWARDED_HEADER, TRUSTED_PROXIES};
use crate::testing::set;

/// The configuration of an environment of `variables`, or why it is none.
fn read(variables: &[(&str, &str)]) -> Result<Config, String> {
    let read = answered(Config::from_secrets(&set(variables))).unwrap();
    read.map_err(|refused| refused.to_string())
}

/// The backend `address` names.
fn backend(address: &str) -> Result<Backend, Unaddressed> {
    Backend::from_address(Secret::named(DATABASE_URL, address))
}

#[test]
fn a_process_listens_on_this_machine_alone_unless_it_is_told() {
    let config = Config::new(Backend::Memory);
    assert_eq!(config.listen.to_string(), "127.0.0.1:8080");
    assert_eq!(config.egress, Policy::default());
    assert_eq!(config.grace, Duration::from_secs(20));
    assert_eq!(config.polling, Polling::new());
    assert_eq!(config.connections, Connections::new());
    assert_eq!(config.proxies, None);
    assert_eq!(Polling::default(), Polling::new());
    assert_eq!(Polling::new().pause, Duration::from_secs(1));
    assert_eq!(Polling::new().visibility, Duration::from_secs(300));
    assert_eq!(Polling::new().batch, 10);
    assert_eq!(Polling::new().remembered, Duration::from_hours(24));
}

#[test]
fn an_environment_names_the_database_and_where_to_listen() {
    let config = read(&[(DATABASE_URL, "sqlite::memory:")]).unwrap();
    assert!(matches!(config.backend, Backend::Memory));
    assert_eq!(config.listen.to_string(), "127.0.0.1:8080");

    let config = read(&[(DATABASE_URL, "sqlite::memory:"), (PORT, "3000")]).unwrap();
    assert_eq!(config.listen.to_string(), "0.0.0.0:3000");

    let both = [
        (DATABASE_URL, "sqlite::memory:"),
        (LISTEN, "[::1]:4000"),
        (PORT, "3000"),
    ];
    assert_eq!(read(&both).unwrap().listen.to_string(), "[::1]:4000");
}

#[test]
fn an_environment_names_the_proxies_in_front_of_the_process() {
    let set = [
        (DATABASE_URL, "sqlite::memory:"),
        (TRUSTED_PROXIES, "10.0.0.0/8"),
        (FORWARDED_HEADER, "X-Forwarded-For"),
    ];
    let range = "10.0.0.0/8".parse().unwrap();
    let proxies = TrustedProxies::new(Forwarding::XForwardedFor, [range]).unwrap();
    assert_eq!(read(&set).unwrap().proxies, Some(proxies));
    let refused = read(&set[..2]).unwrap_err();
    assert_eq!(
        refused,
        "1 setting cannot be used: FORWARDED_HEADER is missing"
    );
}

#[test]
fn every_setting_that_cannot_be_used_is_told_at_once_and_none_by_its_value() {
    let refused = read(&[(LISTEN, "localhost"), (TRUSTED_PROXIES, "10.0.0.0/8")]);
    assert_eq!(
        refused.unwrap_err(),
        "3 settings cannot be used: DATABASE_URL is missing; \
         LISTEN is not an address and a port, such as 127.0.0.1:8080; \
         FORWARDED_HEADER is missing"
    );
    let refused = read(&[(DATABASE_URL, "mysql://root:hunter2@db/app")]).unwrap_err();
    let expects = Backend::expects();
    assert_eq!(
        refused,
        format!("1 setting cannot be used: DATABASE_URL is not {expects}")
    );
}

#[test]
fn a_postgres_address_is_kept_as_a_secret() {
    for address in [
        "postgres://moth:hunter2@db/moth",
        "postgresql://moth:hunter2@db/moth",
    ] {
        let Ok(Backend::Postgres {
            address: kept,
            options,
        }) = backend(address)
        else {
            panic!("{address} names a Postgres server");
        };
        assert_eq!(kept.expose(), address);
        assert_eq!(options, Options::default());
    }
    let config = Config::new(backend("postgres://moth:hunter2@db/moth").unwrap());
    let shown = format!("{config:?}");
    assert!(shown.contains("[REDACTED:DATABASE_URL]"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn a_sqlite_address_names_its_file() {
    for (address, path) in [
        ("sqlite:app.db", "app.db"),
        ("sqlite:data/app.db", "data/app.db"),
        ("sqlite://data/app.db", "data/app.db"),
        ("sqlite:///var/lib/app.db", "/var/lib/app.db"),
    ] {
        let Ok(Backend::Sqlite { path: named, busy }) = backend(address) else {
            panic!("{address} names a SQLite file");
        };
        assert_eq!(named, Path::new(path));
        assert_eq!(busy, Duration::from_secs(5));
    }
    assert!(matches!(backend("sqlite::memory:"), Ok(Backend::Memory)));
}

#[test]
fn an_address_of_no_database_this_host_opens_is_refused_and_not_quoted() {
    for (address, why) in [
        ("mysql://root:hunter2@db/app", Unaddressed::Unknown),
        ("postgres:db", Unaddressed::Unknown),
        ("sqlite:", Unaddressed::NoPath),
        ("sqlite://", Unaddressed::NoPath),
        (
            "sqlite:app.db?mode=ro&password=hunter2",
            Unaddressed::Options,
        ),
    ] {
        let refused = backend(address).unwrap_err();
        assert_eq!(refused, why);
        assert!(!refused.to_string().contains("hunter2"));
    }
}
