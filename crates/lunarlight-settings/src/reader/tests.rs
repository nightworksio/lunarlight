use std::future::{Future, ready};

use lunarlight_secret::EnvSecrets;
use lunarlight_testkit::{answered, sendable};

use super::*;

fn set(vars: &[(&str, &str)]) -> EnvSecrets {
    let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    EnvSecrets::from_vars(vars.iter().map(owned))
}

/// What `asked` answers, which waits for nothing.
fn now<F: Future + Send>(asked: F) -> F::Output {
    answered(sendable(asked)).unwrap()
}

/// The names of the faults of `error`, each with its kind.
fn told(error: &Error) -> Vec<(&str, FaultKind)> {
    let faults = error.faults().iter();
    faults.map(|fault| (fault.name(), fault.kind())).collect()
}

/// A store that answers for no secret, and one that answers an empty one.
struct Answers(fn(&str) -> Result<Secret<String>, SecretError>);

impl Secrets for Answers {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        ready((self.0)(name))
    }
}

#[test]
fn each_setting_is_read_as_its_type() {
    let secrets = set(&[("PORT", "80"), ("KEY", "s3cr3t"), ("REGION", "eu")]);
    let mut from = Reader::new(&secrets);
    assert_eq!(now(from.needed::<u16>("PORT")), Ok(80));
    let key = now(from.needed::<Secret<String>>("KEY")).unwrap();
    assert_eq!((key.name(), key.expose().as_str()), (Some("KEY"), "s3cr3t"));
    assert_eq!(
        now(from.optional::<String>("REGION")),
        Ok(Some("eu".to_owned()))
    );
    assert_eq!(now(from.optional::<String>("ZONE")), Ok(None));
    assert_eq!(now(from.or("PORT", 1_u16)), Ok(80));
    assert_eq!(now(from.or("WORKERS", 4_u8)), Ok(4));
    assert_eq!(from.finish(|| Ok(1)), Ok(1));
}

#[test]
fn a_part_that_is_the_whole_is_read_by_itself_with_every_fault_told() {
    async fn part<S: Secrets + ?Sized>(from: &mut Reader<'_, S>) -> Result<(u16, u8), Fault> {
        let port = from.needed("PORT").await;
        let workers = from.or("WORKERS", 4).await;
        Ok((port?, workers?))
    }
    let secrets = set(&[("PORT", "80")]);
    let read = answered(Reader::whole(&secrets, part)).unwrap();
    assert_eq!(read, Ok((80, 4)));
    let secrets = set(&[("WORKERS", "many")]);
    let refused = answered(Reader::whole(&secrets, part)).unwrap();
    assert_eq!(
        told(&refused.unwrap_err()),
        [("PORT", FaultKind::Missing), ("WORKERS", FaultKind::Wrong)]
    );
}

#[test]
fn every_fault_is_told_at_once_and_none_by_its_value() {
    let secrets = set(&[
        ("PORT", "s3cr3t"),
        ("WORKERS", "s3cr3t"),
        ("DEBUG", "s3cr3t"),
    ]);
    let mut from = Reader::new(&secrets);
    let port = now(from.needed::<u16>("PORT"));
    let key = now(from.needed::<Secret<String>>("KEY"));
    let workers = now(from.or("WORKERS", 4_u8));
    let debug = now(from.optional::<bool>("DEBUG"));
    assert_eq!(port.as_ref().map_err(Fault::name), Err("PORT"));
    let error = from
        .finish(|| Ok((port?, key?, workers?, debug?)))
        .map(|_| ())
        .unwrap_err();
    assert_eq!(
        told(&error),
        [
            ("PORT", FaultKind::Wrong),
            ("KEY", FaultKind::Missing),
            ("WORKERS", FaultKind::Wrong),
            ("DEBUG", FaultKind::Wrong),
        ]
    );
    assert!(!format!("{error} {error:?}").contains("s3cr3t"), "{error}");
}

#[test]
fn a_fault_that_is_passed_over_is_told_all_the_same() {
    let secrets = set(&[("PORT", "many")]);
    let mut from = Reader::new(&secrets);
    let port = now(from.needed::<u16>("PORT")).unwrap_or(80);
    let error = from.finish(|| Ok(port)).unwrap_err();
    assert_eq!(told(&error), [("PORT", FaultKind::Wrong)]);
}

#[test]
fn a_fault_of_another_reader_is_told_beside_its_own() {
    let secrets = set(&[]);
    let mut other = Reader::new(&secrets);
    let theirs = now(other.needed::<u16>("THEIRS"));
    let mut from = Reader::new(&secrets);
    let _ = now(from.needed::<u16>("OURS"));
    let error = from.finish(|| theirs).unwrap_err();
    assert_eq!(
        told(&error),
        [("OURS", FaultKind::Missing), ("THEIRS", FaultKind::Missing)]
    );
}

#[test]
fn a_setting_set_to_nothing_is_not_set() {
    let empty = Answers(|_| Ok(Secret::new(String::new())));
    let mut from = Reader::new(&empty);
    assert_eq!(now(from.optional::<String>("A")), Ok(None));
    assert_eq!(now(from.or("B", 1_u8)), Ok(1));
    let missing = now(from.needed::<String>("C")).unwrap_err();
    assert_eq!(missing.kind(), FaultKind::Missing);
}

#[test]
fn a_store_that_does_not_answer_is_never_passed_over_for_a_default() {
    let silent = Answers(|name| Err(SecretError::unavailable(name, "no answer")));
    let mut from = Reader::new(&silent);
    let kinds = [
        now(from.needed::<u8>("A")).map_err(|fault| fault.kind()),
        now(from.or("B", 1_u8)).map_err(|fault| fault.kind()),
        now(from.optional::<u8>("C"))
            .map(|_| 0)
            .map_err(|fault| fault.kind()),
    ];
    assert_eq!(kinds, [Err(FaultKind::Unavailable); 3]);
    assert_eq!(from.misspelt(), Vec::<Misspelt>::new());
    let error = from.finish(|| Ok(())).unwrap_err();
    assert_eq!(error.faults().len(), 3);
    assert!(
        error
            .faults()
            .iter()
            .all(|fault| fault.unread_for().is_some())
    );
}

#[test]
fn a_missing_setting_names_the_one_that_was_most_likely_meant() {
    let secrets = set(&[("DATABASE_URI", "a"), ("CACHE_URL", "b")]);
    let mut from = Reader::new(&secrets).given(["DATABASE_URI", "CACHE_URL", "PATH"]);
    let database = now(from.needed::<String>("DATABASE_URL"));
    let queue = now(from.needed::<String>("CACHE_URI"));
    let cache = now(from.needed::<String>("CACHE_URL"));
    let far = now(from.needed::<String>("SOMETHING_ELSE"));
    let error = from
        .finish(|| Ok([database?, queue?, cache?, far?]))
        .unwrap_err();
    // `CACHE_URL` is asked for itself, so it was not meant for another.
    let near: Vec<Option<&str>> = error.faults().iter().map(Fault::near).collect();
    assert_eq!(near, [Some("DATABASE_URI"), None, None]);
}

#[test]
fn a_fault_that_is_not_missing_names_no_other() {
    let secrets = set(&[("PORT", "many")]);
    let mut from = Reader::new(&secrets).given(["PORT", "PORTS"]);
    let port = now(from.needed::<u16>("PORT"));
    let error = from.finish(|| port).unwrap_err();
    assert_eq!(error.faults().first().and_then(Fault::near), None);
}

#[test]
fn a_misspelt_setting_with_a_default_is_found() {
    let secrets = set(&[("WORKRES", "9"), ("REGION", "eu")]);
    let mut from = Reader::new(&secrets).given(["WORKRES", "REGION"]);
    let workers = now(from.or("WORKERS", 4_u8)).unwrap();
    assert_eq!(now(from.optional::<u8>("ZONE")), Ok(None));
    assert_eq!(
        now(from.optional::<String>("REGION")),
        Ok(Some("eu".to_owned()))
    );
    let found = from.misspelt();
    let names: Vec<(&str, &str)> = found
        .iter()
        .map(|misspelt| (misspelt.asked(), misspelt.given()))
        .collect();
    assert_eq!(names, [("WORKERS", "WORKRES")]);
    // It stops nothing.
    assert_eq!(from.finish(|| Ok(workers)), Ok(4));
}

#[test]
fn a_rule_over_several_settings_is_a_fault_of_the_application() {
    let secrets = set(&[("TLS_CERT", "cert.pem")]);
    let mut from = Reader::new(&secrets);
    let cert = now(from.optional::<String>("TLS_CERT")).unwrap();
    let key = now(from.optional::<Secret<String>>("TLS_KEY")).unwrap();
    let pair = match (cert, key) {
        (Some(_), None) => Err(from.refuse(
            "TLS_KEY",
            Message::plain("acme.tls_key", "set beside TLS_CERT"),
        )),
        _ => Ok(()),
    };
    let error = from.finish(|| pair).unwrap_err();
    assert_eq!(
        error.to_string(),
        "1 setting cannot be used: TLS_KEY is not set beside TLS_CERT"
    );
}

#[test]
fn a_setting_that_another_needs_is_missing_and_told_as_any_that_is() {
    let secrets = set(&[("USERNAME", "ada"), ("PASSWORDS", "s3cr3t")]);
    let mut from = Reader::new(&secrets).given(["USERNAME", "PASSWORDS"]);
    let username = now(from.optional::<String>("USERNAME")).unwrap();
    let password = now(from.optional::<Secret<String>>("PASSWORD")).unwrap();
    let both = match (username, password) {
        (Some(_), None) => Err(from.missing("PASSWORD")),
        _ => Ok(()),
    };
    assert_eq!(both, Err(Fault::missing("PASSWORD")));
    let error = from.finish(|| both).unwrap_err();
    assert_eq!(
        error.to_string(),
        "1 setting cannot be used: PASSWORD is missing, though PASSWORDS is set"
    );
}
