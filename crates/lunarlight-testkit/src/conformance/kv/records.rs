//! What every key-value store does with several typed records changed
//! together, and with one whose write it did not answer, through
//! [`Records`].

use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_store::{
    At, Change, FailedKind, Kv, Pair, RecordError, Records, Stamped, StoreError, Versionstamp,
};

use super::{Failure, cleared, ensure, made, replaced, under, value};

/// How many records the cases change together.
const THREE: usize = 3;

/// The records `a` and `c`, kept as text, and `b`, kept as bytes.
type Three = (At<String>, At<Vec<u8>>, At<String>);

fn three(root: &[String]) -> Three {
    let at = |part: &str| under(root, &[part]);
    (At::new(at("a")), At::new(at("b")), At::new(at("c")))
}

/// A store that writes fewer than three keys together refuses three records
/// before what they become is decided, and keeps them as they are.
pub(super) async fn records_are_changed_together_or_refused_before_anything_is_decided<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "records").await?;
    let (a, b, c) = (
        under(&root, &["a"]),
        under(&root, &["b"]),
        under(&root, &["c"]),
    );
    made(kv, &a, b"one").await?;
    made(kv, &b, &[0xff]).await?;
    let mut handed = None;
    let changed = Records::new(kv)
        .update_together(&three(&root), |held| {
            handed = Some(held);
            (
                Change::Keep("two".to_owned()),
                Change::Remove,
                Change::Keep("three".to_owned()),
            )
        })
        .await;
    let holds = (
        value(kv, &a).await?,
        value(kv, &b).await?,
        value(kv, &c).await?,
    );
    if kv.together() < THREE {
        let refused = |error: &StoreError| error.failed() == FailedKind::Refused;
        ensure(
            matches!(&changed, Err(RecordError::Store(error)) if refused(error)),
            "a store that writes fewer keys together did not refuse three records",
        )?;
        ensure(
            handed.is_none(),
            "what three records become was decided before the store refused them",
        )?;
        return ensure(
            holds == (Some(b"one".to_vec()), Some(vec![0xff]), None),
            "a store that refused three records changed one",
        );
    }
    ensure(
        handed == Some((Some("one".to_owned()), Some(vec![0xff]), None)),
        "three records were handed over as other than they were made",
    )?;
    ensure(changed.is_ok(), "three records were not changed together")?;
    ensure(
        holds == (Some(b"two".to_vec()), None, Some(b"three".to_vec())),
        "three records changed together hold other than they were changed to",
    )
}

/// The things the case of a list is about, each kept in two records, and how
/// many records that is.
const THINGS: [&str; 3] = ["a", "b", "c"];
const LISTED: usize = 6;

/// A list whose length is known only as it is made is held by every record
/// of it: changed whole, or refused before what it becomes is decided.
pub(super) async fn a_list_of_pairs_is_changed_whole_or_refused_before_anything_is_decided<
    K: Kv,
>(
    kv: &K,
) -> Result<(), Failure> {
    let root = cleared(kv, "list").await?;
    let at = |thing: &str, part: &str| under(&root, &[thing, part]);
    made(kv, &at("b", "name"), b"one").await?;
    let pairs = THINGS.map(|thing| {
        let (name, note) = (at(thing, "name"), at(thing, "note"));
        (At::<String>::new(name), At::<String>::new(note))
    });
    let mut handed = None;
    let changed = Records::new(kv)
        .update_together(&pairs[..], |held| {
            handed = Some(held);
            let changes = THINGS.map(|thing| (Change::Remove, Change::Keep(thing.to_owned())));
            changes.to_vec()
        })
        .await;
    let mut holds = Vec::with_capacity(pairs.len());
    for (name, note) in &pairs {
        holds.push((value(kv, name.key()).await?, value(kv, note.key()).await?));
    }
    let one = || Some(b"one".to_vec());
    if kv.together() < LISTED {
        ensure(
            handed.is_none(),
            "what a list becomes was decided before the store refused it",
        )?;
        return ensure(
            changed.is_err_and(|error| error.kind() == "refused")
                && holds == [(None, None), (one(), None), (None, None)],
            "a store that writes fewer keys together did not refuse a list, or changed it",
        );
    }
    let read = [(None, None), (Some("one".to_owned()), None), (None, None)];
    ensure(
        handed.is_some_and(|held| held == read),
        "a list was handed over as other than it was made",
    )?;
    ensure(
        changed.is_ok() && holds == THINGS.map(|thing| (None, Some(thing.as_bytes().to_vec()))),
        "a list was not changed whole",
    )
}

/// A store whose next set, once it is told so, is not answered and is under
/// way still: the case lands it, or does not.
struct Late<'a, K> {
    kv: &'a K,
    next: AtomicBool,
}

impl<K: Kv> Kv for Late<'_, K> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        if self.next.swap(false, Ordering::Relaxed) {
            return Err(StoreError::unavailable("the write is under way"));
        }
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

/// A write that went unanswered lands at the versionstamp it was made at,
/// for as long as the record is at it. So a change of mind that writes
/// nothing is not told that the record was left.
pub(super) async fn a_record_left_after_a_write_went_unanswered_is_unsettled_as_it_may_land<
    K: Kv,
>(
    kv: &K,
) -> Result<(), Failure> {
    let late = Late {
        kv,
        next: AtomicBool::new(false),
    };
    let root = cleared(&late, "late").await?;
    let key = under(&root, &["record"]);
    let was = made(&late, &key, b"one").await?;
    late.next.store(true, Ordering::Relaxed);
    let mut handed = Vec::new();
    let changed = Records::new(&late)
        .update(&key, |held: Option<String>| {
            handed.push(held);
            if handed.len() > 1 {
                Change::Leave
            } else {
                Change::Keep("two".to_owned())
            }
        })
        .await;
    ensure(
        matches!(changed, Err(RecordError::Unsettled(_))),
        "a record was said to be left while a write of it may still land",
    )?;
    ensure(
        handed == [Some("one".to_owned()), Some("one".to_owned())],
        "a record was handed over as other than it was made",
    )?;
    ensure(
        late.list(&root).await?.iter().any(|pair| pair.key == key),
        "a record a write is under way of is not listed",
    )?;
    let landed = replaced(kv, &key, b"two", &was).await?;
    ensure(
        late.delete_if(&key, landed).await?,
        "a write that landed late was not at the versionstamp it was answered",
    )
}
