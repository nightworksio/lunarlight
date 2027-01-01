//! What every key-value store does with several writes made together.
//!
//! A store says by [`Kv::together`] how many writes it makes in one step,
//! and the cases hold it to that: one that says none refuses a batch and
//! keeps nothing of it, and one that says some makes every write of a
//! batch or none, names the write whose key moved, and lets one of
//! several batches that expect the same through. A key a batch only checks
//! is held as one it writes, and is left as it was.

use lunarlight_store::{
    FailedKind, Kv, Stamped, StoreError, Together, Versionstamp, Write, key_held, value_held,
};

use super::bounds::{MOST_TRIED_VALUE, longer, refused_as};
use super::{Failure, RACERS, VALUE, cleared, ensure, made, replaced, under, value};
use crate::conformance::together as joined;

/// How many writes the cases of a whole batch hold: as a record and the two
/// indexes it is found by.
const WHOLE: usize = 3;

/// The most writes a store may make together for the case that gives it
/// one more: past it, a store is taken to make as many as it is given.
const TRIED: usize = 1000;

/// Whether `answered` is a refusal.
fn refused<T>(answered: &Result<T, StoreError>) -> bool {
    matches!(answered, Err(error) if error.failed() == FailedKind::Refused)
}

/// A write that makes `key` with `value`.
fn making(key: &[String], value: &[u8]) -> Write {
    Write::Set {
        key: key.to_vec(),
        value: value.to_vec(),
        expected: None,
    }
}

/// The keys `a`, `b` and `c` under `root`.
fn three(root: &[String]) -> [Vec<String>; 3] {
    ["a", "b", "c"].map(|part| under(root, &[part]))
}

/// The batch the cases of a whole batch write: `a` replaced at `a`, `b`
/// deleted at `b`, and `c` made.
fn batch(keys: &[Vec<String>; 3], a: Versionstamp, b: Versionstamp) -> Vec<Write> {
    let [first, second, third] = keys;
    vec![
        Write::Set {
            key: first.clone(),
            value: VALUE.to_vec(),
            expected: Some(a),
        },
        Write::Delete {
            key: second.clone(),
            expected: b,
        },
        making(third, b"c"),
    ]
}

/// What each of `keys` holds, with its versionstamp.
async fn held<K: Kv>(kv: &K, keys: &[Vec<String>]) -> Result<Vec<Option<Stamped>>, StoreError> {
    let mut held = Vec::with_capacity(keys.len());
    for key in keys {
        held.push(kv.get(key).await?);
    }
    Ok(held)
}

pub(super) async fn a_store_that_writes_nothing_together_refuses_a_batch_and_keeps_none_of_it<
    K: Kv,
>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "batch-refused").await?;
    if kv.together() > 0 {
        return Ok(());
    }
    let key = under(&root, &["a"]);
    let answered = kv.write_together(vec![making(&key, b"a")]).await;
    ensure(
        refused(&answered),
        "a store that writes nothing together did not refuse a batch",
    )?;
    ensure(
        kv.get(&key).await?.is_none(),
        "a store that writes nothing together kept a write of a batch",
    )?;
    let none = kv.write_together(Vec::new()).await?;
    ensure(
        none == Together::Written(Vec::new()),
        "a batch of no writes was not written",
    )
}

/// A store that writes keys together writes a record and the two indexes it
/// is found by in one batch, so it writes three at least.
pub(super) async fn a_batch_is_written_whole<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "batch-whole").await?;
    match kv.together() {
        0 => return Ok(()),
        most if most < WHOLE => {
            return Err(Failure::new(
                "a store that writes keys together writes fewer than three",
            ));
        }
        _ => {}
    }
    let keys = three(&root);
    let [a, b, _] = &keys;
    let a_was = made(kv, a, b"a").await?;
    let b_was = made(kv, b, b"b").await?;
    let answered = kv
        .write_together(batch(&keys, a_was.clone(), b_was))
        .await?;
    let Together::Written(written) = answered else {
        return Err(Failure::new(
            "a batch whose every key was at what it expected was not written",
        ));
    };
    let Ok([Some(a_now), None, Some(c_now)]) = <[Option<Versionstamp>; WHOLE]>::try_from(written)
    else {
        return Err(Failure::new(
            "a batch answered other than a versionstamp for each set and none for each delete",
        ));
    };
    ensure(
        a_now != a_was,
        "a value replaced in a batch kept its versionstamp",
    )?;
    let a_held = Stamped {
        value: VALUE.to_vec(),
        versionstamp: a_now,
    };
    let c_held = Stamped {
        value: b"c".to_vec(),
        versionstamp: c_now,
    };
    ensure(
        held(kv, &keys).await? == [Some(a_held), None, Some(c_held)],
        "the keys of a batch hold other than it wrote, at other versionstamps than it answered",
    )?;
    ensure(
        kv.write_together(Vec::new()).await? == Together::Written(Vec::new()),
        "a batch of no writes was not written",
    )
}

pub(super) async fn a_conflict_on_one_key_leaves_every_key_of_its_batch_untouched<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    if kv.together() < WHOLE {
        return Ok(());
    }
    for place in 0..WHOLE {
        let root = cleared(kv, "batch-moved").await?;
        let keys = three(&root);
        let [a, b, c] = &keys;
        let a_was = made(kv, a, b"a").await?;
        let b_was = made(kv, b, b"b").await?;
        // The key of the write at `place` moves after it was read.
        let _moved = match place {
            0 => replaced(kv, a, b"moved", &a_was).await?,
            1 => replaced(kv, b, b"moved", &b_was).await?,
            _ => made(kv, c, b"made").await?,
        };
        let before = held(kv, &keys).await?;
        let answered = kv.write_together(batch(&keys, a_was, b_was)).await?;
        let moved = keys.get(place).map(|key| Together::Moved {
            place,
            key: key.clone(),
        });
        ensure(
            Some(answered) == moved,
            "a batch did not name the write whose key moved",
        )?;
        ensure(
            held(kv, &keys).await? == before,
            "a batch that moved at one key wrote another",
        )?;
    }
    Ok(())
}

/// A batch that checks `a` at `a_was` and that `b` is absent, and makes `c`.
fn checking(keys: &[Vec<String>; 3], a_was: Versionstamp) -> Vec<Write> {
    let [a, b, c] = keys;
    vec![
        Write::Check {
            key: a.clone(),
            expected: Some(a_was),
        },
        Write::Check {
            key: b.clone(),
            expected: None,
        },
        making(c, b"c"),
    ]
}

/// A batch decided on a value it does not write is wrong once that value
/// moved, so a key that is checked is held as one that is written.
pub(super) async fn a_batch_is_held_to_the_keys_it_only_checks_and_leaves_them<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    if kv.together() < WHOLE {
        return Ok(());
    }
    let root = cleared(kv, "batch-checked").await?;
    let keys = three(&root);
    let [a, b, c] = &keys;
    let a_was = made(kv, a, &VALUE).await?;
    let before = held(kv, &keys).await?;
    let answered = kv.write_together(checking(&keys, a_was.clone())).await?;
    let Together::Written(written) = answered else {
        return Err(Failure::new(
            "a batch whose every key was at what it checked was not written",
        ));
    };
    let after = held(kv, &keys).await?;
    ensure(
        after.get(..2) == before.get(..2),
        "a key that was only checked was written",
    )?;
    let c_now = kv.get(c).await?.map(|stamped| stamped.versionstamp);
    ensure(
        c_now.is_some() && written == [None, None, c_now],
        "a batch answered other than a versionstamp for each set and none for each check",
    )?;
    // Each key that is checked moves in turn: one that is there is replaced
    // and then deleted, and one that is absent is made.
    for (place, replaces) in [(0, true), (0, false), (1, true)] {
        cleared(kv, "batch-checked").await?;
        let a_was = made(kv, a, &VALUE).await?;
        if place == 1 {
            made(kv, b, b"made").await?;
        } else if replaces {
            replaced(kv, a, b"moved", &a_was).await?;
        } else {
            kv.delete_if(a, a_was.clone()).await?;
        }
        let before = held(kv, &keys).await?;
        let writes = checking(&keys, a_was);
        let moved = Together::moved(&writes, place);
        ensure(
            Some(kv.write_together(writes).await?) == moved,
            "a batch did not name the key it checked that moved",
        )?;
        ensure(
            held(kv, &keys).await? == before,
            "a batch that moved at a key it checked wrote another",
        )?;
    }
    Ok(())
}

/// Each of the two would be right alone, and both together are not: each was
/// decided on what the other changes.
pub(super) async fn of_two_batches_that_each_write_what_the_other_checks_one_is_written<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "batch-skew").await?;
    if kv.together() < 2 {
        return Ok(());
    }
    let (a, b) = (under(&root, &["a"]), under(&root, &["b"]));
    let a_was = made(kv, &a, b"1").await?;
    // `a` is there and `b` is absent: one batch checks the one and makes the
    // other, and the other checks that and deletes the first.
    let makes = vec![
        Write::Check {
            key: a.clone(),
            expected: Some(a_was.clone()),
        },
        making(&b, b"1"),
    ];
    let deletes = vec![
        Write::Check {
            key: b.clone(),
            expected: None,
        },
        Write::Delete {
            key: a.clone(),
            expected: a_was,
        },
    ];
    let answers = joined([makes, deletes].map(|batch| kv.write_together(batch))).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won = answers
        .iter()
        .filter(|answered| matches!(answered, Together::Written(_)))
        .count();
    ensure(won == 1, "other than one of them was written")?;
    let there = (
        value(kv, &a).await?.is_some(),
        value(kv, &b).await?.is_some(),
    );
    ensure(
        there.0 == there.1,
        "the keys hold what both of the batches wrote, or neither",
    )
}

pub(super) async fn a_batch_writes_each_key_once<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "batch-twice").await?;
    if kv.together() == 0 {
        return Ok(());
    }
    let key = under(&root, &["a"]);
    let twice = vec![making(&key, b"one"), making(&key, b"other")];
    ensure(
        refused(&kv.write_together(twice).await),
        "a batch that writes a key twice was not refused",
    )?;
    ensure(
        kv.get(&key).await?.is_none(),
        "a batch that writes a key twice kept a write",
    )
}

pub(super) async fn a_batch_of_more_writes_than_the_store_makes_together_is_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "batch-more").await?;
    let most = kv.together();
    if most == 0 || most > TRIED {
        return Ok(());
    }
    let keys = (0..=most).map(|number| under(&root, &[number.to_string().as_str()]));
    let writes = keys.map(|key| making(&key, b"1")).collect();
    ensure(
        refused(&kv.write_together(writes).await),
        "a batch of more writes than the store makes together was not refused",
    )?;
    ensure(
        kv.list(&root).await?.is_empty(),
        "a batch of more writes than the store makes together kept a write",
    )
}

/// A batch is no way round the bounds of one write: a write past them is
/// refused as it would be alone, and no other write of its batch is made.
pub(super) async fn a_batch_is_held_to_the_most_bytes_of_a_key_and_of_a_value<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "batch-held").await?;
    if kv.together() <= 1 {
        return Ok(());
    }
    let (kept, other) = (under(&root, &["a"]), under(&root, &["b"]));
    let (most_key, most_value) = (kv.most_key(), kv.most_value());
    let longer = longer(kv, &root).await?;
    let mut past = vec![(making(&longer, b"b"), key_held(&longer, most_key))];
    if most_value <= MOST_TRIED_VALUE {
        let larger = vec![0xa5; most_value.saturating_add(1)];
        past.push((making(&other, &larger), value_held(&larger, most_value)));
    }
    for (write, bound) in past {
        let answered = kv.write_together(vec![making(&kept, b"a"), write]).await;
        ensure(
            refused_as(answered, bound.err().as_ref()),
            "a batch of a key or a value past its bound was written, or refused in other words",
        )?;
        ensure(
            kv.get(&kept).await?.is_none(),
            "a batch of a key or a value past its bound kept a write",
        )?;
    }
    // A delete is of a key of any length, and nothing is at this one.
    let deleted = Write::Delete {
        key: longer.clone(),
        expected: made(kv, &other, b"b").await?,
    };
    let answered = kv
        .write_together(vec![making(&kept, b"a"), deleted])
        .await?;
    ensure(
        answered
            == Together::Moved {
                place: 1,
                key: longer,
            }
            && kv.get(&kept).await?.is_none(),
        "a batch that deletes a longer key, with nothing at it, did not name it as moved",
    )
}

pub(super) async fn of_batches_that_expect_the_same_one_is_written<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "batch-race").await?;
    if kv.together() < 2 {
        return Ok(());
    }
    let (a, b) = (under(&root, &["a"]), under(&root, &["b"]));
    let a_was = made(kv, &a, b"a").await?;
    let b_was = made(kv, &b, b"b").await?;
    let racers = (0..RACERS).map(|racer| {
        let both = [(&a, &a_was), (&b, &b_was)].map(|(key, was)| Write::Set {
            key: key.clone(),
            value: vec![racer],
            expected: Some(was.clone()),
        });
        kv.write_together(both.into())
    });
    let answers = joined(racers).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won: Vec<u8> = (0..RACERS)
        .zip(&answers)
        .filter(|(_, answered)| matches!(answered, Together::Written(_)))
        .map(|(racer, _)| racer)
        .collect();
    let &[winner] = won.as_slice() else {
        return Err(Failure::new("other than one of them was written"));
    };
    let both = (value(kv, &a).await?, value(kv, &b).await?);
    ensure(
        both == (Some(vec![winner]), Some(vec![winner])),
        "the keys of a batch hold what more than one batch wrote",
    )
}
