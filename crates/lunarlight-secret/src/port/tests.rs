use std::future::{Future, ready};
use std::sync::Arc;

use super::*;
use crate::testing::now;

/// Secrets that answer every name but the empty one with the name's own
/// length, so a test sees which name reached them.
struct Named;

impl Named {
    fn read(name: &str) -> Result<Secret<String>, SecretError> {
        if name.is_empty() {
            Err(SecretError::Missing {
                name: name.to_owned(),
            })
        } else {
            Ok(Secret::named(name, format!("value of {name}")))
        }
    }
}

impl Secrets for Named {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        ready(Self::read(name))
    }
}

type Answer = Result<Secret<String>, SecretError>;

fn found(name: &str) -> Answer {
    Named::read(name)
}

fn missing() -> Answer {
    Named::read("")
}

/// Code generic over the port, as a component is written.
fn asked(secrets: &impl Secrets, name: &str) -> Result<Secret<String>, SecretError> {
    now(secrets.get(name))
}

#[test]
fn the_fake_answers_by_name() {
    assert_eq!(found("K"), Ok(Secret::named("K", "value of K")));
    assert_eq!(
        missing(),
        Err(SecretError::Missing {
            name: String::new()
        })
    );
}

#[test]
fn erased_secrets_read_as_the_secrets_they_erase() {
    let secrets: &dyn DynSecrets = &Named;
    assert_eq!(now(secrets.get_boxed("K")), found("K"));
    assert_eq!(now(secrets.get_boxed("")), missing());
}

#[test]
fn a_trait_object_is_taken_by_code_generic_over_the_port() {
    let borrowed: &dyn DynSecrets = &Named;
    assert_eq!(asked(&borrowed, "BORROWED"), found("BORROWED"));
    assert_eq!(asked(&borrowed, ""), missing());

    let owned: Box<dyn DynSecrets> = Box::new(Named);
    assert_eq!(asked(&owned, "OWNED"), found("OWNED"));
    assert_eq!(asked(&owned, ""), missing());

    let sent: Box<dyn DynSecrets + Send> = Box::new(Named);
    assert_eq!(asked(&sent, "SENT"), found("SENT"));
    assert_eq!(asked(&sent, ""), missing());

    let shared: Arc<dyn DynSecrets + Send> = Arc::new(Named);
    assert_eq!(asked(&shared, "SHARED"), found("SHARED"));
    assert_eq!(asked(&shared, ""), missing());
}

#[test]
fn a_borrowed_an_owned_and_a_shared_port_are_the_port() {
    assert_eq!(asked(&Named, "A"), found("A"));
    assert_eq!(asked(&&Named, "B"), found("B"));
    assert_eq!(asked(&Box::new(Named), "C"), found("C"));
    assert_eq!(asked(&Arc::new(Named), "D"), found("D"));
    assert_eq!(asked(&&Named, ""), missing());
    assert_eq!(asked(&Box::new(Named), ""), missing());
    assert_eq!(asked(&Arc::new(Named), ""), missing());
}

#[test]
fn a_port_and_its_future_cross_threads() {
    fn sent<T: Send>(value: T) -> T {
        value
    }
    let shared: Arc<dyn DynSecrets + Send> = Arc::new(Named);
    let shared = sent(shared);
    assert_eq!(now(sent(shared.get("T"))), found("T"));
    assert_eq!(now(sent(Named.get_boxed("U"))), found("U"));
}
