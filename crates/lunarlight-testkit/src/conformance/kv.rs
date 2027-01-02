//! What every key-value store does.

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use super::{Failure, ensure, together};

mod batches;
mod bounds;
mod pages;
mod records;

use batches::{
    a_batch_is_held_to_the_keys_it_only_checks_and_leaves_them,
    a_batch_is_held_to_the_most_bytes_of_a_key_and_of_a_value, a_batch_is_written_whole,
    a_batch_of_more_writes_than_the_store_makes_together_is_refused, a_batch_writes_each_key_once,
    a_conflict_on_one_key_leaves_every_key_of_its_batch_untouched,
    a_store_that_writes_nothing_together_refuses_a_batch_and_keeps_none_of_it,
    of_batches_that_expect_the_same_one_is_written,
    of_two_batches_that_each_write_what_the_other_checks_one_is_written,
};
pub use bounds::reads_a_longer_key;
use bounds::{
    a_key_of_the_most_bytes_is_kept_and_no_longer_one_written,
    a_value_of_the_most_bytes_is_kept_and_a_larger_one_refused,
};
pub use pages::reads_a_page_alone;
use pages::{
    a_cursor_is_refused_under_another_prefix,
    a_cursor_read_back_from_its_text_goes_on_where_it_stood,
    a_listing_goes_on_whatever_was_deleted_and_made_between_its_pages,
    a_page_tells_keys_apart_whatever_bytes_their_parts_hold,
    a_prefix_with_nothing_under_it_pages_no_key,
    the_pages_of_a_prefix_hold_each_key_under_it_once_whatever_their_size,
};
use records::{
    a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided,
    a_record_left_after_a_write_went_unanswered_is_unsettled_as_it_may_land,
    records_are_changed_together_or_refused_before_anything_is_decided,
};

crate::suite! {
    /// What every [`Kv`] does: it keeps each value at its versionstamp, writes and
    /// deletes only against the versionstamp it was given, never gives one out
    /// again, lets one of several writers win, lists what lies under a prefix
    /// and nothing else, reads the keys it lists apart from their values, and
    /// refuses a key of no parts.
    ///
    /// Its keys are read a page at a time as well: each key under a prefix
    /// once, in one order whatever the size of a page, on past what was
    /// deleted and made between two pages, from a cursor or from its text,
    /// and never from a cursor of another prefix.
    ///
    /// A store that says by [`Kv::together`] that it writes keys together
    /// writes three at least, makes every write of a batch or none, names
    /// the write whose key moved, refuses a batch that writes a key twice
    /// or holds more than it said, and lets one of several batches that
    /// expect the same through. A key a batch only checks is held as one it
    /// writes, and keeps its value and its versionstamp. One that says it
    /// writes none refuses every batch, and keeps nothing of it.
    ///
    /// Three typed records are changed together through
    /// [`Records`](lunarlight_store::Records) over a store that writes three
    /// keys at once, and refused by any other before their change is decided.
    /// So is a list of pairs, by every record of it.
    /// A record whose write went unanswered is not said to be left: the
    /// write still lands at the versionstamp it was made at.
    ///
    /// It keeps a key of the most bytes it says and a value of the most it
    /// says, and refuses to write one past either in the one sentence every
    /// store gives, in a batch as alone. Nothing is at a longer key and nothing
    /// is deleted there, with no error: [`reads_a_longer_key`] holds a store to
    /// what it does where a record is. A store that keeps a value of more than 4 MiB is held to its
    /// number by its own tests.
    ///
    /// Each case keeps to keys under `lunarlight-conformance` and clears them
    /// first, so a store that outlives the run is run again as it is.
    pub fn kv_conformance<K: Kv>:
        a_key_that_was_never_set_is_absent,
        a_value_is_read_back_as_it_was_set,
        a_key_is_made_only_where_there_is_none,
        a_value_is_replaced_only_at_its_versionstamp,
        a_key_is_deleted_only_at_its_versionstamp,
        a_versionstamp_is_never_given_out_again,
        a_prefix_lists_what_lies_under_it_and_nothing_else,
        the_keys_under_a_prefix_are_those_it_lists,
        a_key_is_the_list_of_its_parts,
        a_key_of_no_parts_is_refused,
        of_writers_making_one_key_one_wins,
        of_writers_replacing_one_value_one_wins,
        of_a_write_and_a_delete_at_one_versionstamp_one_wins,
        a_prefix_with_nothing_under_it_pages_no_key,
        the_pages_of_a_prefix_hold_each_key_under_it_once_whatever_their_size,
        a_listing_goes_on_whatever_was_deleted_and_made_between_its_pages,
        a_cursor_read_back_from_its_text_goes_on_where_it_stood,
        a_cursor_is_refused_under_another_prefix,
        a_page_tells_keys_apart_whatever_bytes_their_parts_hold,
        a_store_that_writes_nothing_together_refuses_a_batch_and_keeps_none_of_it,
        a_batch_is_written_whole,
        a_conflict_on_one_key_leaves_every_key_of_its_batch_untouched,
        a_batch_is_held_to_the_keys_it_only_checks_and_leaves_them,
        a_batch_writes_each_key_once,
        a_batch_of_more_writes_than_the_store_makes_together_is_refused,
        a_batch_is_held_to_the_most_bytes_of_a_key_and_of_a_value,
        of_batches_that_expect_the_same_one_is_written,
        of_two_batches_that_each_write_what_the_other_checks_one_is_written,
        records_are_changed_together_or_refused_before_anything_is_decided,
        a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided,
        a_record_left_after_a_write_went_unanswered_is_unsettled_as_it_may_land,
        a_key_of_the_most_bytes_is_kept_and_no_longer_one_written,
        a_value_of_the_most_bytes_is_kept_and_a_larger_one_refused,
}

/// How many writers race for one key.
const RACERS: u8 = 4;

/// A value no text holds, so a store that keeps values as text fails.
const VALUE: [u8; 4] = [0, 0xff, b'\n', 0x80];

/// The key of `parts` under `lunarlight-conformance`, which every case keeps to.
pub(super) fn key(parts: &[&str]) -> Vec<String> {
    std::iter::once("lunarlight-conformance")
        .chain(parts.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// The key of the case `name`, with nothing at it or under it.
pub(super) async fn cleared<K: Kv>(kv: &K, name: &str) -> Result<Vec<String>, StoreError> {
    let root = key(&[name]);
    let mut left: Vec<Vec<String>> = kv
        .list(&root)
        .await?
        .into_iter()
        .map(|pair| pair.key)
        .collect();
    left.push(root.clone());
    for key in left {
        if let Some(stamped) = kv.get(&key).await? {
            kv.delete_if(&key, stamped.versionstamp).await?;
        }
    }
    Ok(root)
}

/// The key of `parts` under `root`.
fn under(root: &[String], parts: &[&str]) -> Vec<String> {
    let parts = parts.iter().map(|part| (*part).to_owned());
    root.iter().cloned().chain(parts).collect()
}

/// Makes `key`, which is absent.
async fn made<K: Kv>(kv: &K, key: &[String], value: &[u8]) -> Result<Versionstamp, Failure> {
    let made = kv.set_if(key, value.to_vec(), None).await?;
    made.ok_or_else(|| Failure::new("a key that is absent was not made"))
}

/// Replaces the value of `key`, which is at `versionstamp`.
async fn replaced<K: Kv>(
    kv: &K,
    key: &[String],
    value: &[u8],
    versionstamp: &Versionstamp,
) -> Result<Versionstamp, Failure> {
    let expected = Some(versionstamp.clone());
    let replaced = kv.set_if(key, value.to_vec(), expected).await?;
    replaced.ok_or_else(|| Failure::new("a value was not replaced at its versionstamp"))
}

async fn value<K: Kv>(kv: &K, key: &[String]) -> Result<Option<Vec<u8>>, StoreError> {
    Ok(kv.get(key).await?.map(|stamped| stamped.value))
}

async fn a_key_that_was_never_set_is_absent<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "absent").await?;
    ensure(kv.get(&key).await?.is_none(), "it was found")?;
    ensure(kv.list(&key).await?.is_empty(), "something is under it")
}

async fn a_value_is_read_back_as_it_was_set<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "value").await?;
    for value in [&VALUE[..], b""] {
        let versionstamp = made(kv, &key, value).await?;
        let set = Stamped {
            value: value.to_vec(),
            versionstamp: versionstamp.clone(),
        };
        ensure(
            kv.get(&key).await? == Some(set),
            "it has another value or another versionstamp than it was set with",
        )?;
        kv.delete_if(&key, versionstamp).await?;
    }
    Ok(())
}

async fn a_key_is_made_only_where_there_is_none<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "made").await?;
    made(kv, &key, b"first").await?;
    ensure(
        kv.set_if(&key, b"second".to_vec(), None).await?.is_none(),
        "a key that holds a value was made again",
    )?;
    ensure(
        value(kv, &key).await?.as_deref() == Some(b"first"),
        "a write that was refused was kept",
    )
}

async fn a_value_is_replaced_only_at_its_versionstamp<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "replaced").await?;
    let first = made(kv, &key, b"first").await?;
    let second = replaced(kv, &key, b"second", &first).await?;
    ensure(
        second != first,
        "a value that was replaced kept its versionstamp",
    )?;
    for stale in [first, Versionstamp("no versionstamp".to_owned())] {
        ensure(
            kv.set_if(&key, b"stale".to_vec(), Some(stale))
                .await?
                .is_none(),
            "a value was replaced at a versionstamp it does not have",
        )?;
    }
    ensure(
        value(kv, &key).await?.as_deref() == Some(b"second"),
        "it does not hold the value that replaced the first",
    )?;
    kv.delete_if(&key, second.clone()).await?;
    ensure(
        kv.set_if(&key, b"gone".to_vec(), Some(second))
            .await?
            .is_none(),
        "a key that is absent was replaced",
    )
}

async fn a_key_is_deleted_only_at_its_versionstamp<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "deleted").await?;
    let first = made(kv, &key, b"first").await?;
    let second = replaced(kv, &key, b"second", &first).await?;
    ensure(
        !kv.delete_if(&key, first).await?,
        "it was deleted at a versionstamp it no longer has",
    )?;
    ensure(
        value(kv, &key).await?.as_deref() == Some(b"second"),
        "a delete that was refused was done",
    )?;
    ensure(
        kv.delete_if(&key, second.clone()).await?,
        "it was not deleted at its versionstamp",
    )?;
    ensure(kv.get(&key).await?.is_none(), "it is still there")?;
    ensure(
        !kv.delete_if(&key, second).await?,
        "a key that is absent was deleted",
    )
}

/// A key deleted and made again is another value. A store that counts from one
/// again would let a writer that read the old one replace the new one unseen.
async fn a_versionstamp_is_never_given_out_again<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "again").await?;
    let first = made(kv, &key, b"first").await?;
    kv.delete_if(&key, first.clone()).await?;
    let again = made(kv, &key, b"again").await?;
    ensure(
        again != first,
        "a key that was made again has its old versionstamp",
    )
}

async fn a_prefix_lists_what_lies_under_it_and_nothing_else<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "listed").await?;
    let expected = [
        Pair {
            key: under(&root, &["a", "1"]),
            value: b"1".to_vec(),
        },
        Pair {
            key: under(&root, &["a", "2", "b"]),
            value: VALUE.to_vec(),
        },
    ];
    for pair in &expected {
        made(kv, &pair.key, &pair.value).await?;
    }
    for beside in [
        under(&root, &["a"]),
        under(&root, &["ab", "1"]),
        under(&root, &["b", "a", "1"]),
    ] {
        made(kv, &beside, b"beside").await?;
    }
    let mut listed = kv.list(&under(&root, &["a"])).await?;
    listed.sort_by(|one, other| one.key.cmp(&other.key));
    ensure(
        listed == expected,
        "what was listed is not every key under the prefix, with its value",
    )?;
    ensure(
        kv.list(&under(&root, &["nowhere"])).await?.is_empty(),
        "a prefix with nothing under it listed a key",
    )
}

/// A store that reads its keys apart from their values reads the ones it lists,
/// in the order it lists them, and no other.
async fn the_keys_under_a_prefix_are_those_it_lists<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "keys").await?;
    let mut expected: Vec<Vec<String>> = [&["a", "1"][..], &["a", "2", "b"], &["a", "3"]]
        .iter()
        .map(|parts| under(&root, parts))
        .collect();
    for key in &expected {
        made(kv, key, &VALUE).await?;
    }
    for beside in [&["a"][..], &["ab", "1"], &["b", "a", "1"]] {
        made(kv, &under(&root, beside), b"beside").await?;
    }
    for prefix in [
        under(&root, &["a"]),
        root.clone(),
        under(&root, &["nowhere"]),
    ] {
        let listed: Vec<Vec<String>> = kv
            .list(&prefix)
            .await?
            .into_iter()
            .map(|pair| pair.key)
            .collect();
        ensure(
            kv.keys(&prefix).await? == listed,
            "the keys under a prefix are not those it lists, in the order it lists them",
        )?;
    }
    let mut keys = kv.keys(&under(&root, &["a"])).await?;
    keys.sort();
    expected.sort();
    ensure(
        keys == expected,
        "the keys under a prefix are not every key under it and nothing else",
    )
}

/// A key is built from a list that may be empty, so a store that held one of
/// no parts would hide in a test what another refuses in production.
async fn a_key_of_no_parts_is_refused<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "partless").await?;
    let versionstamp = made(kv, &key, b"1").await?;
    ensure(kv.get(&[]).await.is_err(), "a key of no parts was read")?;
    let written = kv.set_if(&[], b"1".to_vec(), None).await;
    ensure(written.is_err(), "a key of no parts was written")?;
    let deleted = kv.delete_if(&[], versionstamp).await;
    ensure(deleted.is_err(), "a key of no parts was deleted")
}

/// A store with keys of one text joins the parts, and what it joins them with
/// may be in a part. Two keys that join to the same text are one row, and one
/// customer reads another's.
async fn a_key_is_the_list_of_its_parts<K: Kv>(kv: &K) -> Result<(), Failure> {
    let root = cleared(kv, "parts").await?;
    let keys: Vec<Vec<String>> = [
        &["a", "b"][..],
        &["a/b"],
        &["a:b"],
        &["a.b"],
        &["a\\b"],
        &["a%2Fb"],
        &["a b"],
        &["A", "b"],
        &["\u{e9}"],
    ]
    .iter()
    .map(|parts| under(&root, parts))
    .collect();
    for key in &keys {
        ensure(
            kv.set_if(key, VALUE.to_vec(), None).await?.is_some(),
            "two keys of different parts are one",
        )?;
    }
    let mut listed: Vec<Vec<String>> = kv
        .list(&root)
        .await?
        .into_iter()
        .map(|pair| pair.key)
        .collect();
    let mut keys = keys;
    listed.sort();
    keys.sort();
    ensure(
        listed == keys,
        "a key was listed as other parts than it was set with",
    )
}

/// How many of `answers` are yes, when all of them are answers.
fn won(answers: Vec<Result<bool, StoreError>>) -> Result<usize, StoreError> {
    let answers = answers.into_iter().collect::<Result<Vec<bool>, _>>()?;
    Ok(answers.into_iter().filter(|won| *won).count())
}

/// Whether one of the writers that race to set `key`, whose versionstamp they all
/// read as `expected`, wins, and `key` holds what that one wrote.
async fn raced<K: Kv>(
    kv: &K,
    key: &[String],
    expected: Option<Versionstamp>,
) -> Result<(), Failure> {
    let racers = (0..RACERS).map(|racer| kv.set_if(key, vec![racer], expected.clone()));
    let answers = together(racers).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won: Vec<Stamped> = (0..RACERS)
        .zip(answers)
        .filter_map(|(racer, versionstamp)| {
            Some(Stamped {
                value: vec![racer],
                versionstamp: versionstamp?,
            })
        })
        .collect();
    ensure(won.len() == 1, "other than one of them won")?;
    ensure(
        kv.get(key).await? == won.into_iter().next(),
        "what is there is not what the winner wrote",
    )
}

async fn of_writers_making_one_key_one_wins<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "race-to-make").await?;
    raced(kv, &key, None).await
}

async fn of_writers_replacing_one_value_one_wins<K: Kv>(kv: &K) -> Result<(), Failure> {
    let key = cleared(kv, "race-to-replace").await?;
    let first = made(kv, &key, b"first").await?;
    raced(kv, &key, Some(first)).await
}

async fn of_a_write_and_a_delete_at_one_versionstamp_one_wins<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let key = cleared(kv, "race-to-delete").await?;
    let first = made(kv, &key, b"first").await?;
    let racers = [false, true, false, true].map(|deletes| {
        let (key, first) = (&key, first.clone());
        async move {
            if deletes {
                return kv.delete_if(key, first).await;
            }
            let set = kv.set_if(key, b"second".to_vec(), Some(first)).await?;
            Ok(set.is_some())
        }
    });
    ensure(
        won(together(racers).await)? == 1,
        "other than one of them won",
    )
}

#[cfg(test)]
mod tests;
