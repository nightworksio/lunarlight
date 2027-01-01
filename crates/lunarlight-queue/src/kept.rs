//! A queue kept in a key-value store.
//!
//! A host with a key-value store and no SQL database, and a program with
//! neither, which has its memory, keep a queue here. Each message that waits
//! or is set aside is one value, written only through the store's conditional
//! write, and what is left of one whose work is done is a mark of its own.
//!
//! Each key begins with its queue's name, and then the prefix the queues are
//! kept under, `lunarlight-queue` where none other is told. A store that makes
//! a key's first part its partition, as `DynamoDB`'s does, so keeps each queue in
//! a partition of its own, whose throughput no other queue's claims and
//! sendings take. Nothing else in the store is to be kept under a first part
//! that is a queue's name: a listing of it would answer the queue's keys too.
//!
//! What reaches every queue reads their names from an index under the prefix,
//! as [`names`](KvQueue::names) does. A queue's name is written there before
//! its first message is, where it is not there yet, and is never let go of. So
//! every queue that holds anything is named in the index, and a name whose
//! queue holds nothing any more is that of an empty queue: reading it finds
//! nothing, as in a queue never sent to.
//!
//! A claim is a write that expects the version that was read: of the consumers
//! that find a message due at once, one writes it, with its try and its claim
//! counted and its instant moved to the end of the claim's while. A verdict is
//! a write that expects the claim's number to be the message's still.
//!
//! Each message that waits has an entry in an index beside it, a key whose
//! parts are the instant it is due, the instant it was sent, its id and the
//! number of its latest claim, each number as sixteen hexadecimal digits.
//! Every store pages its keys in the order of their parts, or of their names,
//! byte by byte, and either is the order of time here. So a claim reads the
//! index from its first entry up to the first that is not yet due, and through
//! no more than twice a batch of entries: it costs what it claims, however many
//! messages wait or are set aside. A message set aside, or whose work is done,
//! has no entry.
//!
//! The message is what is so, and its entry only points to it. An entry leads
//! to its message where the message waits under the same four things, and one
//! that does not was left behind: the claim that reads it lets go of it. A
//! message is written first and its entry after, and no entry is written for
//! another claim than its own, so one that does not lead to its message now
//! never will.
//!
//! A store that makes several writes in one step, as [`Kv::together`] says, is
//! handed a message sent or claimed with its entry, and the mark of one that is
//! done with the letting go of its value. What follows is of the others, whose
//! writes are made one after another, and of what was written by one of them.
//!
//! A consumer that stops between the two writes leaves a message without an
//! entry, which no claim finds. So each claim also looks over as many of its
//! queue's messages as it claims, from where the last look stopped, which is a
//! value of the store, and writes the entry of one that waits and has none. A
//! message without an entry is found once its queue was looked over, in as
//! many claims as the queue holds batches. An entry let go of wrongly would be
//! found the same way, so the index holds nothing the messages do not.
//!
//! A value among the messages that this crate did not write, or cannot read,
//! as one cut short by its host, stops no claim. Its entry is let go of, and it
//! is listed among those set aside, as
//! [`AsideKind::Unreadable`](crate::AsideKind::Unreadable) and with no body,
//! until it is let go of: nothing here can take it up, and only whoever
//! reads it knows whether it may be. A key among the messages or their marks
//! that is no message's is passed over, and one in the index that is no entry
//! is let go of.
//!
//! A message is one value with all that is told of it, and a store holds a
//! value of so many bytes. So one is sent only where it leaves 512 of them, and
//! the reason it is set aside for is cut to what is left. Where a store refuses
//! to have the next claim of a message written, the claim lets go of its entry
//! and takes the others: it is tried again once it is looked over. One that is
//! due, and whose next claim is more than the store holds, is listed among those
//! set aside, and is taken up again with no try counted, or let go of.
//!
//! A message whose work is done is written so first, which is the one write
//! that says it, and its mark is made and its value deleted after. A consumer
//! that stops between the three leaves the rest to a later claim, which finds a
//! message that is done, by its entry or as it looks the messages over, and
//! tidies it away, or a mark beside one that was sent again and lets go of
//! that.
//!
//! A mark is let go of once it is as old as the queue remembers what is done.
//! A claim that finds messages due looks at twice as many marks as it hands
//! messages over, from where the last claim stopped, which is a value of the
//! store as well: on many hosts each poll is a process of its own. It looks at
//! more marks than it makes, so a queue that runs for long has no more than
//! about twice the marks of the while it remembers, and one that has nothing
//! to do reads none.
//!
//! Consumers that claim at once each take a stretch of their own, and more than
//! a few in step look at some of the same. So does a store that takes few
//! writes of one key, as Fastly's takes one a second: there a queue that does
//! more than twice a batch a second lets go of less than it makes, until it is
//! less busy or [`forget`](Backlog::forget) is called.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_store::due::{self, Reading, Stretch};
use lunarlight_store::{
    Current, FailedKind, Kv, MemoryKv, PageSize, Stamped, StoreError, Together, Versionstamp, Write,
};

use crate::backlog::{Backlog, Claim};
use crate::claims::Claims;
use crate::consumer::Delivery;
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::sender::{Outgoing, Sender, SenderError};
use crate::table::{NoVisibility, later, millis};
use crate::tries::Verdict;

mod room;
mod unkept;
mod walk;
mod written;

pub use unkept::Unkept;
use walk::{Firsts, Walk};
use written::{Due, Row, State, done_at, only_id};

/// The first word of every value, which tells one of a queue's from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-queue-1";

/// The part of the key the index of the queues' names is under. It holds an
/// underscore, which no queue's name does, so that no key of a queue's own,
/// which begins with the queue's name, is ever among the index's, nor an entry
/// of the index among a queue's keys.
const QUEUES: &str = "queue_names";

/// The part of the key the messages that wait or are set aside are under.
const HELD: &str = "held";

/// The part of the key the entries of the messages that wait are under, by the
/// instant each is due.
const DUE: &str = "due";

/// The part of the key the marks of the messages that are done are under.
const DONE: &str = "done";

/// The part of the key a queue's place among its marks is under, from which the
/// next claim looks for old ones.
const PLACE: &str = "place";

/// The part of the key a queue's place among its messages is under, from which
/// the next claim looks them over.
const LOOKED: &str = "looked";

/// How many times a claim looks for marks no other consumer is looking at.
const TRIED: u32 = 3;

/// How many keys are read at a time.
const PAGE: usize = 100;

/// A message read from the store: its id, what is kept of it, and the version
/// it was read at.
struct Found {
    id: MessageId,
    row: Row,
    at: Versionstamp,
}

/// Whether the store answered a write, and the answer was no.
fn is_refused<T>(wrote: &Result<T, StoreError>) -> bool {
    matches!(wrote, Err(error) if error.failed() == FailedKind::Refused)
}

/// A queue kept in a key-value store, its time read through a [`Clock`]: what
/// sends to it, claims its messages, and settles each as its consumer's verdict
/// says, as [`SqlQueue`](crate::SqlQueue) does in a table.
///
/// A claim reads the entries of the messages that are due, and looks over as
/// many messages as it claims, whatever the length of its queue and however
/// many messages are set aside in it. Listing those set aside, taking them all
/// up again and forgetting what is done read every message, or every mark, of
/// the queue. A sending of several messages is not one transaction: one that
/// fails may have sent the first of them, and sending them all again under
/// their ids sends each once.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_queue::KvQueue;
/// use lunarlight_testkit::{FakeKv, StoppedClock};
///
/// let minute = Duration::from_secs(60);
/// assert!(KvQueue::new(FakeKv::default(), StoppedClock::default(), minute).is_ok());
///
/// // A store whose host does not promise a single winner is refused, unless the
/// // program says that its handlers may do one message's work twice at once.
/// let unproven = KvQueue::new(FakeKv::unproven(), StoppedClock::default(), minute);
/// assert_eq!(unproven.err().map(|refused| refused.kind()), Some("unproven"));
/// let shared = KvQueue::shared(FakeKv::unproven(), StoppedClock::default(), minute)?;
/// assert!(!shared.is_one_consumer_s());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Nor does [`new`](Self::new) take a store that is not [`Current`], whose reads
/// may be of before the last write:
///
/// ```compile_fail,E0277
/// use std::time::Duration;
///
/// use lunarlight_queue::KvQueue;
/// use lunarlight_testkit::{LaggingKv, StoppedClock};
///
/// let minute = Duration::from_secs(60);
/// let queue = KvQueue::new(LaggingKv::new(1), StoppedClock::default(), minute);
/// ```
pub struct KvQueue<K, C> {
    kv: K,
    clock: C,
    prefix: Vec<String>,
    visibility: i64,
    remembered: i64,
    batch: u32,
    lasts: bool,
}

/// Neither the store nor the clock is shown, nor where in the store it is.
impl<K, C> fmt::Debug for KvQueue<K, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KvQueue")
            .field("visibility", &self.visibility)
            .field("remembered", &self.remembered)
            .field("batch", &self.batch)
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

/// The queues of a program that has no store: **a stop loses every message
/// they hold**, those claimed and those set aside among them, and no other
/// process sees any. [`KvQueue::in_memory`] makes them.
pub type MemoryQueue<C> = KvQueue<MemoryKv, C>;

impl<C: Clock> MemoryQueue<C> {
    /// The queues kept in this process's memory, each message claimed for
    /// `visibility`, by `clock`: what a program sends to where work that is
    /// lost with the process is work it can do without, a page to warm or a
    /// preview to draw.
    ///
    /// The id of a message that is done is remembered for an hour, and for
    /// another while where [`remembering`](KvQueue::remembering) says so.
    ///
    /// **A stop loses every message it holds.** [`Backlog::lasts`] says so,
    /// and a host that polls it writes a line of it as it starts. It holds
    /// [`MemoryKv::MOST`] bytes, and a sending there is no room for fails as
    /// [`SenderErrorKind::Unavailable`](crate::SenderErrorKind::Unavailable).
    ///
    /// # Errors
    ///
    /// [`NoVisibility`] where `visibility` is less than a millisecond.
    pub fn in_memory(clock: C, visibility: Duration) -> Result<Self, NoVisibility> {
        let queue = Self::shared(MemoryKv::new(), clock, visibility)?;
        Ok(Self {
            lasts: false,
            ..queue.remembering(Duration::from_hours(1))
        })
    }
}

impl<K: Kv + Current, C: Clock> KvQueue<K, C> {
    /// The queues kept in `kv`, each under its name and `lunarlight-queue`,
    /// their time read from `clock`, each message claimed for `visibility` and
    /// ten in each batch. Of the consumers that ask at once, one claims each
    /// message. The id of one that is done is remembered for a day, so that
    /// one sent again is known: see [`remembering`](Self::remembering).
    ///
    /// The store is [`Current`]. A consumer that settles a message reads its own
    /// claim back, and over old reads would not find it: the verdict would be
    /// lost, and the work done again. Nor would the mark of one that is done be
    /// seen where its id is sent again.
    ///
    /// # Errors
    ///
    /// [`Unkept::NoVisibility`] where `visibility` is less than a millisecond,
    /// and [`Unkept::Unproven`] where the store does not say that one of
    /// several writers wins, as [`Kv::one_wins`] tells: a program that can do
    /// without that promise makes its queue with [`shared`](Self::shared).
    pub fn new(kv: K, clock: C, visibility: Duration) -> Result<Self, Unkept> {
        if !kv.one_wins() {
            return Err(Unkept::Unproven);
        }
        Ok(Self::shared(kv, clock, visibility)?)
    }
}

impl<K: Kv, C: Clock> KvQueue<K, C> {
    /// The same as [`new`](Self::new) makes, in a store that may not promise
    /// that one of several writers wins: **two consumers may be handed one
    /// message at the same moment**, each on what it takes for the same try, and
    /// what one writes of it may undo what the other did.
    ///
    /// Nor need its reads be [`Current`]: where they are old, **a message whose
    /// work is done may be handed over again**. Every message is still handed
    /// over once at least, so this is for handlers whose work done twice, and at
    /// once, is as good as done once.
    ///
    /// # Errors
    ///
    /// [`NoVisibility`] where `visibility` is less than a millisecond.
    pub fn shared(kv: K, clock: C, visibility: Duration) -> Result<Self, NoVisibility> {
        let visibility = millis(visibility);
        if visibility < 1 {
            return Err(NoVisibility);
        }
        Ok(Self {
            kv,
            clock,
            prefix: vec!["lunarlight-queue".to_owned()],
            visibility,
            remembered: millis(Claims::new().remembered),
            batch: Claims::new().batch,
            lasts: true,
        })
    }

    /// The same, claiming at most `most` messages of a queue at a time, and at
    /// least one.
    #[must_use]
    pub fn batch(mut self, most: u32) -> Self {
        self.batch = most.max(1);
        self
    }

    /// The same, remembering the id of a message that is done for `wanted`: one
    /// sent again under it in that while is not kept, and one sent after it may
    /// be a new message.
    ///
    /// The queue lets go of older ones itself, some with each claim that finds
    /// messages due, so what it remembers takes the room of about twice the
    /// messages it does in that while. [`forget`](Backlog::forget) lets go of
    /// all of them at once.
    #[must_use]
    pub fn remembering(mut self, wanted: Duration) -> Self {
        self.remembered = millis(wanted);
        self
    }

    /// The same, kept under `prefix`, which follows each queue's name in its
    /// keys and begins those of the index of their names: for a store that two
    /// applications share, whose queues may have the same names.
    #[must_use]
    pub fn under(mut self, prefix: Vec<String>) -> Self {
        self.prefix = prefix;
        self
    }

    /// Whether it is known that one consumer at a time is handed a message, as
    /// its store says.
    #[must_use]
    pub fn is_one_consumer_s(&self) -> bool {
        self.kv.one_wins()
    }

    /// The name of every queue it was sent to, read from the index of their
    /// names in the order the store pages them: what reaches every queue, as
    /// an operator's tool that reads what is set aside in each, and in those
    /// the application no longer names.
    ///
    /// A name stays once its queue holds nothing, and reading that queue
    /// finds nothing. A key in the index that is no queue's name is passed
    /// over.
    ///
    /// # Errors
    ///
    /// When the store fails, as [`StoreError`] says.
    pub async fn names(&self) -> Result<Vec<QueueName>, StoreError> {
        let under = self.index();
        let size = PageSize::new(PAGE).map_err(StoreError::refused)?;
        let (mut names, mut after) = (Vec::new(), None);
        loop {
            let page = self.kv.page(&under, after, size).await?;
            let read = page
                .keys
                .iter()
                .filter_map(|key| match key.strip_prefix(&under[..]) {
                    Some([name]) => QueueName::new(name).ok(),
                    _ => None,
                });
            names.extend(read);
            after = page.next;
            if after.is_none() {
                return Ok(names);
            }
        }
    }

    /// The prefix of the index of the queues' names.
    fn index(&self) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(QUEUES.to_owned());
        key
    }

    /// Writes the name of `queue` in the index, where it is not there yet.
    ///
    /// It is read first, so that a sending to a queue that is named there
    /// writes nothing more. Of several that write it at once one does, and
    /// the others find it written, which is all any of them asks.
    async fn listed(&self, queue: &QueueName) -> Result<(), StoreError> {
        let mut key = self.index();
        key.push(queue.as_str().to_owned());
        if self.kv.get(&key).await?.is_none() {
            self.kv.set_if(&key, MARK.as_bytes().to_vec(), None).await?;
        }
        Ok(())
    }

    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> i64 {
        self.clock.now().as_millisecond()
    }

    /// How many messages a claim hands over at most, as a length.
    fn batched(&self) -> usize {
        usize::try_from(self.batch).unwrap_or(usize::MAX)
    }

    /// The prefix of the messages of `queue` that are kept as `part`, the
    /// queue's name first, so that each queue is a partition of its own in a
    /// store that partitions by a key's first part.
    fn of(&self, part: &str, queue: &QueueName) -> Vec<String> {
        let mut key = vec![queue.as_str().to_owned()];
        key.extend(self.prefix.iter().cloned());
        key.push(part.to_owned());
        key
    }

    /// The key of the message `id` of `queue`, kept as `part`.
    fn key(&self, part: &str, queue: &QueueName, id: &MessageId) -> Vec<String> {
        let mut key = self.of(part, queue);
        key.push(id.as_str().to_owned());
        key
    }

    /// The key of `entry` in the index of `queue`.
    fn entry(&self, queue: &QueueName, entry: &Due) -> Vec<String> {
        let mut key = self.of(DUE, queue);
        key.extend(entry.parts());
        key
    }

    /// A walk over what is kept under `under`, from its first page on.
    fn walk(&self, under: Vec<String>) -> Walk<'_, K> {
        Walk {
            kv: &self.kv,
            under,
            after: None,
        }
    }

    /// What is kept as the message `id` of `queue`, and its version: the
    /// message where it is one this crate wrote, and none where it is not.
    async fn held(
        &self,
        queue: &QueueName,
        id: &MessageId,
    ) -> Result<Option<(Option<Row>, Versionstamp)>, StoreError> {
        let stamped = self.kv.get(&self.key(HELD, queue, id)).await?;
        Ok(stamped.map(|stamped| (Row::read(&stamped.value), stamped.versionstamp)))
    }

    /// Whether the message `id` of `queue` has the mark of one that was done.
    async fn is_done(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let mark = self.kv.get(&self.key(DONE, queue, id)).await?;
        Ok(mark.is_some())
    }

    /// Writes `row` in place of the message `id` of `queue` as it was at `at`:
    /// its new version, or none where another wrote it since.
    async fn wrote(
        &self,
        queue: &QueueName,
        id: &MessageId,
        row: &Row,
        at: Versionstamp,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let key = self.key(HELD, queue, id);
        let value = row.fitted(self.kv.most_value());
        self.kv.set_if(&key, value, Some(at)).await
    }

    /// Moves the entry of a message of `queue` from `old` to `new`, once the
    /// message was written, as [`due::moved`] says: whatever the store answers
    /// to it, the message is written.
    async fn reindexed(&self, queue: &QueueName, old: Option<&Due>, new: Option<&Due>) {
        let [old, new] = [old, new].map(|entry| entry.map(|entry| self.entry(queue, entry)));
        due::moved(&self.kv, old.as_deref(), new.as_deref(), MARK.as_bytes()).await;
    }

    /// Makes the mark of the message `id` of `queue`, whose work was done at
    /// `done_at`, and lets go of what `at` is the version of. A mark that is
    /// there is left as it is. None is made of one done longer ago than is
    /// remembered: it could stand beside a new message sent under the id.
    ///
    /// The two are one write where the store makes them together. Where it does
    /// not, or the mark is there, the mark is made first, so that one or the
    /// other always says that the message was done.
    async fn tidied(
        &self,
        queue: &QueueName,
        id: &MessageId,
        done_at: i64,
        at: Versionstamp,
    ) -> Result<(), StoreError> {
        let held = self.key(HELD, queue, id);
        if done_at >= self.now().saturating_sub(self.remembered) {
            let key = self.key(DONE, queue, id);
            let mark = format!("{MARK} {done_at}").into_bytes();
            let writes = vec![
                Write::Set {
                    key: key.clone(),
                    value: mark.clone(),
                    expected: None,
                },
                Write::Delete {
                    key: held.clone(),
                    expected: at.clone(),
                },
            ];
            if Together::made(&self.kv, writes).await? == Some(true) {
                return Ok(());
            }
            self.kv.set_if(&key, mark, None).await?;
        }
        self.kv.delete_if(&held, at).await?;
        Ok(())
    }

    /// The messages of `queue` that are due, the first due first, a batch at
    /// most: read from the index up to its first entry that is not due yet, and
    /// through no more than twice a batch of entries, so that a claim that
    /// finds many left behind lets go of some and claims after the next.
    async fn due(&self, queue: &QueueName) -> Result<Vec<Found>, StoreError> {
        let (under, most) = (self.of(DUE, queue), self.batched());
        let looks = most.saturating_mul(2);
        let mut reading = Reading::new(&self.kv, under.clone(), self.now(), looks);
        let mut due = Vec::new();
        while due.len() < most
            && let Some(key) = reading.read().await?
        {
            let Some(entry) = Due::read(&under, &key) else {
                // The index holds nothing the messages do not, so letting go
                // of what is no entry loses nothing.
                due::let_go(&self.kv, &key).await;
                continue;
            };
            if let Some(found) = self.entered(queue, &key, entry).await? {
                due.push(found);
            }
        }
        Ok(due)
    }

    /// The message of `queue` that `entry`, kept at `key`, leads to, where it
    /// waits under that entry. An entry that leads to none is let go of: to a
    /// message that is not there, that is no message, or that was written
    /// under another instant or claim since. A message whose work is done is
    /// tidied away as it is found.
    async fn entered(
        &self,
        queue: &QueueName,
        key: &[String],
        entry: Due,
    ) -> Result<Option<Found>, StoreError> {
        let held = self.kv.get(&self.key(HELD, queue, &entry.id)).await?;
        if let Some(Stamped {
            value,
            versionstamp,
        }) = held
        {
            match Row::read(&value) {
                Some(row) if Due::of(&entry.id, &row).as_ref() == Some(&entry) => {
                    let Due { id, .. } = entry;
                    return Ok(Some(Found {
                        id,
                        row,
                        at: versionstamp,
                    }));
                }
                // It is done whether or not its mark could be made, as in a
                // store that is full, and keeps no other from being claimed.
                Some(Row {
                    state: State::Done(done_at),
                    ..
                }) => {
                    let _ = self.tidied(queue, &entry.id, done_at, versionstamp).await;
                }
                // One that waits under another entry, or is set aside, and a
                // value that is no message, which is listed as set aside.
                Some(_) | None => {}
            }
        }
        due::let_go(&self.kv, key).await;
        Ok(None)
    }

    /// Looks over the next messages of `queue`, as many as a claim hands
    /// over, from where the last look stopped: one that waits and has no entry
    /// is given its entry, as where its writer stopped between the two, and one
    /// whose work is done is tidied away.
    ///
    /// Consumers that look at once may look over the same messages, which does
    /// no harm: an entry that is there is left as it is.
    async fn looked_over(&self, queue: &QueueName) -> Result<(), StoreError> {
        let under = self.of(HELD, queue);
        let place = self.of(LOOKED, queue);
        let stretch = Stretch::next(&self.kv, &under, &place, self.batched()).await?;
        for key in stretch.keys {
            let Some(id) = only_id(&under, &key) else {
                continue;
            };
            let Some(Stamped {
                value,
                versionstamp,
            }) = self.kv.get(&key).await?
            else {
                continue;
            };
            match Row::read(&value) {
                Some(Row {
                    state: State::Done(done_at),
                    ..
                }) => self.tidied(queue, &id, done_at, versionstamp).await?,
                Some(row) => {
                    let entry = Due::of(&id, &row);
                    self.reindexed(queue, None, entry.as_ref()).await;
                }
                // Listed among those set aside, until it is let go of.
                None => {}
            }
        }
        Ok(())
    }

    /// Lets go of the old ones among the next marks of `queue`, twice as many
    /// marks as a claim hands messages over.
    ///
    /// Of the consumers that take the same stretch at once one moves the place
    /// on, and another takes the stretch after it, or the same one where it has
    /// tried [`TRIED`] times.
    async fn cleared(&self, queue: &QueueName) -> Result<(), StoreError> {
        let (under, place) = (self.of(DONE, queue), self.of(PLACE, queue));
        let most = self.batched().saturating_mul(2);
        let mut stretch = Stretch::next(&self.kv, &under, &place, most).await?;
        for _ in 1..TRIED {
            if stretch.is_ours {
                break;
            }
            stretch = Stretch::next(&self.kv, &under, &place, most).await?;
        }
        let before = self.now().saturating_sub(self.remembered);
        for key in stretch.keys {
            let mark = self.kv.get(&key).await?;
            let is_old = |mark: &Stamped| done_at(&mark.value).is_some_and(|done| done < before);
            if let Some(mark) = mark.filter(is_old) {
                self.kv.delete_if(&key, mark.versionstamp).await?;
            }
        }
        Ok(())
    }

    /// Claims `found`, a message of `queue` that was due, for the visibility
    /// from this moment on, as the queue may have taken long to read: its
    /// delivery, or none where another claimed it first, or where it was sent
    /// again after its work was done, and is let go of.
    ///
    /// The message and its entry are one write where the store makes them
    /// together, held to there being no mark. Where it does not, or something
    /// of it was not as it was read, they are written one after another, which
    /// tells what was not. Where the store refuses the message as it is counted,
    /// its entry is let go of, so that it is not the first of every claim.
    async fn claimed(
        &self,
        queue: &QueueName,
        found: Found,
    ) -> Result<Option<Delivery>, StoreError> {
        let Found { id, row, at } = found;
        let old = Due::of(&id, &row);
        let next = self.next(&row);
        let row = Row {
            body: row.body,
            ..next
        };
        let new = Due::of(&id, &row);
        let writes = self.waiting(queue, &id, &row, Some(at.clone()));
        if Together::made(&self.kv, writes).await? == Some(true) {
            self.reindexed(queue, old.as_ref(), None).await;
        } else {
            let wrote = self.wrote(queue, &id, &row, at).await;
            if is_refused(&wrote) {
                self.reindexed(queue, old.as_ref(), None).await;
            }
            let Some(at) = wrote? else {
                return Ok(None);
            };
            self.reindexed(queue, old.as_ref(), new.as_ref()).await;
            if self.is_done(queue, &id).await? {
                self.kv.delete_if(&self.key(HELD, queue, &id), at).await?;
                self.reindexed(queue, new.as_ref(), None).await;
                return Ok(None);
            }
        }
        let delivery = Delivery::new(id, row.body, row.attempts);
        Ok(Some(delivery.claimed(row.claims)))
    }

    /// What has the message `id` of `queue` wait as `row`, in one batch: the
    /// message, where it is at `expected`, its entry, and that it has no mark
    /// of one that was done.
    fn waiting(
        &self,
        queue: &QueueName,
        id: &MessageId,
        row: &Row,
        expected: Option<Versionstamp>,
    ) -> Vec<Write> {
        let message = Write::Set {
            key: self.key(HELD, queue, id),
            value: row.written(),
            expected,
        };
        let entry = Due::of(id, row).map(|entry| Write::Set {
            key: self.entry(queue, &entry),
            value: MARK.as_bytes().to_vec(),
            expected: None,
        });
        let unmarked = Write::Check {
            key: self.key(DONE, queue, id),
            expected: None,
        };
        [Some(message), entry, Some(unmarked)]
            .into_iter()
            .flatten()
            .collect()
    }

    /// Sends `message`, whose event is `body`, to `queue`, once where its id was
    /// sent before: the message and its entry in one write, held to there being
    /// no mark, where the store makes them together. Where it does not, or
    /// something was there already, they are written one after another.
    ///
    /// The message is then written before its mark is looked for: a consumer
    /// makes the mark before it lets go of the message, or with it, so whoever
    /// finds the place free finds the mark as well. Its entry is written last,
    /// as every entry is after its message.
    async fn sent(
        &self,
        queue: &QueueName,
        message: &Outgoing,
        body: String,
    ) -> Result<(), StoreError> {
        let now = self.now();
        let due = later(now, millis(message.delay()));
        let row = Row {
            state: State::Waiting(due),
            attempts: 0,
            claims: now,
            sent_at: now,
            body,
        };
        let writes = self.waiting(queue, message.id(), &row, None);
        if Together::made(&self.kv, writes).await? == Some(true) {
            return Ok(());
        }
        let key = self.key(HELD, queue, message.id());
        let Some(at) = self.kv.set_if(&key, row.written(), None).await? else {
            return Ok(());
        };
        if self.is_done(queue, message.id()).await? {
            self.kv.delete_if(&key, at).await?;
            return Ok(());
        }
        let entry = Due {
            at: due,
            sent_at: now,
            id: message.id().clone(),
            claims: now,
        };
        let key = self.entry(queue, &entry);
        self.kv.set_if(&key, MARK.as_bytes().to_vec(), None).await?;
        Ok(())
    }
}

impl<K: Kv, C: Clock> Backlog for KvQueue<K, C> {
    fn most(&self) -> u32 {
        self.batch
    }

    fn lasts(&self) -> bool {
        self.lasts
    }

    async fn claim(&self, queue: &QueueName) -> Result<Vec<Delivery>, StoreError> {
        let due = self.due(queue).await?;
        // A look that fails is the next one's to make again: what it mends
        // keeps no message from being claimed now.
        let _ = self.looked_over(queue).await;
        if !due.is_empty() {
            // Before they are claimed, so that it takes none of their while. An
            // old mark that is still there keeps no message from being done.
            let _ = self.cleared(queue).await;
        }
        let (mut claimed, mut refused) = (Vec::with_capacity(due.len()), None);
        for found in due {
            let sent = found.row.sent_at;
            match self.claimed(queue, found).await {
                Ok(Some(delivery)) => claimed.push((sent, delivery)),
                Ok(None) => {}
                // It is this message the store refuses, and none of the others.
                Err(error) if error.failed() == FailedKind::Refused => {
                    refused = refused.or(Some(error));
                }
                Err(error) if claimed.is_empty() => return Err(error),
                // Those claimed already are handed over: their tries are
                // counted, and nobody else is given them for a while.
                Err(_) => break,
            }
        }
        if let Some(error) = refused.filter(|_| claimed.is_empty()) {
            return Err(error);
        }
        claimed.sort_by(|(one, first), (other, second)| {
            one.cmp(other).then_with(|| first.id().cmp(second.id()))
        });
        Ok(claimed.into_iter().map(|(_, delivery)| delivery).collect())
    }

    async fn settle(
        &self,
        queue: &QueueName,
        claim: &Claim,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        let id = claim.id();
        let Some((Some(mut row), at)) = self.held(queue, id).await? else {
            return Ok(false);
        };
        if row.claims != claim.number() || !matches!(row.state, State::Waiting(_)) {
            return Ok(false);
        }
        let (now, old) = (self.now(), Due::of(id, &row));
        row.state = match verdict {
            Verdict::Done => {
                row.body = String::new();
                State::Done(now)
            }
            Verdict::Again { after } => State::Waiting(later(now, millis(*after))),
            Verdict::Aside(aside) => State::Aside(now, aside.clone()),
        };
        // Whoever wrote it since it was read claimed it, as nothing else
        // changes a message that waits.
        let Some(at) = self.wrote(queue, id, &row, at).await? else {
            return Ok(false);
        };
        let new = Due::of(id, &row);
        self.reindexed(queue, old.as_ref(), new.as_ref()).await;
        if matches!(verdict, Verdict::Done) {
            // That it is done is written. What is left is the next claim's to
            // tidy where this fails, and no reason to call the work undone.
            let _ = self.tidied(queue, id, now, at).await;
        }
        Ok(true)
    }

    async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        let mut asides = Firsts::new(most, DeadLetter::id);
        let mut walk = Some(self.walk(self.of(HELD, queue)));
        while let Some(page) = walk.take() {
            let (read, next) = page.read().await?;
            walk = next;
            for (id, stamped) in read {
                // Those of one instant are in the order of their ids alone.
                if let Some((at, letter)) = self.letter(queue, id, &stamped.value) {
                    asides.take(at, at, letter);
                }
            }
        }
        let letters = asides.held.into_iter().map(|(_, _, letter)| letter);
        Ok(letters.collect())
    }

    async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let Some((Some(mut row), at)) = self.held(queue, id).await? else {
            return Ok(false);
        };
        if !self.is_aside(&row) {
            return Ok(false);
        }
        row.state = State::Waiting(self.now());
        row.attempts = 0;
        if self.wrote(queue, id, &row, at).await?.is_none() {
            return Ok(false);
        }
        self.reindexed(queue, None, Due::of(id, &row).as_ref())
            .await;
        Ok(true)
    }

    async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        let mut revived = 0_u64;
        let mut walk = Some(self.walk(self.of(HELD, queue)));
        while let Some(page) = walk.take() {
            let (read, next) = page.read().await?;
            walk = next;
            for (id, _) in read {
                revived = revived.saturating_add(u64::from(self.revive(queue, &id).await?));
            }
        }
        Ok(revived)
    }

    async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        match self.held(queue, id).await? {
            // One set aside, or a value that is no message, which is listed as
            // one set aside.
            Some((row, at)) if row.as_ref().is_none_or(|row| self.is_aside(row)) => {
                self.kv.delete_if(&self.key(HELD, queue, id), at).await
            }
            _ => Ok(false),
        }
    }

    async fn forget(&self, queue: &QueueName, older_than: Duration) -> Result<u64, StoreError> {
        let before = self.now().saturating_sub(millis(older_than));
        let mut forgotten = 0_u64;
        let mut walk = Some(self.walk(self.of(DONE, queue)));
        while let Some(page) = walk.take() {
            let (read, next) = page.read().await?;
            walk = next;
            for (
                id,
                Stamped {
                    value,
                    versionstamp,
                },
            ) in read
            {
                // A mark this crate did not write is passed over, as no mark.
                if done_at(&value).is_some_and(|done_at| done_at < before) {
                    let key = self.key(DONE, queue, &id);
                    let let_go = self.kv.delete_if(&key, versionstamp).await?;
                    forgotten = forgotten.saturating_add(u64::from(let_go));
                }
            }
        }
        Ok(forgotten)
    }
}

/// Each message is a value of the store, due once its delay is over; one whose
/// id the queue holds already, or whose work is done and not let go of, is kept
/// once, as it was first sent.
///
/// They are written one after the other: where one fails, those before it were
/// sent, and sending all of them again under their ids sends each once. The
/// queue's name is written in the index of their names before the first of
/// them, so that no queue holds a message the index does not name.
///
/// None is sent where one of them leaves no room in a value of the store for
/// what is told of it, 512 bytes of the largest it holds: the sending is
/// [`Refused`](crate::SenderErrorKind::Refused). One whose id the queue holds
/// or remembers was sent already, and is passed over whatever its size.
impl<K: Kv, C: Clock> Sender for KvQueue<K, C> {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        let mut fitting = Vec::with_capacity(messages.len());
        for message in &messages {
            let body = message.envelope();
            if self.has_room(&body) {
                fitting.push((message, body));
            } else if !self.is_known(queue, message.id()).await? {
                return Err(self.roomless().into());
            }
        }
        if !fitting.is_empty() {
            self.listed(queue).await?;
        }
        for (message, body) in fitting {
            self.sent(queue, message, body).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
