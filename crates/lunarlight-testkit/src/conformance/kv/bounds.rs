//! The longest key and the largest value a store keeps, and one past each.
//!
//! A program that runs over one store is run over another, so each holds a
//! key it writes to the one bound it says and refuses one past it in the one
//! sentence of [`key_held`], whatever its database would have said. A value is
//! held to the store's own number, which it says too.
//!
//! A key that is read or deleted is of any length: a record under a longer one
//! has to be read, moved and deleted once. [`reads_a_longer_key`] holds a store
//! to that with such a record, which a test lays there past the port.

use lunarlight_store::{Kv, StoreError, Together, Write, key_bytes, key_held, value_held};

use super::{Failure, cleared, ensure, key, made, under, value};

/// The largest value a case writes, 4 MiB. A store that keeps more, such as one in
/// memory or a SQL database's, is held to its number by its own tests: a
/// value as large would take more than a run has.
const MOST_TRIED_VALUE: usize = 4_194_304;

/// Whether a case writes a value of `most` bytes, and one of a byte more.
pub(super) const fn tried(most: usize) -> bool {
    most <= MOST_TRIED_VALUE
}

/// A byte no store writes as it is, so a store that escapes the parts of a
/// key writes the longest name it may be asked for.
const ESCAPED: &str = ".";

/// Whether `answer` is the refusal `expected`.
pub(super) fn refused_as<T>(answer: Result<T, StoreError>, expected: Option<&StoreError>) -> bool {
    answer.err().as_ref() == expected
}

/// The shortest key under `root` of more than the most bytes `kv` keeps that it
/// says it does not write: a byte more than the most, but of a store whose host
/// counts the bytes of a key's name. None it says it writes is passed over
/// unseen: each is written and read back.
pub(super) async fn longer<K: Kv>(kv: &K, root: &[String]) -> Result<Vec<String>, Failure> {
    let most = kv.most_key();
    // The part that fills the key closes with a byte of its own.
    let taken = key_bytes(root).saturating_add(1);
    let mut fill = most
        .checked_sub(taken)
        .ok_or_else(|| Failure::new("it keeps no key as long as the case's own"))?
        .saturating_add(1);
    let mut longer = under(root, &[ESCAPED.repeat(fill).as_str()]);
    while kv.keeps(&longer).is_ok() {
        let versionstamp = made(kv, &longer, b"longer").await?;
        ensure(
            value(kv, &longer).await?.as_deref() == Some(b"longer"),
            "a key it says it writes was not read back",
        )?;
        kv.delete_if(&longer, versionstamp).await?;
        fill = fill.saturating_mul(2);
        longer = under(root, &[ESCAPED.repeat(fill).as_str()]);
    }
    Ok(longer)
}

pub(super) async fn a_key_of_the_most_bytes_is_kept_and_no_longer_one_written<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "longest").await?;
    let most = kv.most_key();
    let fill = most
        .checked_sub(key_bytes(&root).saturating_add(1))
        .ok_or_else(|| Failure::new("it keeps no key as long as the case's own"))?;
    let longest = under(&root, &[ESCAPED.repeat(fill).as_str()]);
    ensure(
        kv.keeps(&longest).is_ok(),
        "it says it does not write a key of the most bytes it keeps",
    )?;
    let versionstamp = made(kv, &longest, b"longest").await?;
    ensure(
        value(kv, &longest).await?.as_deref() == Some(b"longest"),
        "a key of the most bytes it keeps was not read back",
    )?;
    let longer = longer(kv, &root).await?;
    let expected = key_held(&longer, most).err();
    let expected = expected.as_ref();
    ensure(
        refused_as(kv.keeps(&longer), expected),
        "a key longer than it writes is refused in other words where it is asked of it",
    )?;
    for held_to in [None, Some(versionstamp.clone())] {
        ensure(
            refused_as(
                kv.set_if(&longer, b"longer".to_vec(), held_to).await,
                expected,
            ),
            "a key longer than it keeps was written, or refused in other words",
        )?;
    }
    ensure(
        kv.get(&longer).await?.is_none(),
        "a key longer than it keeps holds what was refused",
    )?;
    ensure(
        !kv.delete_if(&longer, versionstamp.clone()).await?,
        "a key longer than it keeps, with nothing at it, was deleted",
    )?;
    ensure(
        kv.list(&longer).await?.is_empty() && kv.keys(&longer).await?.is_empty(),
        "something is under a key longer than it keeps",
    )?;
    ensure(
        kv.delete_if(&longest, versionstamp).await?,
        "a key of the most bytes it keeps was not deleted",
    )
}

/// What every [`Kv`] does of a record under a key longer than it writes: it
/// reads it, lists it, refuses to write it again, moves it to a shorter key in
/// one batch where it writes keys together, and deletes it.
///
/// A test lays `value` at `longer` past the port, as a program before the bound
/// stood or another program left it there, and hands the store over. The record
/// is gone once it passes.
///
/// # Errors
///
/// What the store did otherwise.
pub async fn reads_a_longer_key<K: Kv>(
    kv: &K,
    longer: &[String],
    value: &[u8],
) -> Result<(), Failure> {
    let most = kv.most_key();
    let expected = key_held(longer, most).err();
    let parted = longer.split_last().map(|(_, prefix)| prefix);
    let (Some(_), Some(prefix)) = (&expected, parted) else {
        return Err(Failure::new("the record is under a key the store writes"));
    };
    let Some(held) = kv.get(longer).await? else {
        return Err(Failure::new("a record under a longer key was not read"));
    };
    ensure(
        held.value == value,
        "a record under a longer key was read as another",
    )?;
    let listed = kv.list(prefix).await?;
    ensure(
        listed
            .iter()
            .any(|pair| pair.key == longer && pair.value == value)
            && kv.keys(prefix).await?.iter().any(|key| key == longer),
        "a record under a longer key was not listed",
    )?;
    let written = kv.set_if(longer, b"again".to_vec(), Some(held.versionstamp.clone()));
    ensure(
        refused_as(written.await, expected.as_ref()),
        "a longer key was written again, or refused in other words",
    )?;
    if kv.together() <= 1 {
        return ensure(
            kv.delete_if(longer, held.versionstamp).await? && kv.get(longer).await?.is_none(),
            "a record under a longer key was not deleted",
        );
    }
    let shorter = key(&["moved"]);
    if let Some(left) = kv.get(&shorter).await? {
        kv.delete_if(&shorter, left.versionstamp).await?;
    }
    let moved = kv.write_together(vec![
        Write::Delete {
            key: longer.to_vec(),
            expected: held.versionstamp,
        },
        Write::Set {
            key: shorter.clone(),
            value: held.value,
            expected: None,
        },
    ]);
    ensure(
        matches!(moved.await?, Together::Written(_)),
        "a record was not moved from a longer key",
    )?;
    let left = kv.get(longer).await?;
    let at = kv.get(&shorter).await?.filter(|held| held.value == value);
    let (None, Some(held)) = (left, at) else {
        return Err(Failure::new(
            "a record moved from a longer key is not at the shorter one alone",
        ));
    };
    kv.delete_if(&shorter, held.versionstamp).await?;
    Ok(())
}

pub(super) async fn a_value_of_the_most_bytes_is_kept_and_a_larger_one_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let key = cleared(kv, "largest").await?;
    let most = kv.most_value();
    if !tried(most) {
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
