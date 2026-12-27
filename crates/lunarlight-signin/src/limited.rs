//! What is asked of one address, one account or one client held to a
//! limit of `store`'s.
//!
//! A limit counts by a subject, and a subject here is the SHA-256 of what
//! it stands for, marked with the kind of thing it is: a limit's key holds
//! no address of a person or of a client, and an address is counted apart
//! from an account or a client whose name reads as one.

use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_store::{FailedKind, Kv, Limit, Limiter, Rate, RecordError};
use lunarlight_token::Hash;

use crate::kind;
use crate::refused::{SignInRefusal, stored};

/// One more counted against each limit of `chain`, by the subject beside
/// it, in `kv` below `below` and by `clock`.
///
/// A count the store could not keep lets nothing through: a limit that
/// opens where its store is down is none to whoever can bring the store
/// down.
///
/// # Errors
///
/// [`SignInRefusal::Throttled`] past a limit, and [`SignInRefusal::Store`]
/// where the store did not answer or keeps no count at a limit's key.
pub(crate) async fn held<K, C>(
    kv: &K,
    clock: &C,
    below: &[String],
    chain: &[(&Limit, &str)],
) -> Result<(), SignInRefusal>
where
    K: Kv + ?Sized,
    C: Clock + ?Sized,
{
    let limiter = Limiter::new(kv, clock, below.to_vec());
    match limiter.admit(chain, 1).await {
        Ok(verdict) if verdict.admitted() => Ok(()),
        Ok(verdict) => Err(SignInRefusal::Throttled {
            wait: verdict.wait(),
        }),
        Err(RecordError::Store(error) | RecordError::Unsettled(error)) => Err(stored(&error)),
        // Every try lost to another request that counted first: those
        // are done within the second.
        Err(RecordError::Contended { .. }) => Err(SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(1)),
        }),
        // What is kept at the limit's key is no count of it.
        Err(_) => Err(SignInRefusal::Store {
            failed: FailedKind::Refused,
        }),
    }
}

/// The limit `limit` is, held to `rate`: a limit keeps the name its counts
/// are kept by whatever rate an application sets for it.
pub(crate) fn rated(limit: &Limit, rate: Rate) -> Limit {
    Limit::new(limit.name(), rate)
}

/// What a limit counts the address `name` by: the SHA-256 of it, so a
/// limit's key holds no address, marked as an address, so that an account
/// whose subject reads as one is counted apart.
pub(crate) fn by_address(name: &str) -> String {
    Hash::of(&format!("address {name}")).hex()
}

/// What a limit counts the account of `subject` by, as [`by_address`]
/// counts an address.
pub(crate) fn by_subject(subject: &str) -> String {
    Hash::of(&format!("subject {subject}")).hex()
}

/// What a limit counts the client `client` names by, as [`by_address`]
/// counts an address: its address, or the network it is in.
pub(crate) fn by_client(client: &str) -> String {
    Hash::of(&format!("client {client}")).hex()
}

/// Where the limits are kept below `prefix`.
pub(crate) fn below(prefix: &str) -> Vec<String> {
    vec![prefix.to_owned(), kind::LIMIT.to_owned()]
}
