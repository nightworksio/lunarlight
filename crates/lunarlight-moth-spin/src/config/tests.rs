use lunarlight_secret::EnvSecrets;
use lunarlight_testkit::answered;

use super::*;

/// The configuration of a component whose environment is `vars`.
fn configured(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let vars = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
    answered(Config::from_secrets(&EnvSecrets::from_vars(vars))).unwrap()
}

/// `text` as the secret `DATABASE_URL` holds it.
fn address(text: &str) -> Secret<String> {
    Secret::named(DATABASE_URL, text)
}

#[test]
fn a_component_told_no_database_is_refused_by_the_name_of_what_it_was_not_told() {
    // A variable set to nothing is not set.
    let none: &[(&str, &str)] = &[];
    for vars in [none, &[("DATABASE_URL", "")]] {
        let refused = configured(vars).unwrap_err();
        assert_eq!(refused.kind(), "unread");
        let missing = SecretError::Missing {
            name: "DATABASE_URL".to_owned(),
        };
        assert_eq!(refused, ConfigError::Unread(missing));
    }
}

#[test]
fn spin_s_own_sqlite_is_named_as_any_database_is() {
    let config = configured(&[("DATABASE_URL", "sqlite:default")]).unwrap();
    assert_eq!(
        config.backend,
        Backend::Sqlite {
            label: "default".to_owned(),
            busy: Duration::from_secs(5),
        }
    );
    assert_eq!(config.polling, Polling::new());
}

#[test]
fn the_database_is_the_one_its_address_names() {
    let config = configured(&[("DATABASE_URL", "sqlite:notes")]).unwrap();
    assert_eq!(config.backend, Backend::sqlite("notes"));
    let url = "postgres://app:hunter2@db.example/app";
    let config = configured(&[("DATABASE_URL", url)]).unwrap();
    assert_eq!(
        config.backend,
        Backend::Postgres {
            address: address(url),
            roots: None,
        }
    );
    let url = "postgresql://db.example/app";
    assert_eq!(
        Backend::from_address(address(url)),
        Ok(Backend::Postgres {
            address: address(url),
            roots: None,
        })
    );
}

#[test]
fn an_address_of_no_database_this_host_opens_is_refused_by_its_name_alone() {
    let url = "mysql://app:hunter2@db.example/app";
    let refused = configured(&[("DATABASE_URL", url)]).unwrap_err();
    assert_eq!(
        refused,
        ConfigError::Unaddressed {
            address: "[REDACTED:DATABASE_URL]".to_owned(),
            why: Unaddressed::Unknown,
        }
    );
    assert_eq!(refused.kind(), "unaddressed");
    assert_eq!(
        refused.to_string(),
        "[REDACTED:DATABASE_URL] names no database this host opens: it begins postgres://, postgresql:// or sqlite:"
    );
    assert!(std::error::Error::source(&refused).is_none());
    let refused = Backend::from_address(address("sqlite:")).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "[REDACTED:DATABASE_URL] names no SQLite database: sqlite: is followed by its path or its label"
    );
    assert!(!format!("{refused:?}").contains("sqlite:\""));
    for (text, why) in [
        ("sqlite::memory:", Unaddressed::Memory),
        ("sqlite:notes?mode=ro", Unaddressed::Options),
    ] {
        let refused = Backend::from_address(address(text)).unwrap_err();
        assert_eq!(
            refused,
            ConfigError::Unaddressed {
                address: "[REDACTED:DATABASE_URL]".to_owned(),
                why,
            }
        );
    }
    assert_eq!(
        Backend::from_address(address("sqlite://notes")),
        Ok(Backend::sqlite("notes"))
    );
}

#[test]
fn an_address_that_cannot_be_read_fails_the_configuration_with_the_secret_s_error() {
    let both = [("DATABASE_URL", "sqlite:a"), ("DATABASE_URL_FILE", "/a")];
    let refused = configured(&both).unwrap_err();
    let clashing = SecretError::Clashing {
        name: "DATABASE_URL".to_owned(),
    };
    assert_eq!(refused, ConfigError::Unread(clashing.clone()));
    assert_eq!(refused.kind(), "unread");
    assert_eq!(refused.to_string(), clashing.to_string());
    let source = std::error::Error::source(&refused).unwrap();
    assert_eq!(source.to_string(), clashing.to_string());
}

#[test]
fn a_configuration_s_fields_are_set_after_it_is_made() {
    let mut config = Config::new(Backend::sqlite("default"));
    config.polling.rounds = 1;
    config.polling.batch = 50;
    assert_eq!(config.polling.rounds, 1);
    assert_eq!(config.polling.batch, 50);
    assert_eq!(config.polling.visibility, Duration::from_secs(300));
    assert_eq!(Polling::default(), Polling::new());
    assert_eq!(Polling::new().batch, 10);
    assert_eq!(Polling::new().rounds, 5);
}

#[test]
fn a_configuration_shows_no_address() {
    let url = "postgres://app:hunter2@db.example/app";
    let config = configured(&[("DATABASE_URL", url)]).unwrap();
    assert_eq!(
        format!("{config:?}"),
        "Config { backend: Postgres { address: [REDACTED:DATABASE_URL], roots: None }, polling: Polling { visibility: 300s, batch: 10, rounds: 5 } }"
    );
    let config = configured(&[("DATABASE_URL", "sqlite:default")]).unwrap();
    assert_eq!(
        format!("{config:?}"),
        "Config { backend: Sqlite { label: \"default\", busy: 5s }, polling: Polling { visibility: 300s, batch: 10, rounds: 5 } }"
    );
}
