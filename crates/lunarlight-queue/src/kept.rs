//! A queue kept in a key-value store.
//!
//! A host with a key-value store and no SQL database, and a program with
//! neither, which has its memory, keep a queue here. Each message that waits
//! or is set aside is one value, written only through the store's conditional
//! write, and what is left of one whose work is done is a mark of its own.
//!
//! A claim is a write that expects the version that was read: of the consumers
//! that find a message due at once, one writes it, with its try and its claim
//! counted and its instant moved to the end of the claim's while. A verdict is
//! a write that expects the claim's number to be the message's still.
//!
//! A store keeps its keys in no order of time, so each claim reads every
//! message of its queue that waits, a page of them at a time. That is what
//! keeps the first due first, and what makes this a queue for hundreds of
//! messages that wait, and not for many thousands: a database has an index.
//!
//! A message whose work is done is written so first, which is the one write
//! that says it, and its mark is made and its value deleted after. A consumer
//! that stops between the three leaves the rest to the next claim, which finds
//! a message that is done and tidies it away, or a mark beside one that was
//! sent again and lets go of that.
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
use lunarlight_store::{
    Current, Cursor, Kv, MemoryKv, PageSize, Stamped, StoreError, Versionstamp,
};

use crate::backlog::{Backlog, Claim};
use crate::consumer::Delivery;
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::sender::{Outgoing, Sender, SenderError};
use crate::table::{NoVisibility, later, millis};
use crate::tries::{Aside, AsideKind, Verdict};

/// The first word of every value, which tells one of a queue's from anything
/// else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-queue-1";

/// The part of the key the messages that wait or are set aside are under.
const HELD: &str = "held";

/// The part of the key the marks of the messages that are done are under.
const DONE: &str = "done";

/// The part of the key a queue's place among its marks is under, from which the
/// next claim looks for old ones.
const PLACE: &str = "place";

/// How many times a claim looks for marks no other consumer is looking at.
const TRIED: u32 = 3;

/// How many keys are read at a time.
const PAGE: usize = 100;

/// Where a message stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// It waits, and is due at the instant.
    Waiting(i64),
    /// Its work was done at the instant, and it is about to be let go of.
    Done(i64),
    /// It was set aside at the instant, for the reason.
    Aside(i64, Aside),
}

/// A message as it is kept.
#[derive(Clone, PartialEq, Eq)]
struct Row {
    state: State,
    /// How many tries were claimed.
    attempts: u32,
    /// The number of its latest claim. The first is one more than the instant
    /// it was sent at, so that a message let go of and sent again has none of
    /// its earlier numbers.
    claims: i64,
    sent_at: i64,
    body: String,
}

impl Row {
    /// Its value: a line of what is told of it, the reason it was set aside
    /// for where it was, by its length, and its body.
    fn written(&self) -> Vec<u8> {
        let (word, at, reason) = match &self.state {
            State::Waiting(due) => ("waiting", due, ""),
            State::Done(at) => ("done", at, ""),
            State::Aside(at, aside) => (aside.kind().name(), at, aside.reason()),
        };
        let Self {
            attempts,
            claims,
            sent_at,
            body,
            ..
        } = self;
        let length = reason.len();
        format!("{MARK} {word} {at} {attempts} {claims} {sent_at} {length}\n{reason}{body}")
            .into_bytes()
    }

    /// The message `value` keeps, or none where this crate wrote no such value.
    fn read(value: &[u8]) -> Option<Self> {
        let (line, rest) = std::str::from_utf8(value).ok()?.split_once('\n')?;
        let words: Vec<&str> = line.split(' ').collect();
        let [mark, word, at, attempts, claims, sent_at, length] = words.as_slice() else {
            return None;
        };
        if *mark != MARK {
            return None;
        }
        let at = at.parse().ok()?;
        let (reason, body) = rest.split_at_checked(length.parse().ok()?)?;
        let state = match *word {
            "waiting" => State::Waiting(at),
            "done" => State::Done(at),
            kind => State::Aside(at, Aside::new(AsideKind::named(kind)?, reason)),
        };
        Some(Self {
            state,
            attempts: attempts.parse().ok()?,
            claims: claims.parse().ok()?,
            sent_at: sent_at.parse().ok()?,
            body: body.to_owned(),
        })
    }
}

/// A message read from the store: its id, what is kept of it, and the version
/// it was read at.
struct Found {
    id: MessageId,
    row: Row,
    at: Versionstamp,
}

/// The error of a value this queue did not write, which something else did.
fn unlike(what: &str) -> StoreError {
    StoreError::refused(format!("a value among a queue's messages is not {what}"))
}

/// Why a queue in a key-value store cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unkept {
    /// A message would be claimed for no time, as [`NoVisibility`] says.
    NoVisibility,
    /// It is not known that one of the consumers that claim a message at once
    /// gets it: the store's host does not promise that of several writers that
    /// expect the same, one wins.
    Unproven,
}

impl Unkept {
    /// The kind's name, in `snake_case`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoVisibility => NoVisibility.kind(),
            Self::Unproven => "unproven",
        }
    }
}

impl fmt::Display for Unkept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVisibility => NoVisibility.fmt(f),
            Self::Unproven => f.write_str(
                "the store does not promise that one of several writers wins, so two consumers could claim one message",
            ),
        }
    }
}

impl std::error::Error for Unkept {}

impl From<NoVisibility> for Unkept {
    fn from(_: NoVisibility) -> Self {
        Self::NoVisibility
    }
}

/// A queue kept in a key-value store, its time read through a [`Clock`]: what
/// sends to it, claims its messages, and settles each as its consumer's verdict
/// says, as [`SqlQueue`](crate::SqlQueue) does in a table.
///
/// Each claim reads every message of its queue that waits, so it is for a queue
/// of hundreds of them. A sending of several messages is not one transaction:
/// one that fails may have sent the first of them, and sending them all again
/// under their ids sends each once.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_queue::KvQueue;
/// use lunarlight_testkit::{FakeClock, FakeKv};
///
/// let minute = Duration::from_secs(60);
/// assert!(KvQueue::new(FakeKv::default(), FakeClock::default(), minute).is_ok());
///
/// // A store whose host does not promise a single winner is refused, unless the
/// // program says that its handlers may do one message's work twice at once.
/// let unproven = KvQueue::new(FakeKv::unproven(), FakeClock::default(), minute);
/// assert_eq!(unproven.err().map(|refused| refused.kind()), Some("unproven"));
/// let shared = KvQueue::shared(FakeKv::unproven(), FakeClock::default(), minute)?;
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
/// use lunarlight_testkit::{FakeClock, LaggingKv};
///
/// let minute = Duration::from_secs(60);
/// let queue = KvQueue::new(LaggingKv::new(1), FakeClock::default(), minute);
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
    /// The queues kept in `kv`, under the key `lunarlight-queue`, their time
    /// read from `clock`, each message claimed for `visibility` and ten in each
    /// batch. Of the consumers that ask at once, one claims each message. The
    /// id of one that is done is remembered for a day, so that one sent again
    /// is known: see [`remembering`](Self::remembering).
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
            remembered: millis(Duration::from_hours(24)),
            batch: 10,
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

    /// The same, kept under `prefix`: for a store that two applications share,
    /// whose queues may have the same names.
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

    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> i64 {
        self.clock.now().as_millisecond()
    }

    /// The prefix of the messages of `queue` that are kept as `part`.
    fn of(&self, part: &str, queue: &QueueName) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.extend([part.to_owned(), queue.as_str().to_owned()]);
        key
    }

    /// The key of the message `id` of `queue`, kept as `part`.
    fn key(&self, part: &str, queue: &QueueName, id: &MessageId) -> Vec<String> {
        let mut key = self.of(part, queue);
        key.push(id.as_str().to_owned());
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

    /// The message of `queue` that `stamped` keeps under `id`.
    fn found(id: MessageId, stamped: &Stamped) -> Result<Found, StoreError> {
        let row = Row::read(&stamped.value).ok_or_else(|| unlike("a message"))?;
        Ok(Found {
            id,
            row,
            at: stamped.versionstamp.clone(),
        })
    }

    /// The message `id` of `queue`, where it waits, is done or is set aside.
    async fn held(&self, queue: &QueueName, id: &MessageId) -> Result<Option<Found>, StoreError> {
        let stamped = self.kv.get(&self.key(HELD, queue, id)).await?;
        stamped
            .map(|stamped| Self::found(id.clone(), &stamped))
            .transpose()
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
        self.kv.set_if(&key, row.written(), Some(at)).await
    }

    /// Makes the mark of the message `id` of `queue`, whose work was done at
    /// `done_at`, and lets go of what `at` is the version of. A mark that is
    /// there is left as it is. None is made of one done longer ago than is
    /// remembered: it could stand beside a new message sent under the id.
    async fn tidied(
        &self,
        queue: &QueueName,
        id: &MessageId,
        done_at: i64,
        at: Versionstamp,
    ) -> Result<(), StoreError> {
        if done_at >= self.now().saturating_sub(self.remembered) {
            let mark = format!("{MARK} {done_at}").into_bytes();
            let key = self.key(DONE, queue, id);
            self.kv.set_if(&key, mark, None).await?;
        }
        self.kv.delete_if(&self.key(HELD, queue, id), at).await?;
        Ok(())
    }

    /// Lets go of the old ones among the next marks of `queue`, twice as many
    /// marks as a claim hands messages over.
    ///
    /// Of the consumers that take the same stretch at once one moves the place
    /// on, and another takes the stretch after it, or the same one where it has
    /// tried [`TRIED`] times.
    async fn cleared(&self, queue: &QueueName) -> Result<(), StoreError> {
        let mut stretch = self.stretch(queue).await?;
        for _ in 1..TRIED {
            if stretch.is_ours {
                break;
            }
            stretch = self.stretch(queue).await?;
        }
        let before = self.now().saturating_sub(self.remembered);
        for key in stretch.marks {
            let mark = self.kv.get(&key).await?;
            let is_old = |mark: &Stamped| done_at(&mark.value).is_some_and(|done| done < before);
            if let Some(mark) = mark.filter(is_old) {
                self.kv.delete_if(&key, mark.versionstamp).await?;
            }
        }
        Ok(())
    }

    /// The next marks of `queue`, the place moved on past them.
    ///
    /// A place that cannot be read from is let go of, and the next claim starts
    /// at the first mark.
    async fn stretch(&self, queue: &QueueName) -> Result<Stretch, StoreError> {
        let (under, place) = (self.of(DONE, queue), self.of(PLACE, queue));
        let stood = self.kv.get(&place).await?;
        let mut goes_on = stood.as_ref().and_then(|stamped| {
            let text = std::str::from_utf8(&stamped.value).ok()?;
            Cursor::read(text).ok()
        });
        let stood = stood.map(|stamped| stamped.versionstamp);
        let batch = usize::try_from(self.batch).unwrap_or(usize::MAX);
        let mut left = batch.saturating_mul(2);
        let mut marks = Vec::new();
        while left > 0 {
            let most = left.min(PAGE);
            let size = PageSize::new(most).map_err(StoreError::refused)?;
            let page = match self.kv.page(&under, goes_on, size).await {
                Ok(page) => page,
                Err(error) => {
                    if let Some(stood) = stood {
                        self.kv.delete_if(&place, stood).await?;
                    }
                    return Err(error);
                }
            };
            marks.extend(page.keys);
            goes_on = page.next;
            if goes_on.is_none() {
                break;
            }
            left = left.saturating_sub(most);
        }
        let moved = match (goes_on, stood) {
            (Some(next), stood) => {
                let text = next.expose().into_bytes();
                let written = self.kv.set_if(&place, text, stood).await;
                written.map(|written| written.is_some())
            }
            (None, Some(stood)) => self.kv.delete_if(&place, stood).await,
            (None, None) => Ok(true),
        };
        // Where the place could not be written, as in a store that takes few
        // writes of one key, these are looked at all the same.
        let is_ours = moved.unwrap_or(true);
        Ok(Stretch { marks, is_ours })
    }

    /// Claims `found`, a message of `queue` that was due, for the visibility
    /// from this moment on, as the queue may have taken long to read: its
    /// delivery, or none where another claimed it first, or where it was sent
    /// again after its work was done, and is let go of.
    async fn claimed(
        &self,
        queue: &QueueName,
        found: Found,
    ) -> Result<Option<Delivery>, StoreError> {
        let Found { id, mut row, at } = found;
        row.state = State::Waiting(later(self.now(), self.visibility));
        row.attempts = row.attempts.saturating_add(1);
        row.claims = row.claims.saturating_add(1);
        let Some(at) = self.wrote(queue, &id, &row, at).await? else {
            return Ok(None);
        };
        if self.is_done(queue, &id).await? {
            self.kv.delete_if(&self.key(HELD, queue, &id), at).await?;
            return Ok(None);
        }
        let delivery = Delivery::new(id, row.body, row.attempts);
        Ok(Some(delivery.claimed(row.claims)))
    }

    /// Sends `message` to `queue`, once where its id was sent before.
    ///
    /// It is written before its mark is looked for: a consumer makes the mark
    /// before it lets go of the message, so whoever finds the place free finds
    /// the mark as well.
    async fn sent(&self, queue: &QueueName, message: &Outgoing) -> Result<(), StoreError> {
        let now = self.now();
        let row = Row {
            state: State::Waiting(later(now, millis(message.delay()))),
            attempts: 0,
            claims: now,
            sent_at: now,
            body: message.envelope(),
        };
        let key = self.key(HELD, queue, message.id());
        let Some(at) = self.kv.set_if(&key, row.written(), None).await? else {
            return Ok(());
        };
        if self.is_done(queue, message.id()).await? {
            self.kv.delete_if(&key, at).await?;
        }
        Ok(())
    }
}

/// Some of the marks of a queue, for one claim to look at.
struct Stretch {
    /// Their keys.
    marks: Vec<Vec<String>>,
    /// Whether no other consumer that asked at once was handed them.
    is_ours: bool,
}

/// The values under a prefix, read a page of keys at a time and each value by
/// itself, so that a queue of any length is never held whole.
struct Walk<'k, K> {
    kv: &'k K,
    under: Vec<String>,
    after: Option<Cursor>,
}

impl<K: Kv> Walk<'_, K> {
    /// The next page's messages, each its id and its value, and the walk from
    /// there on, or none once every page was read. A message deleted since its
    /// key was read is left out.
    async fn read(self) -> Result<(Vec<(MessageId, Stamped)>, Option<Self>), StoreError> {
        let Self { kv, under, after } = self;
        let size = PageSize::new(PAGE).map_err(StoreError::refused)?;
        let page = kv.page(&under, after, size).await?;
        let mut read = Vec::with_capacity(page.keys.len());
        for key in page.keys {
            let id = key.last().and_then(|id| MessageId::new(id).ok());
            let id = id.ok_or_else(|| unlike("under a message's id"))?;
            if let Some(stamped) = kv.get(&key).await? {
                read.push((id, stamped));
            }
        }
        let after = page.next;
        let next = after.is_some().then_some(Self { kv, under, after });
        Ok((read, next))
    }
}

/// The first `most` of what it is handed, in the order of their instants and
/// then of their ids, and no more held than that.
struct Firsts<T> {
    most: usize,
    id: fn(&T) -> &MessageId,
    held: Vec<(i64, i64, T)>,
}

impl<T> Firsts<T> {
    /// None yet, of at most `most`, each told from another by its `id`.
    fn new(most: u32, id: fn(&T) -> &MessageId) -> Self {
        Self {
            id,
            most: usize::try_from(most).unwrap_or(usize::MAX),
            held: Vec::new(),
        }
    }

    /// Takes `one`, whose instant is `at` and which was sent at `sent`.
    fn take(&mut self, at: i64, sent: i64, one: T) {
        let id = self.id;
        let placed = self.held.binary_search_by(|(held_at, held_sent, held)| {
            (*held_at, *held_sent, id(held).as_str()).cmp(&(at, sent, id(&one).as_str()))
        });
        let (Ok(place) | Err(place)) = placed;
        self.held.insert(place, (at, sent, one));
        self.held.truncate(self.most);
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
        let now = self.now();
        let mut due = Firsts::new(self.batch, |found: &Found| &found.id);
        let mut walk = Some(self.walk(self.of(HELD, queue)));
        while let Some(page) = walk.take() {
            let (read, next) = page.read().await?;
            walk = next;
            for (id, stamped) in read {
                let found = Self::found(id, &stamped)?;
                match found.row.state {
                    State::Waiting(at) if at <= now => due.take(at, found.row.sent_at, found),
                    // It is done whether or not its mark could be made, as in a
                    // store that is full, and keeps no other from being claimed.
                    State::Done(at) => {
                        let _ = self.tidied(queue, &found.id, at, found.at).await;
                    }
                    State::Waiting(_) | State::Aside(..) => {}
                }
            }
        }
        if !due.held.is_empty() {
            // Before they are claimed, so that it takes none of their while. An
            // old mark that is still there keeps no message from being done.
            let _ = self.cleared(queue).await;
        }
        let mut claimed = Vec::with_capacity(due.held.len());
        for (_, sent, found) in due.held {
            match self.claimed(queue, found).await {
                Ok(Some(delivery)) => claimed.push((sent, delivery)),
                Ok(None) => {}
                Err(error) if claimed.is_empty() => return Err(error),
                // Those claimed already are handed over: their tries are
                // counted, and nobody else is given them for a while.
                Err(_) => break,
            }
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
        let Some(Found { id, mut row, at }) = self.held(queue, claim.id()).await? else {
            return Ok(false);
        };
        if row.claims != claim.number() || !matches!(row.state, State::Waiting(_)) {
            return Ok(false);
        }
        let now = self.now();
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
        let Some(at) = self.wrote(queue, &id, &row, at).await? else {
            return Ok(false);
        };
        if matches!(verdict, Verdict::Done) {
            // That it is done is written. What is left is the next claim's to
            // tidy where this fails, and no reason to call the work undone.
            let _ = self.tidied(queue, &id, now, at).await;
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
                let Found { id, row, .. } = Self::found(id, &stamped)?;
                if let State::Aside(at, aside) = row.state {
                    let (body, attempts) = (Some(row.body), row.attempts);
                    let letter = DeadLetter::new(queue.clone(), id, body, attempts, aside);
                    // Those of one instant are in the order of their ids alone.
                    asides.take(at, at, letter);
                }
            }
        }
        let letters = asides.held.into_iter().map(|(_, _, letter)| letter);
        Ok(letters.collect())
    }

    async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let Some(Found { id, mut row, at }) = self.held(queue, id).await? else {
            return Ok(false);
        };
        if !matches!(row.state, State::Aside(..)) {
            return Ok(false);
        }
        row.state = State::Waiting(self.now());
        row.attempts = 0;
        Ok(self.wrote(queue, &id, &row, at).await?.is_some())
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
            Some(Found { row, at, .. }) if matches!(row.state, State::Aside(..)) => {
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
                let done_at = done_at(&value).ok_or_else(|| unlike("the mark of one done"))?;
                if done_at < before {
                    let key = self.key(DONE, queue, &id);
                    let let_go = self.kv.delete_if(&key, versionstamp).await?;
                    forgotten = forgotten.saturating_add(u64::from(let_go));
                }
            }
        }
        Ok(forgotten)
    }
}

/// The instant the mark `value` says the work was done at.
fn done_at(value: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(value).ok()?;
    text.strip_prefix(MARK)?.strip_prefix(' ')?.parse().ok()
}

/// Each message is a value of the store, due once its delay is over; one whose
/// id the queue holds already, or whose work is done and not let go of, is kept
/// once, as it was first sent.
///
/// They are written one after the other: where one fails, those before it were
/// sent, and sending all of them again under their ids sends each once.
impl<K: Kv, C: Clock> Sender for KvQueue<K, C> {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        for message in &messages {
            self.sent(queue, message).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
