//! An application's webhooks: written with the data they tell of, sent from
//! a job, each subscriber's by itself.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_clock::{Clock, Timer};
use lunarlight_egress::{Egress, Resolver};
use lunarlight_http::base::origin_of;
use lunarlight_http::{Http, Method, Request};
use lunarlight_pace::Failure;
use lunarlight_queue::{Aside, AsideKind, Delivery, MessageId, Outgoing, SqlQueue, Tries, Verdict};
use lunarlight_rand::{Random, draw};
use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::Quoted;
use lunarlight_store::{MigrateError, Sql, Statement, StoreError};

use crate::answered::{Answered, MOST_READ};
use crate::policy::{Unheld, longest};
use crate::pool::at_once;
use crate::record::{Failing, Record, RecordState, Records};
use crate::rule::Rule;
use crate::signed::signed;
use crate::subscriber::{LANE, Notice, OffKind, Subscriber, SubscriberId, Subscribers};

/// How many milliseconds a run begins new deliveries for. A job that fires
/// each minute is done before it fires again, whatever its subscribers do.
const WINDOW: i64 = 20_000;

/// The most subscribers one run asks for.
const MOST_LANES: u16 = 1_000;

/// The most deliveries one subscriber is sent in one run.
const MOST_IN_A_ROW: u32 = 100;

/// How much longer a delivery is claimed for than its request may take, for
/// what is written before and after it.
const MARGIN: Duration = Duration::from_mins(1);

/// How long a subscriber that is down is left alone: half a minute after its
/// first failure, twice as long after each in a row, and a quarter of an
/// hour at most.
const REST: Backoff = Backoff::new(Duration::from_secs(30), Duration::from_mins(15));

/// The media type of an event of CloudEvents 1.0 as JSON.
const EVENT: &str = "application/cloudevents+json; charset=utf-8";

/// Why a delivery to a subscriber that is switched off was not tried.
const OFF: &str = "its subscriber is switched off";

/// Why a delivery to a subscriber the application has no more was not.
const NO_SUCH: &str = "the application has no such subscriber";

/// What a delivery's request says it is sent by.
const AGENT: &str = "lunarlight-webhook-sender";

/// An application's webhooks: what writes each, and what sends them.
///
/// `N` is the application's [`Subscribers`], `H` and `R` the client and the
/// resolver of its [`Egress`], `S` its database, `C` its clock and `D` what
/// draws the spread of a wait. An application keeps one, in an `Arc`, for
/// its handlers and for the job that runs it.
pub struct Webhooks<N, H, R, S, C, D> {
    subscribers: N,
    client: Egress<H, R>,
    records: Records<S>,
    queue: SqlQueue<S, C>,
    clock: C,
    random: D,
    tries: Tries,
    rule: Rule,
    places: usize,
}

/// What it holds is not shown, but what it is held to.
impl<N, H, R, S, C, D> fmt::Debug for Webhooks<N, H, R, S, C, D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Webhooks")
            .field("tries", &self.tries)
            .field("rule", &self.rule)
            .field("places", &self.places)
            .finish_non_exhaustive()
    }
}

/// Thirteen tries over about a day and a half, the second a minute after
/// the first, each later one after twice the wait before and twelve hours at
/// most, spread at random: a subscriber that is down for a night has what it
/// missed by the next day.
pub const TRIES: Tries = Tries {
    attempts: 13,
    backoff: Backoff {
        first: Duration::from_mins(1),
        longest: Duration::from_hours(12),
        jitter: true,
    },
    longest_named: Duration::from_hours(12),
};

/// What one [`Webhooks::run`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Ran {
    /// Deliveries that were taken.
    pub taken: u32,
    /// Deliveries that failed and are tried again.
    pub again: u32,
    /// Deliveries given up on.
    pub given_up: u32,
    /// Deliveries that were not tried, as [`RecordState::Unsent`] says.
    pub unsent: u32,
    /// Whether more may be due: the run ended on its time, or on how much
    /// one run takes on.
    pub more: bool,
}

impl Ran {
    /// The two together.
    const fn and(self, other: Self) -> Self {
        Self {
            taken: self.taken.saturating_add(other.taken),
            again: self.again.saturating_add(other.again),
            given_up: self.given_up.saturating_add(other.given_up),
            unsent: self.unsent.saturating_add(other.unsent),
            more: self.more || other.more,
        }
    }

    /// One more delivery that came to `state`.
    const fn count(&mut self, state: RecordState) {
        let count = match state {
            RecordState::Taken => &mut self.taken,
            RecordState::Again => &mut self.again,
            RecordState::GivenUp => &mut self.given_up,
            RecordState::Unsent => &mut self.unsent,
        };
        *count = count.saturating_add(1);
    }
}

/// Why a run ended before it was done.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RunError {
    /// The database failed.
    Store(StoreError),
    /// The application could not tell of a subscriber, or take a
    /// [`Notice`].
    Subscribers(Failure),
}

impl RunError {
    /// The kind's name, in `snake_case`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Store(_) => "store",
            Self::Subscribers(_) => "subscribers",
        }
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => write!(f, "the webhooks' tables: {error}"),
            Self::Subscribers(failure) => write!(f, "the webhooks' subscribers: {failure}"),
        }
    }
}

impl std::error::Error for RunError {}

impl From<StoreError> for RunError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<Failure> for RunError {
    fn from(failure: Failure) -> Self {
        Self::Subscribers(failure)
    }
}

/// An event no webhook can carry: its id holds a full stop, which Standard
/// Webhooks puts between the parts that are signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unsignable;

impl Unsignable {
    /// The word for this refusal, `unsignable`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unsignable"
    }
}

impl fmt::Display for Unsignable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the id of a webhook's event holds a full stop, which none that is signed may")
    }
}

impl std::error::Error for Unsignable {}

/// What a claimed delivery came to: its state, for the run's count, and
/// whether the subscriber is sent nothing more in this run.
struct Came {
    state: RecordState,
    rests: bool,
}

impl<N, H, R, S, C, D> Webhooks<N, H, R, S, C, D>
where
    S: Sql + Clone,
    C: Clock + Clone,
{
    /// The webhooks of `subscribers`, sent through `client`, kept in the
    /// database `sql` by `clock`, their waits spread by draws from
    /// `random`. Each is tried as [`TRIES`] says, a subscriber is switched
    /// off as [`Rule::STANDARD`] says, and sixteen are sent to at once.
    ///
    /// How long one request may take is the client's policy to say. Ten or
    /// fifteen seconds is what a subscriber should need, as one that has
    /// longer work to do answers first and does it after.
    ///
    /// # Errors
    ///
    /// [`Unheld`] where the client's policy would let a webhook lead into
    /// the network, follow a redirect or wait without end, or leaves names
    /// unchecked though the client could look them up.
    pub fn new(
        subscribers: N,
        client: Egress<H, R>,
        sql: S,
        clock: C,
        random: D,
    ) -> Result<Self, Unheld>
    where
        R: Resolver,
    {
        let claimed = longest(&client)?.saturating_add(MARGIN);
        let queue = SqlQueue::new(sql.clone(), clock.clone(), claimed);
        Ok(Self {
            subscribers,
            client,
            records: Records(sql),
            // Its ids are kept as long as its records are, until `forget`.
            queue: queue
                .map_err(|_| Unheld::Untimed)?
                .batch(1)
                .remembering(Duration::MAX),
            clock,
            random,
            tries: TRIES,
            rule: Rule::STANDARD,
            places: 16,
        })
    }

    /// The same, each delivery held to `tries`.
    #[must_use]
    pub const fn tries(mut self, tries: Tries) -> Self {
        self.tries = tries;
        self
    }

    /// The same, a subscriber switched off as `rule` says.
    #[must_use]
    pub const fn rule(mut self, rule: Rule) -> Self {
        self.rule = rule;
        self
    }

    /// The same, sending to at most `most` subscribers at once, and to at
    /// least one. A subscriber that is slow holds one of the places, so
    /// there are more of them than there are such subscribers at a time. On
    /// Cloudflare Workers six requests are under way at once, and on Spin,
    /// whose requests hold the component until they are answered, one is,
    /// whatever is said here: there a subscriber that is slow holds up the
    /// others as long as its request takes, so the client's policy gives
    /// one a short total.
    #[must_use]
    pub const fn at_once(mut self, most: usize) -> Self {
        self.places = most;
        self
    }

    /// Makes the tables where they are not made, the queue's among them,
    /// through the store's `migrate`, and answers how many migrations this
    /// call ran. Any number of programs may call it at once.
    ///
    /// # Errors
    ///
    /// As the store's `migrate` says.
    pub async fn lay_out(&self) -> Result<usize, MigrateError> {
        let queue = self.queue.lay_out().await?;
        let own = self.records.lay_out().await?;
        Ok(queue.saturating_add(own))
    }

    /// The statements that send `event` to each of `to`: some of the
    /// transaction that saves the data the event tells of, so that both are
    /// kept or neither.
    ///
    /// Which subscribers an event goes to is the application's to say, which
    /// leaves out those it was told are switched off. Written twice under
    /// one id, an event is sent to each of them once.
    ///
    /// # Errors
    ///
    /// [`Unsignable`] where the event's id holds a full stop.
    pub fn statements<'a>(
        &self,
        to: impl IntoIterator<Item = &'a SubscriberId>,
        event: &Outgoing,
    ) -> Result<Vec<Statement>, Unsignable> {
        if event.id().as_str().contains('.') {
            return Err(Unsignable);
        }
        let to = to.into_iter();
        Ok(to
            .map(|one| self.queue.statement(one.lane(), event))
            .collect())
    }

    /// The records of what `to` was sent, at most `most` of them, the latest
    /// first.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says, or holds a row this
    /// did not write.
    pub async fn records(&self, to: &SubscriberId, most: u32) -> Result<Vec<Record>, StoreError> {
        self.records.listed(to, most).await
    }

    /// Why `to` is switched off, where it is.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn switched_off(&self, to: &SubscriberId) -> Result<Option<OffKind>, StoreError> {
        self.records.off(to).await
    }

    /// Switches `to` on, its failures counted from none, and answers whether
    /// it was off. What was set aside meanwhile is sent once
    /// [`resend_all`](Self::resend_all) says so.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn switch_on(&self, to: &SubscriberId) -> Result<bool, StoreError> {
        self.records.switch_on(to).await
    }

    /// Has the delivery `id` to `to` sent again under its id, where it was
    /// given up on or set aside, and answers whether it was.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn resend(&self, to: &SubscriberId, id: &MessageId) -> Result<bool, StoreError> {
        self.queue.revive(to.lane(), id).await
    }

    /// Has every delivery to `to` that was given up on or set aside sent
    /// again, and answers how many.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn resend_all(&self, to: &SubscriberId) -> Result<u64, StoreError> {
        self.queue.revive_all(to.lane()).await
    }

    /// Lets go of the delivery `id` to `to`, which was given up on or set
    /// aside, and answers whether it was. Its record stays.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn discard(&self, to: &SubscriberId, id: &MessageId) -> Result<bool, StoreError> {
        self.queue.discard(to.lane(), id).await
    }

    /// Lets go of the records of what `to` was sent more than `older_than`
    /// ago and is tried no more, and answers how many. An event written
    /// again under an id let go of is sent again.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn forget(&self, to: &SubscriberId, older_than: Duration) -> Result<u64, StoreError> {
        self.queue.forget(to.lane(), older_than).await?;
        let age = i64::try_from(older_than.as_millis()).unwrap_or(i64::MAX);
        let before = self.now().saturating_sub(age);
        self.records.forget(to, before).await
    }

    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> i64 {
        self.clock.now().as_millisecond()
    }
}

impl<N, H, R, S, C, D> Webhooks<N, H, R, S, C, D>
where
    N: Subscribers,
    H: Http,
    R: Resolver + Timer + Clock,
    S: Sql + Clone,
    C: Clock + Clone,
    D: Random,
{
    /// Sends what is due, the subscriber that waited longest first, and
    /// answers what it came to: what an application runs from a job it
    /// schedules, or after a request that wrote an event.
    ///
    /// Each subscriber's are sent one after the other, and those of several
    /// at once, so one that is slow holds up its own alone, but on a host
    /// that sends one request at a time, as [`at_once`](Self::at_once) says.
    /// One that is down is found out by one request, and then rests, each time for longer. It
    /// begins nothing after twenty seconds, so it ends within that and one
    /// request.
    ///
    /// Any number may run at once, on any number of hosts.
    ///
    /// # Errors
    ///
    /// [`RunError`] where the database or the application's subscribers
    /// failed, once every other subscriber was seen to. What was not
    /// written down is sent again, under its id.
    pub async fn run(&self) -> Result<Ran, RunError> {
        let ends = self.now().saturating_add(WINDOW);
        let lanes = self.queue.due(LANE, MOST_LANES.into()).await?;
        let due: Vec<SubscriberId> = lanes.iter().filter_map(SubscriberId::of).collect();
        let mut left = due.into_iter();
        // Asked as a place is free, so that none is begun after the end.
        let open = std::iter::from_fn(|| if self.now() < ends { left.next() } else { None });
        let ran = at_once(open.map(|to| self.served(to, ends)), self.places).await;
        let mut all = Ran {
            more: left.next().is_some() || lanes.len() >= usize::from(MOST_LANES),
            ..Ran::default()
        };
        for one in ran {
            all = all.and(one?);
        }
        Ok(all)
    }

    /// Sends `to` what waits for it, one after the other, until nothing does,
    /// it rests, or the run's end, `ends`, has come.
    async fn served(&self, to: SubscriberId, ends: i64) -> Result<Ran, RunError> {
        let mut ran = Ran::default();
        // What comes of a delivery that is not tried, and why it is not:
        // set aside while its subscriber is off, let go of where there is
        // none.
        let off = self.records.off(&to).await?.is_some();
        let (known, why, verdict) = if off {
            let aside = Aside::new(AsideKind::Refused, OFF);
            (None, OFF, Verdict::Aside(aside))
        } else {
            (self.subscribers.find(&to).await?, NO_SUCH, Verdict::Done)
        };
        for _ in 0..MOST_IN_A_ROW {
            let Some(delivery) = self.queue.claim(to.lane()).await?.pop() else {
                return Ok(ran);
            };
            let came = match &known {
                Some(subscriber) => self.tried(&to, subscriber, &delivery).await?,
                None => self.untried(&to, &delivery, why, &verdict).await?,
            };
            ran.count(came.state);
            if came.rests {
                return Ok(ran);
            }
            if self.now() >= ends {
                break;
            }
        }
        ran.more = true;
        Ok(ran)
    }

    /// Writes `delivery` down as one that was not tried, for `why`, and has
    /// `verdict` be what comes of it.
    async fn untried(
        &self,
        to: &SubscriberId,
        delivery: &Delivery,
        why: &str,
        verdict: &Verdict,
    ) -> Result<Came, RunError> {
        let state = RecordState::Unsent;
        let record = self.record(delivery, state, Some(why), &Answered::unsent(why), 0);
        self.records.unsent(to, &record).await?;
        self.queue.settle(to.lane(), delivery, verdict).await?;
        Ok(Came {
            state,
            rests: false,
        })
    }

    /// Tries `delivery` once, writes down what came of it, tells the
    /// application what it is to know, and settles it last, so that whatever
    /// stops in between has it sent again.
    async fn tried(
        &self,
        to: &SubscriberId,
        subscriber: &Subscriber,
        delivery: &Delivery,
    ) -> Result<Came, RunError> {
        if let Some(lapsed) = self.tries.lapsed(delivery.attempt()) {
            let (state, said) = (RecordState::GivenUp, lapsed.reason().to_owned());
            let record = self.record(delivery, state, Some(&said), &Answered::unsent(&said), 0);
            self.records.unsent(to, &record).await?;
            self.given_up(to, delivery, &lapsed).await?;
            let verdict = Verdict::Aside(lapsed);
            self.queue.settle(to.lane(), delivery, &verdict).await?;
            return Ok(Came {
                state,
                rests: false,
            });
        }
        let began = self.now();
        let answered = self.sent(subscriber, delivery).await;
        let took = self.now().saturating_sub(began);
        let Some(failed) = &answered.failed else {
            let state = RecordState::Taken;
            let record = self.record(delivery, state, None, &answered, took);
            self.records.taken(to, &record).await?;
            let done = Verdict::Done;
            self.queue.settle(to.lane(), delivery, &done).await?;
            return Ok(Came {
                state,
                rests: false,
            });
        };
        let (attempt, failure) = (delivery.attempt(), &failed.failure);
        let drawn = draw(&self.random);
        let verdict = match self.tries.decide(attempt, failure, drawn) {
            // A wait the subscriber names lengthens the tries' own and never
            // shortens it: one that is down for a night may name a second.
            Verdict::Again { after } => {
                let own = self.tries.backoff.wait(attempt.saturating_sub(1), drawn);
                Verdict::Again {
                    after: after.max(own),
                }
            }
            aside => aside,
        };
        let state = if matches!(verdict, Verdict::Aside(_)) {
            RecordState::GivenUp
        } else {
            RecordState::Again
        };
        let record = self.record(delivery, state, Some(failure.reason()), &answered, took);
        let failing = self.records.failed(to, &record).await?;
        if let Verdict::Aside(aside) = &verdict {
            self.given_up(to, delivery, aside).await?;
        }
        let off = self.switched(to, failed.gone, &failing, record.at).await?;
        self.queue.settle(to.lane(), delivery, &verdict).await?;
        if failed.down {
            let grown = REST.wait(failing.failures.saturating_sub(1), None);
            let rest = failure.named().map_or(grown, |named| {
                named.min(self.tries.longest_named).max(grown)
            });
            self.queue.rest(to.lane(), rest).await?;
        }
        Ok(Came {
            state,
            rests: failed.down || off,
        })
    }

    /// Switches `to`, which stands as `failing` at `now`, off where it is
    /// `gone` or the rule says so, once the application was told, and
    /// answers whether it is off.
    async fn switched(
        &self,
        to: &SubscriberId,
        gone: bool,
        failing: &Failing,
        now: i64,
    ) -> Result<bool, RunError> {
        if failing.off {
            return Ok(true);
        }
        let failed_for = now.saturating_sub(failing.since);
        let why = if gone {
            OffKind::Gone
        } else if self.rule.ends(failing.failures, failed_for) {
            OffKind::Failing
        } else {
            return Ok(false);
        };
        let subscriber = to.clone();
        let notice = Notice::SwitchedOff { subscriber, why };
        self.subscribers.told(&notice).await?;
        self.records.switch_off(to, why).await?;
        Ok(true)
    }

    /// Tells the application that `delivery` to `to` is given up on.
    async fn given_up(
        &self,
        to: &SubscriberId,
        delivery: &Delivery,
        aside: &Aside,
    ) -> Result<(), RunError> {
        let notice = Notice::GivenUp {
            subscriber: to.clone(),
            delivery: delivery.id().clone(),
            aside: aside.clone(),
        };
        Ok(self.subscribers.told(&notice).await?)
    }

    /// The record of `delivery`, which came to `state` for `said`.
    fn record(
        &self,
        delivery: &Delivery,
        state: RecordState,
        said: Option<&str>,
        answered: &Answered,
        took: i64,
    ) -> Record {
        Record {
            id: delivery.id().clone(),
            state,
            attempts: delivery.attempt(),
            status: answered.status,
            said: said.map(Quoted::new),
            answer: answered.answer.clone(),
            took,
            at: self.now(),
        }
    }

    /// What came of `delivery`, signed now and sent to `subscriber`.
    async fn sent(&self, subscriber: &Subscriber, delivery: &Delivery) -> Answered {
        let address = subscriber.address();
        let secure = origin_of(&address.expose()).is_some_and(|one| one.starts_with("https://"));
        if !secure {
            return Answered::unsent("its subscriber's address is no https URL");
        }
        let (id, body) = (delivery.id(), delivery.body());
        let headers = match signed(subscriber.keys(), id, body, &self.clock).await {
            Ok(headers) => headers,
            Err(unsigned) => return Answered::unsent(&unsigned.to_string()),
        };
        let mut request = Request::new(Method::Post, address.clone())
            .identified(AGENT)
            .header("Content-Type", SecretText::plain(EVENT))
            .body(body)
            .at_most(MOST_READ);
        for (name, value) in headers {
            request = request.header(name, SecretText::plain(value));
        }
        Answered::of(self.client.send(request).await)
    }
}
