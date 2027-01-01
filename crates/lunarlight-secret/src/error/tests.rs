use std::error::Error;

use lunarlight_said::Says as _;

use super::*;
use crate::REDACTED;
use crate::testing::a_credential;

fn missing() -> SecretError {
    SecretError::Missing {
        name: "DISCORD_TOKEN".to_owned(),
    }
}

fn clashing() -> SecretError {
    SecretError::Clashing {
        name: "TOKEN".to_owned(),
    }
}

fn unreadable() -> SecretError {
    SecretError::unreadable("API_TOKEN", "/run/secrets/token", "permission denied")
}

fn unavailable() -> SecretError {
    SecretError::unavailable("VAULT_TOKEN", "the vault did not answer")
}

#[test]
fn a_missing_secret_names_itself_and_the_fix() {
    assert_eq!(
        missing().to_string(),
        "no secret is named DISCORD_TOKEN; set it where this platform keeps secrets"
    );
}

#[test]
fn a_clashing_or_unreadable_secret_names_itself_and_the_fix() {
    assert_eq!(
        clashing().to_string(),
        "TOKEN is given more than one way, among TOKEN, TOKEN_FILE, the secrets directory and the secret store; keep one"
    );
    assert_eq!(
        unreadable().to_string(),
        "API_TOKEN is named in /run/secrets/token, which could not be read: permission denied"
    );
}

#[test]
fn a_secret_its_store_could_not_read_names_itself_and_the_store_s_reason() {
    assert_eq!(
        unavailable(),
        SecretError::Unavailable {
            name: "VAULT_TOKEN".to_owned(),
            reason: Quoted::new("the vault did not answer"),
        }
    );
    assert_eq!(
        unavailable().to_string(),
        "VAULT_TOKEN could not be read where this platform keeps secrets: the vault did not answer"
    );
}

#[test]
fn a_credential_a_store_or_a_system_quotes_in_its_reason_is_withheld() {
    let credential = a_credential();
    let quoted = format!(
        "403 for https://vault.example/v1/secret?token={credential}\nretry with password={credential}"
    );
    for error in [
        SecretError::unavailable(String::from("VAULT_TOKEN"), &quoted),
        SecretError::unreadable("VAULT_TOKEN", "/run/secrets/token", &quoted),
    ] {
        for shown in [error.to_string(), format!("{error:?}")] {
            assert!(!shown.contains(&credential), "{shown}");
        }
        let (SecretError::Unavailable { reason, .. } | SecretError::Unreadable { reason, .. }) =
            &error
        else {
            panic!("{error:?}");
        };
        assert_eq!(
            reason.as_str(),
            format!(
                "403 for https://vault.example/v1/secret?{REDACTED}\nretry with password={REDACTED}"
            )
        );
    }
}

#[test]
fn each_error_has_a_kind_that_is_the_same_in_every_language() {
    assert_eq!(missing().kind(), "missing");
    assert_eq!(clashing().kind(), "clashing");
    assert_eq!(unreadable().kind(), "unreadable");
    assert_eq!(unavailable().kind(), "unavailable");
}

#[test]
fn each_error_names_the_secret_that_was_asked_for() {
    assert_eq!(missing().name(), "DISCORD_TOKEN");
    assert_eq!(clashing().name(), "TOKEN");
    assert_eq!(unreadable().name(), "API_TOKEN");
    assert_eq!(unavailable().name(), "VAULT_TOKEN");
}

#[test]
fn it_is_an_error_with_nothing_beneath_it() {
    let error: Box<dyn Error + Send + Sync> = Box::new(missing());
    assert!(error.source().is_none());
    assert_eq!(error.to_string(), missing().to_string());
}

/// The path and the words of a system or a store are for whoever runs the
/// program, and the name for whoever reads what it says.
#[test]
fn what_is_said_names_the_secret_and_keeps_the_rest() {
    assert_eq!(
        unreadable().said().json(),
        r#"{"id":"secret.unread.unreadable","arguments":{"name":"API_TOKEN","path":null,"reason":null}}"#
    );
    assert_eq!(
        unavailable().said().json(),
        r#"{"id":"secret.unread.unavailable","arguments":{"name":"VAULT_TOKEN","reason":null}}"#
    );
}
