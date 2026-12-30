//! The longest key and the largest value a store keeps, and one past each.
//!
//! A program that runs over one store is run over another, so each holds a
//! key to the one bound it says and refuses one past it in the one sentence
//! of [`key_held`], whatever its database would have said. A value is held
//! to the store's own number, which it says too.

use lunarlight_store::{Kv, StoreError, key_bytes, key_held, value_held};

use super::{Failure, cleared, ensure, made, under, value};

/// The largest value a case writes. A store that keeps more, such as one in
/// memory or a SQL database's, is held to its number by its own tests: a
/// value as large would take more than a run has.
pub(super) const MOST_TRIED_VALUE: usize = 4 * 1024 * 1024;

/// A byte no store writes as it is, so a store that escapes the parts of a
/// key writes the longest name it may be asked for.
const ESCAPED: &str = ".";

/// Whether `answer` is the refusal `expected`.
pub(super) fn refused_as<T>(answer: Result<T, StoreError>, expected: Option<&StoreError>) -> bool {
    answer.err().as_ref() == expected
}

pub(super) async fn a_key_of_the_most_bytes_is_kept_and_a_longer_one_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "longest").await?;
    let most = kv.most_key();
    // The part that fills the key closes with a byte of its own.
    let taken = key_bytes(&root).saturating_add(1);
    let fill = most
        .checked_sub(taken)
        .ok_or_else(|| Failure::new("it keeps no key as long as the case's own"))?;
    let longest = under(&root, &[ESCAPED.repeat(fill).as_str()]);
    let longer = under(&root, &[ESCAPED.repeat(fill.saturating_add(1)).as_str()]);
    let versionstamp = made(kv, &longest, b"longest").await?;
    ensure(
        value(kv, &longest).await?.as_deref() == Some(b"longest"),
        "a key of the most bytes it keeps was not read back",
    )?;
    let expected = key_held(&longer, most).err();
    let expected = expected.as_ref();
    ensure(
        refused_as(kv.get(&longer).await, expected),
        "a key longer than it keeps was read, or refused in other words",
    )?;
    ensure(
        refused_as(kv.set_if(&longer, b"longer".to_vec(), None).await, expected),
        "a key longer than it keeps was written, or refused in other words",
    )?;
    ensure(
        refused_as(kv.delete_if(&longer, versionstamp.clone()).await, expected),
        "a key longer than it keeps was deleted, or refused in other words",
    )?;
    ensure(
        kv.delete_if(&longest, versionstamp).await?,
        "a key of the most bytes it keeps was not deleted",
    )
}

pub(super) async fn a_value_of_the_most_bytes_is_kept_and_a_larger_one_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let key = cleared(kv, "largest").await?;
    let most = kv.most_value();
    if most > MOST_TRIED_VALUE {
        return Ok(());
    }
    let largest = vec![0xa5; most];
    let versionstamp = made(kv, &key, &largest).await?;
    ensure(
        value(kv, &key).await?.as_deref() == Some(largest.as_slice()),
        "a value of the most bytes it keeps was not read back whole",
    )?;
    let larger = vec![0xa5; most.saturating_add(1)];
    let expected = value_held(&larger, most).err();
    let expected = expected.as_ref();
    // The bound is told before the versionstamp is looked at, whichever
    // the write is held to.
    for held_to in [Some(versionstamp.clone()), None] {
        ensure(
            refused_as(kv.set_if(&key, larger.clone(), held_to).await, expected),
            "a value larger than it keeps was written, or refused in other words",
        )?;
    }
    ensure(
        value(kv, &key).await?.as_deref() == Some(largest.as_slice()),
        "a value it refused took the place of the one it held",
    )?;
    kv.delete_if(&key, versionstamp).await?;
    Ok(())
}
