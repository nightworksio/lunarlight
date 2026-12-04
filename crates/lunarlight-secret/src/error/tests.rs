use std::error::Error;

use super::*;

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
    SecretError::Unreadable {
        name: "API_TOKEN".to_owned(),
        path: "/run/secrets/token".to_owned(),
        reason: "permission denied".to_owned(),
    }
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
        "TOKEN is given more than one way, among TOKEN, TOKEN_FILE and the secrets directory; keep one"
    );
    assert_eq!(
        unreadable().to_string(),
        "API_TOKEN is named in /run/secrets/token, which could not be read: permission denied"
    );
}

#[test]
fn each_error_has_a_kind_that_is_the_same_in_every_language() {
    assert_eq!(missing().kind(), "missing");
    assert_eq!(clashing().kind(), "clashing");
    assert_eq!(unreadable().kind(), "unreadable");
}

#[test]
fn each_error_names_the_secret_that_was_asked_for() {
    assert_eq!(missing().name(), "DISCORD_TOKEN");
    assert_eq!(clashing().name(), "TOKEN");
    assert_eq!(unreadable().name(), "API_TOKEN");
}

#[test]
fn it_is_an_error_with_nothing_beneath_it() {
    let error: Box<dyn Error + Send + Sync> = Box::new(missing());
    assert!(error.source().is_none());
    assert_eq!(error.to_string(), missing().to_string());
}
