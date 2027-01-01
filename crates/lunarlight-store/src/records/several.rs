//! Several records, each of a type of its own, changed together.

use std::fmt;
use std::marker::PhantomData;

use lunarlight_secret::REDACTED;

use super::{Change, Record, RecordError, Records, Unfit};
use crate::error::{FailedKind, StoreError};
use crate::kv::{Kv, Stamped, Versionstamp};
use crate::together::{Together, Write};

mod sealed {
    /// What keeps [`Several`](super::Several) to the shapes of this module.
    pub trait Sealed {}
}

/// A record as it was read, and the versionstamp it was read at.
///
/// It is for the caller that writes through [`Kv`] itself: a [`Change`]
/// made of it is held to the versionstamp by [`Change::write_at`].
#[derive(Clone, PartialEq, Eq)]
pub struct Versioned<R> {
    /// The record.
    pub record: R,
    /// Its versionstamp.
    pub versionstamp: Versionstamp,
}

/// The record is not shown, as a [`Stamped`]'s value is not.
impl<R> fmt::Debug for Versioned<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Versioned")
            .field("record", &format_args!("{REDACTED}"))
            .field("versionstamp", &self.versionstamp)
            .finish()
    }
}

/// The key of a record of type `R`: one of the records
/// [`Records::update_together`] changes.
pub struct At<R> {
    key: Vec<String>,
    /// It holds no record, only the word for one.
    kind: PhantomData<fn() -> R>,
}

impl<R> At<R> {
    /// The record of type `R` at `key`.
    #[must_use]
    pub fn new(key: impl Into<Vec<String>>) -> Self {
        Self {
            key: key.into(),
            kind: PhantomData,
        }
    }

    /// The key.
    #[must_use]
    pub fn key(&self) -> &[String] {
        &self.key
    }
}

/// The key is not shown, as a [`Pair`](crate::Pair)'s is not.
impl<R> fmt::Debug for At<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("At")
            .field("key", &format_args!("{REDACTED}"))
            .finish_non_exhaustive()
    }
}

/// The records [`Records::update_together`] changes: one [`At`], a pair or a
/// triple of them, each of a type of its own, or a list of any of these.
///
/// More than three are a pair or a triple that holds another, as
/// `(a, (b, c, d))`, and are handed over and answered in the same shape.
///
/// How many there are may be known only as the program runs: a `Vec` or a
/// slice holds as many of one shape as there are, and may stand in a pair or
/// a triple, or hold one. What was read is handed over as a `Vec` in its
/// order, and answered by a `Vec` of changes as long. One of another length
/// is refused as [`RecordError::Unmatched`], with nothing written.
///
/// ```
/// use lunarlight_store::{At, Change, MemoryKv, RecordError, Records};
///
/// /// Gives each of `people`, an id and a name, that name, where nobody has
/// /// any of them: all are named, or nobody is.
/// async fn all_named(
///     records: &Records<MemoryKv>,
///     people: &[(&str, &str)],
/// ) -> Result<bool, RecordError> {
///     let at = |kind: &str, of: &str| At::<String>::new([kind.to_owned(), of.to_owned()]);
///     let pairs: Vec<_> = people
///         .iter()
///         .map(|(id, name)| (at("people", id), at("names", name)))
///         .collect();
///     let mut free = false;
///     records
///         .update_together(&pairs, |held| {
///             free = held.iter().all(|(_, holder)| holder.is_none());
///             let changes = people.iter().map(|&(id, name)| {
///                 if free {
///                     (Change::Keep(name.to_owned()), Change::Keep(id.to_owned()))
///                 } else {
///                     (Change::Leave, Change::Leave)
///                 }
///             });
///             changes.collect()
///         })
///         .await?;
///     Ok(free)
/// }
///
/// # let asked = lunarlight_testkit::answered(async {
/// let records = Records::new(MemoryKv::new());
/// assert!(all_named(&records, &[("7", "ada"), ("8", "grace")]).await?);
/// assert!(!all_named(&records, &[("9", "joan"), ("10", "ada")]).await?);
/// # Ok::<_, RecordError>(())
/// # });
/// # asked.unwrap().unwrap();
/// ```
pub trait Several: sealed::Sealed {
    /// The records as they were read, `None` in the place of each that is
    /// not there.
    type Held;
    /// What becomes of each.
    type Changes;

    /// Their keys, in the order of their places.
    fn keys(&self) -> Vec<Vec<String>>;

    /// The records `held` holds, which answers what each of
    /// [`keys`](Self::keys) holds, in their order, beside its place.
    ///
    /// # Errors
    ///
    /// [`RecordError::Unreadable`] at the place of the first that is not a
    /// record of its type.
    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError>;

    /// The writes that make `changes`, one for each of
    /// [`keys`](Self::keys) in their order, each as [`Change::write_at`]
    /// holds it to the versionstamp `expected` answers for its key, beside
    /// its place.
    ///
    /// # Errors
    ///
    /// [`RecordError::Unwritable`] at the place of the first that is kept and
    /// cannot be written as bytes, and [`RecordError::Unmatched`] where the
    /// changes of a list are not as many as it holds.
    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError>;
}

impl<R> sealed::Sealed for At<R> {}

impl<R: Record> Several for At<R> {
    type Held = Option<R>;
    type Changes = Change<R>;

    fn keys(&self) -> Vec<Vec<String>> {
        vec![self.key.clone()]
    }

    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError> {
        let (place, held) = held.next().unwrap_or_default();
        held.map(|held| R::from_bytes(&held.value))
            .transpose()
            .map_err(|unfit| RecordError::Unreadable { place, unfit })
    }

    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError> {
        let (place, expected) = expected.next().unwrap_or_default();
        let write = changes.held_to(&self.key, expected);
        let write = write.map_err(|unfit| RecordError::Unwritable { place, unfit })?;
        Ok(vec![write])
    }
}

impl<A: Several, B: Several> sealed::Sealed for (A, B) {}

impl<A: Several, B: Several> Several for (A, B) {
    type Held = (A::Held, B::Held);
    type Changes = (A::Changes, B::Changes);

    fn keys(&self) -> Vec<Vec<String>> {
        [self.0.keys(), self.1.keys()].concat()
    }

    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError> {
        Ok((self.0.read(held)?, self.1.read(held)?))
    }

    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError> {
        let first = self.0.writes(&changes.0, expected)?;
        let second = self.1.writes(&changes.1, expected)?;
        Ok([first, second].concat())
    }
}

impl<A: Several, B: Several, C: Several> sealed::Sealed for (A, B, C) {}

impl<A: Several, B: Several, C: Several> Several for (A, B, C) {
    type Held = (A::Held, B::Held, C::Held);
    type Changes = (A::Changes, B::Changes, C::Changes);

    fn keys(&self) -> Vec<Vec<String>> {
        [self.0.keys(), self.1.keys(), self.2.keys()].concat()
    }

    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError> {
        Ok((self.0.read(held)?, self.1.read(held)?, self.2.read(held)?))
    }

    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError> {
        let first = self.0.writes(&changes.0, expected)?;
        let second = self.1.writes(&changes.1, expected)?;
        let third = self.2.writes(&changes.2, expected)?;
        Ok([first, second, third].concat())
    }
}

impl<S: Several> sealed::Sealed for [S] {}

/// As many as the slice holds, which may be none.
impl<S: Several> Several for [S] {
    type Held = Vec<S::Held>;
    type Changes = Vec<S::Changes>;

    fn keys(&self) -> Vec<Vec<String>> {
        self.iter().flat_map(Several::keys).collect()
    }

    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError> {
        self.iter().map(|several| several.read(held)).collect()
    }

    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError> {
        if changes.len() != self.len() {
            return Err(RecordError::Unmatched {
                listed: self.len(),
                given: changes.len(),
            });
        }
        let mut writes = Vec::new();
        for (several, changes) in self.iter().zip(changes) {
            writes.extend(several.writes(changes, expected)?);
        }
        Ok(writes)
    }
}

impl<S: Several> sealed::Sealed for Vec<S> {}

/// As the slice of it.
impl<S: Several> Several for Vec<S> {
    type Held = Vec<S::Held>;
    type Changes = Vec<S::Changes>;

    fn keys(&self) -> Vec<Vec<String>> {
        self.as_slice().keys()
    }

    fn read(
        &self,
        held: &mut dyn Iterator<Item = (usize, Option<Stamped>)>,
    ) -> Result<Self::Held, RecordError> {
        self.as_slice().read(held)
    }

    fn writes(
        &self,
        changes: &Self::Changes,
        expected: &mut dyn Iterator<Item = (usize, Option<Versionstamp>)>,
    ) -> Result<Vec<Write>, RecordError> {
        self.as_slice().writes(changes, expected)
    }
}

impl<R: Record> Change<R> {
    /// The write that makes this change of `key`, which was read at
    /// `expected`, or held nothing where that is `None`: one of a batch for
    /// [`Kv::write_together`].
    ///
    /// A change that writes nothing, a record left as it is or the removal
    /// of one that is not there, is a [`Write::Check`]: it holds the batch
    /// to what was read.
    ///
    /// # Errors
    ///
    /// [`RecordError::Unwritable`] where the record cannot be written as
    /// bytes.
    pub fn write_at(
        &self,
        key: &[String],
        expected: Option<Versionstamp>,
    ) -> Result<Write, RecordError> {
        self.held_to(key, expected).map_err(RecordError::unwritable)
    }

    /// As [`write_at`](Self::write_at), and why the record has no bytes.
    fn held_to(&self, key: &[String], expected: Option<Versionstamp>) -> Result<Write, Unfit> {
        let key = key.to_vec();
        Ok(match (self, expected) {
            (Self::Keep(record), expected) => Write::Set {
                key,
                value: record.to_bytes()?,
                expected,
            },
            (Self::Remove, Some(expected)) => Write::Delete { key, expected },
            // A removal comes here only where there is nothing to remove.
            (Self::Remove | Self::Leave, expected) => Write::Check { key, expected },
        })
    }
}

/// A batch the store did not answer: the versionstamps it was held to, and
/// how the store failed.
struct Unanswered {
    expected: Vec<Option<Versionstamp>>,
    failed: StoreError,
}

/// The versionstamp of each of `held`, `None` where there is nothing.
fn stamps(held: &[Option<Stamped>]) -> Vec<Option<Versionstamp>> {
    let stamps = held.iter().map(Option::as_ref);
    stamps
        .map(|held| held.map(|held| held.versionstamp.clone()))
        .collect()
}

/// Those of `writes` that change what the store holds.
fn changing(writes: &[Write]) -> impl Iterator<Item = &Write> {
    let changes = |write: &&Write| !matches!(write, Write::Check { .. });
    writes.iter().filter(changes)
}

impl<K: Kv> Records<K> {
    /// The record at `key` with the versionstamp it was read at, where there
    /// is one.
    ///
    /// # Errors
    ///
    /// As [`get`](Self::get) says.
    pub async fn versioned<R: Record>(
        &self,
        key: &[String],
    ) -> Result<Option<Versioned<R>>, RecordError> {
        let Some(held) = self.kv.get(key).await? else {
            return Ok(None);
        };
        Ok(Some(Versioned {
            record: R::from_bytes(&held.value).map_err(RecordError::unreadable)?,
            versionstamp: held.versionstamp,
        }))
    }

    /// Changes the records at `several` to what `change` makes of them, all
    /// of them or none, and answers the changes that were made.
    ///
    /// ```
    /// use lunarlight_store::{At, Change, MemoryKv, RecordError, Records};
    ///
    /// /// Gives the person `id` the name `name` where nobody has it, and
    /// /// answers whether it did.
    /// async fn named(
    ///     records: &Records<MemoryKv>,
    ///     id: &str,
    ///     name: &str,
    /// ) -> Result<bool, RecordError> {
    ///     let person = At::<String>::new(["people".to_owned(), id.to_owned()]);
    ///     let holder = At::<String>::new(["names".to_owned(), name.to_owned()]);
    ///     let (_, made) = records
    ///         .update_together(&(person, holder), |(_, holder)| match holder {
    ///             Some(_) => (Change::Leave, Change::Leave),
    ///             None => (Change::Keep(name.to_owned()), Change::Keep(id.to_owned())),
    ///         })
    ///         .await?;
    ///     Ok(made != Change::Leave)
    /// }
    ///
    /// # let asked = lunarlight_testkit::answered(async {
    /// let records = Records::new(MemoryKv::new());
    /// assert!(named(&records, "7", "ada").await?);
    /// assert!(!named(&records, "8", "ada").await?);
    /// # Ok::<_, RecordError>(())
    /// # });
    /// # asked.unwrap().unwrap();
    /// ```
    ///
    /// Every record is held to the versionstamp it was read at, one that is
    /// left as it is and one that was not there included: what `change`
    /// answers is made only where nothing it was handed has moved since. So
    /// an answer that leaves every record is held too, by a batch that
    /// writes nothing.
    ///
    /// Where a record moved, all are read again and `change` is asked again,
    /// as often as [`Attempts`](super::Attempts) says. So it may run more
    /// than once: it answers from what it is handed, and what else it does,
    /// as sending a mail, is done at each try, whether or not the try is
    /// kept. Do that after this answers, from the changes it answers. What
    /// changes by itself, as the time, is read inside `change`, so that each
    /// try reads it anew.
    ///
    /// The records are read one after the other, so `change` may be handed
    /// some from before another writer's batch and some from after it. Its
    /// answer to those is never kept, and it must not panic over them.
    ///
    /// The store is asked first whether it writes so many keys together, by
    /// [`Kv::together`]. One that does not refuses this before any record is
    /// read or `change` is asked: none is made to seem written together by
    /// writes in turn. So it does where two of the records are at one key, or
    /// a key is longer than the store keeps.
    ///
    /// A record larger than the store keeps, or a batch of more bytes than it
    /// takes at once, is found only as the store is asked to write it. It
    /// refuses the whole batch, and that is not tried again.
    ///
    /// How many records a call may change is the store's bound, and a caller
    /// with more of them than [`Kv::together`] says has two ways. What must
    /// change together goes in fewer records. What need not is split into
    /// lists the store takes, each of them all or none and none of them with
    /// the next, in an order a later run can finish where a run stopped
    /// between two.
    ///
    /// A list of no records reads nothing and writes nothing, over any
    /// store: `change` is asked once, with an empty list, and what it answers
    /// is the answer.
    ///
    /// # Errors
    ///
    /// As [`update`](Self::update) says, for any one of the records, and
    /// with none of them written. One that cannot be read or written is told
    /// by [`RecordError::place`], its place among the keys of `several`.
    ///
    /// [`RecordError::Unmatched`] where `change` answers a list of another
    /// length than it was handed, which is not tried again.
    ///
    /// [`RecordError::Unsettled`] where the store did not answer the batch
    /// and the records do not tell whether it was kept: all of it was, or
    /// none.
    pub async fn update_together<S: Several + ?Sized>(
        &self,
        several: &S,
        mut change: impl FnMut(S::Held) -> S::Changes,
    ) -> Result<S::Changes, RecordError> {
        let keys = several.keys();
        self.takes(&keys)?;
        let mut unanswered: Option<Unanswered> = None;
        for _ in 0..self.attempts.get() {
            let before = unanswered.take();
            let held = match (self.each(&keys).await, &before) {
                (Ok(held), None) => held,
                // A batch is kept whole, and would have moved a record it
                // wrote: where each is as it was, it was not kept yet.
                (Ok(held), Some(batch)) if stamps(&held) == batch.expected => held,
                (Err(failed), None) => return Err(failed.into()),
                (_, Some(batch)) => return Err(RecordError::Unsettled(batch.failed.clone())),
            };
            let expected = stamps(&held);
            let changes = change(several.read(&mut held.into_iter().enumerate())?);
            let writes = several.writes(&changes, &mut expected.iter().cloned().enumerate());
            let replaces_any = writes
                .as_ref()
                .is_ok_and(|writes| changing(writes).any(|write| write.expected().is_some()));
            // The batch before may still land. One that replaces a record
            // keeps it out, as of two that expect one versionstamp one is
            // kept; one that replaces none does not.
            if let Some(batch) = before.as_ref().filter(|_| !replaces_any) {
                return Err(RecordError::Unsettled(batch.failed.clone()));
            }
            let writes = writes?;
            if writes.is_empty() {
                return Ok(changes);
            }
            let writes_any = changing(&writes).next().is_some();
            match (self.kv.write_together(writes).await, before) {
                (Ok(Together::Written(_)), _) => return Ok(changes),
                (Err(failed), _) if writes_any && failed.failed() == FailedKind::Unavailable => {
                    // A record that was not there and is not there does not
                    // say that it was never made.
                    if !replaces_any {
                        return Err(RecordError::Unsettled(failed));
                    }
                    unanswered = Some(Unanswered { expected, failed });
                }
                // The batch before may be what came first, and may still
                // land where this one was refused.
                (_, Some(batch)) => return Err(RecordError::Unsettled(batch.failed)),
                // Another writer came first: read what it wrote.
                (Ok(Together::Moved { .. }), None) => {}
                // Nothing was to be written, or the store answered, and will
                // answer the same again.
                (Err(failed), None) => return Err(failed.into()),
            }
        }
        Err(unanswered.map_or(
            RecordError::Contended {
                attempts: self.attempts,
            },
            |batch| RecordError::Unsettled(batch.failed),
        ))
    }

    /// Whether the store writes `keys` together, asked before any is read.
    fn takes(&self, keys: &[Vec<String>]) -> Result<(), StoreError> {
        let checks = keys.iter().cloned().map(|key| Write::Check {
            key,
            expected: None,
        });
        let checks: Vec<Write> = checks.collect();
        Write::checked(&checks, self.kv.together())?;
        Write::held(&checks, self.kv.most_key(), self.kv.most_value())
    }

    /// What each of `keys` holds, read one after the other.
    async fn each(&self, keys: &[Vec<String>]) -> Result<Vec<Option<Stamped>>, StoreError> {
        let mut held = Vec::with_capacity(keys.len());
        for key in keys {
            held.push(self.kv.get(key).await?);
        }
        Ok(held)
    }
}
