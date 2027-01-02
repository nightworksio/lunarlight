//! What takes a claim, renews it and lets it go.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_files::{Below, Files, FilesError, FilesErrorKind, Kept, Place};
use lunarlight_port::{Boxed, Raced, first};

use crate::error::ClaimError;
use crate::fence::Fence;
use crate::presence::{Life, Presence, Present};
use crate::record::{MOST_RECORD_BYTES, Record, is_holder, is_presence};
use crate::watch::Watch;

/// The most names the directory of one claim holds. A claim keeps one file
/// there and a second while it changes hands, so only what a crash left
/// takes more.
pub const MOST_NAMES: usize = 256;

/// How many times a holder renews its claim within its lifetime.
const RENEWALS: u32 = 3;

/// How many renewals in a row may fail before the holder stops: one more
/// would end at the lifetime itself, where another may take the claim.
const MOST_FAILURES: u32 = 2;

/// The longest a waiter sleeps between two looks, unless its caller says
/// otherwise.
const LOOKS: Duration = Duration::from_secs(1);

/// The shortest sleep, so that no wait is a loop with no sleep in it.
const SHORTEST: Duration = Duration::from_millis(1);

/// One claim, held by one holder at a time among every process that reaches
/// its files.
///
/// It is kept in a directory of its own, a file for each time it is taken,
/// named by its [`Fence`]. Taking it is making the file of the next number,
/// which the port does only where nothing stands and in one step, so of the
/// holders that try at once one has it. No file is ever written by two
/// holders, so none needs a write that compares first, which no file system
/// has.
pub struct Claim<F, T, P> {
    files: F,
    timer: T,
    presence: P,
    directory: Below,
    lifetime_ms: u64,
    every: Duration,
    kept: Kept,
    reserves: bool,
}

/// Neither its ports nor its directory is shown, which may name what it
/// guards.
impl<F, T, P> fmt::Debug for Claim<F, T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claim")
            .field("lifetime", &Duration::from_millis(self.lifetime_ms))
            .finish_non_exhaustive()
    }
}

/// A claim that is held. Dropping it is to be gone without a word: the claim
/// goes to the next that asks where the host tells that a holder is gone,
/// and once its lifetime has passed in silence where it does not.
/// [`Claim::release`] lets it go at once.
#[derive(Debug)]
#[must_use = "a claim that is dropped is no longer held"]
pub struct Held {
    fence: Fence,
    record: Record,
    present: Present,
}

impl Held {
    /// The number it is held under, which goes with every write to what the
    /// claim guards.
    #[must_use]
    pub const fn fence(&self) -> Fence {
        self.fence
    }

    /// What its file says.
    #[must_use]
    pub const fn record(&self) -> &Record {
        &self.record
    }
}

/// What asking for a claim came to.
#[derive(Debug)]
pub enum Taken {
    /// It is held by the one who asked.
    Held(Held),
    /// Another holds it.
    Busy {
        /// The number it is held under.
        fence: Fence,
        /// What its file says: who holds it, among the rest.
        record: Record,
    },
    /// Somebody unknown has it: a file stands at the highest number that is
    /// empty, or that is a part of what a claim's file says.
    ///
    /// Somebody is making a claim this moment, which takes one file system a
    /// write, or crashed while they were, or a power cut took the end of their
    /// file. Nothing tells which, so the claim is theirs, and only
    /// [`Claim::seize_unread`] gets past it. Ask once more before a person is
    /// told: one that is being made is read by then.
    Unread {
        /// The number the file has.
        fence: Fence,
    },
    /// Another was taking it in the same moment. Whoever asks again finds it
    /// held, or free.
    Lost,
}

/// What stands in the claim's directory.
#[derive(Default)]
struct Look {
    /// The highest number there, read or not.
    highest: Option<Fence>,
    standing: BTreeMap<Fence, Record>,
    /// The numbers whose files hold no record, or a part of one.
    unread: Vec<Fence>,
}

impl<F: Files, T: Timer, P: Presence> Claim<F, T, P> {
    /// The claim kept in `directory` of `files`, which is its alone. A
    /// holder renews it well within `lifetime`, and one that no host can be
    /// asked after is gone once it was silent for that long.
    ///
    /// # Errors
    ///
    /// [`ClaimError::Lifetime`] for a lifetime below a millisecond, or of
    /// more of them than a claim can write.
    pub fn new(
        files: F,
        timer: T,
        presence: P,
        directory: Below,
        lifetime: Duration,
    ) -> Result<Self, ClaimError> {
        let lifetime_ms = u64::try_from(lifetime.as_millis())
            .ok()
            .filter(|lifetime| *lifetime > 0)
            .ok_or(ClaimError::Lifetime)?;
        let quarter = lifetime.checked_div(4).unwrap_or(LOOKS);
        Ok(Self {
            files,
            timer,
            presence,
            directory,
            lifetime_ms,
            every: quarter.clamp(SHORTEST, LOOKS),
            kept: Kept::OWNER,
            reserves: false,
        })
    }

    /// The same, looked at every `every` by [`wait`](Self::wait), a
    /// millisecond at the least. Unless it is said, that is a quarter of the
    /// lifetime, and at most a second.
    #[must_use]
    pub fn looking_every(self, every: Duration) -> Self {
        Self {
            every: every.max(SHORTEST),
            ..self
        }
    }

    /// The same, with its files made as `kept` says. Unless it is said, only
    /// their owner reads them, so processes of several users that share a
    /// claim say otherwise. Whether its file is
    /// [named whole](Kept::named_whole) is not read from it:
    /// [`reserving`](Self::reserving) says that.
    #[must_use]
    pub fn kept(self, kept: Kept) -> Self {
        Self { kept, ..self }
    }

    /// The same, its number reserved by an empty file before it is filled, where
    /// `reserves` says so and the file system has no way to give a whole file
    /// its name, as exFAT has none on a Mac. Unless it is said, the claim is
    /// refused there as
    /// [`FilesErrorKind::Unsupported`](lunarlight_files::FilesErrorKind::Unsupported).
    /// On any other file system it makes no difference.
    ///
    /// Two never hold the claim by it, as everybody reads an empty file as held
    /// by somebody unknown, [`Taken::Unread`], whether they ask for this or not.
    /// The price is a crash in that one moment: nothing tells it from somebody
    /// who is still at it, so the claim is taken no more until a person says
    /// that it is to be, by [`seize_unread`](Self::seize_unread).
    #[must_use]
    pub fn reserving(self, reserves: bool) -> Self {
        Self { reserves, ..self }
    }

    /// Takes the claim for `holder` where it is free, or its holder is known
    /// to be gone, in one look that waits for nothing. A holder that can
    /// only be judged by its silence keeps it: [`wait`](Self::wait) sees how
    /// long it is silent.
    ///
    /// # Errors
    ///
    /// [`ClaimError::Holder`] for a name no claim holds, before anything is
    /// asked; and otherwise as the files or the host refuse, or where
    /// something that is no claim stands in the directory.
    pub async fn take(&self, holder: &str) -> Result<Taken, ClaimError> {
        self.take_watching(holder, &mut Watch::new(), Duration::ZERO)
            .await
    }

    /// Takes the claim for `holder`, looking again and again for `bound` at
    /// most. It answers [`Taken::Held`] as soon as it has the claim, and
    /// what the last look came to where the bound has passed.
    ///
    /// Who has waited longest does not go first: each look takes its
    /// chance. Within one process a lock such as `lunarlight-lock`'s, held
    /// around the wait, keeps the order.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take), at the first look that fails.
    pub async fn wait(&self, holder: &str, bound: Duration) -> Result<Taken, ClaimError> {
        let mut watch = Watch::new();
        let mut taken = self
            .take_watching(holder, &mut watch, Duration::ZERO)
            .await?;
        for pause in pauses(bound, self.every) {
            if matches!(taken, Taken::Held(_)) {
                break;
            }
            self.timer.sleep(pause).await;
            taken = self.take_watching(holder, &mut watch, pause).await?;
        }
        Ok(taken)
    }

    /// As [`take`](Self::take), for a caller that looks on a schedule of its
    /// own: `watch` is kept between two looks, and `slept` is how long the
    /// caller slept since the one before.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take).
    pub async fn take_watching(
        &self,
        holder: &str,
        watch: &mut Watch,
        slept: Duration,
    ) -> Result<Taken, ClaimError> {
        if !is_holder(holder) {
            return Err(ClaimError::Holder);
        }
        let look = self.look().await?;
        watch.look(&look.standing, slept);
        self.take_over(holder, look, watch, Seized::Nothing).await
    }

    /// Takes the claim for `holder` from whoever holds it under `from`,
    /// whether they live or not: for a person who looked at what holds up a
    /// job, by [`Taken::Busy`] or [`standing`](Self::standing), and says that
    /// it is to hold it up no longer.
    ///
    /// `from` is the number they saw. A claim that another took since is
    /// that other's, and answered as [`take`](Self::take) answers it: nobody
    /// loses a claim the person did not look at.
    ///
    /// Nothing stops the one who held it. They find out as they next ask:
    /// [`renew`](Self::renew) and [`release`](Self::release) answer `false`
    /// and [`holds`](Self::holds) does, and [`during`](Self::during) drops
    /// the work and answers `None`, within a third of the lifetime. What
    /// they write until then is held off by its lower [`Fence`] alone. So
    /// where the guarded thing keeps no fence, whoever seizes a claim waits
    /// for that long before they touch it, or ends the other first.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take).
    pub async fn seize(&self, holder: &str, from: Fence) -> Result<Taken, ClaimError> {
        if !is_holder(holder) {
            return Err(ClaimError::Holder);
        }
        let look = self.look().await?;
        self.take_over(holder, look, &Watch::new(), Seized::Held(from))
            .await
    }

    /// Takes the claim for `holder` past the file numbered `from`, which nobody
    /// can read: for a person who was told [`Taken::Unread`] and says that
    /// whoever was making it is gone.
    ///
    /// Nothing else gets past one, not its age, not a holder that is known to
    /// be gone, and not [`seize`](Self::seize), as no file says whose it is.
    /// Where the file reads by then, its maker came to the end, and it is
    /// answered as [`take`](Self::take) answers it: the person saw no holder,
    /// and takes the claim from none.
    ///
    /// Whoever was making it may be slow and not gone. They look once their
    /// file is written, find the higher number, and take theirs away. Whoever
    /// held the claim before, under a lower number, finds the same as they next
    /// ask, as the one of [`seize`](Self::seize) does.
    ///
    /// # Errors
    ///
    /// As [`take`](Self::take).
    pub async fn seize_unread(&self, holder: &str, from: Fence) -> Result<Taken, ClaimError> {
        if !is_holder(holder) {
            return Err(ClaimError::Holder);
        }
        let look = self.look().await?;
        self.take_over(holder, look, &Watch::new(), Seized::Unread(from))
            .await
    }

    /// Takes the claim where all that stands in `look` is over, as `watch`
    /// judges it, or is `seized`.
    async fn take_over(
        &self,
        holder: &str,
        look: Look,
        watch: &Watch,
        seized: Seized,
    ) -> Result<Taken, ClaimError> {
        if let Some(fence) = look.unread()
            && seized != Seized::Unread(fence)
        {
            return Ok(Taken::Unread { fence });
        }
        for (fence, record) in look.standing.iter().rev() {
            if !seized.passes(&look, *fence) && !self.is_over(*fence, record, watch).await {
                return Ok(Taken::Busy {
                    fence: *fence,
                    record: record.clone(),
                });
            }
        }
        let fence = look.highest.map_or(Fence::FIRST, Fence::next);
        let present = self.presence.enter().await?;
        let presence = present.name().filter(|name| is_presence(name));
        let record = Record::taken(holder, self.lifetime_ms, presence);
        let held = Held {
            fence,
            record,
            present,
        };
        self.make(held, &look, seized).await
    }

    /// Whether what `record` says is over: let go of, by a holder that is
    /// gone, or by one that was silent for too long where the host cannot
    /// say.
    async fn is_over(&self, fence: Fence, record: &Record, watch: &Watch) -> bool {
        if record.is_free() {
            return true;
        }
        let life = match record.presence() {
            Some(presence) => self.presence.ask(presence).await,
            None => Life::Unknown,
        };
        match life {
            Life::Lives => false,
            Life::Gone => true,
            Life::Unknown => watch.is_silent(fence),
        }
    }

    /// Makes the file of `held`, and looks once more: `judged` is what was
    /// found over before it, or is `seized`.
    async fn make(&self, held: Held, judged: &Look, seized: Seized) -> Result<Taken, ClaimError> {
        let path = self.path(held.fence)?;
        let written = held.record.to_string().into_bytes();
        // A number is a claim from the moment its file is there. One that could
        // stand empty first is made where the caller asks for it alone, as a
        // crash in that moment holds everybody off.
        let kept = self.kept.named_whole(!self.reserves);
        let made = self.files.create(&path, written, kept).await;
        if !matches!(made, Ok(true)) {
            if made.as_ref().is_err_and(is_unflushed) {
                // It is there, and a power cut may take it away again: the
                // next holder would have a number this one wrote with. So
                // nobody holds the claim by it.
                self.files.remove(&path).await.ok();
            }
            self.forget(held).await;
            return made.map(|_| Taken::Lost).map_err(ClaimError::from);
        }
        // A holder that was only slow may have renewed since it was judged.
        // It writes and then looks, and this makes a file and then looks, so
        // at least one of the two sees the other.
        match self.is_alone(&held, judged, seized).await {
            Ok(true) => {
                self.clear(judged).await?;
                Ok(Taken::Held(held))
            }
            other => {
                let removed = self.files.remove(&path).await;
                self.forget(held).await;
                other?;
                // One that a power cut brings back is of a holder that is gone.
                if let Err(error) = removed
                    && !is_unflushed(&error)
                {
                    return Err(error.into());
                }
                Ok(Taken::Lost)
            }
        }
    }

    /// Whether `held` is the claim, and all that stands beside it is what
    /// was `judged`, or let go of since. The holder it is `seized` from may
    /// have renewed it: it is heard, and loses the claim all the same.
    async fn is_alone(
        &self,
        held: &Held,
        judged: &Look,
        seized: Seized,
    ) -> Result<bool, ClaimError> {
        let look = self.look().await?;
        let over = |(fence, record): (&Fence, &Record)| {
            let was = judged.standing.get(fence);
            *fence == held.fence
                || record.is_free()
                || was == Some(record)
                || (seized.passes(judged, *fence) && was.is_some_and(|was| record.is_of(was)))
        };
        Ok(look.is_held(held) && look.standing.iter().all(over))
    }

    /// Takes away the files of the holders that were `judged`, which
    /// nothing reads again, and those that were not read. One that cannot be
    /// taken away is judged again by the next that takes the claim.
    async fn clear(&self, judged: &Look) -> Result<(), ClaimError> {
        for fence in &judged.unread {
            self.files.remove(&self.path(*fence)?).await.ok();
        }
        for (fence, record) in &judged.standing {
            let path = self.path(*fence)?;
            self.files.remove(&path).await.ok();
            if let Some(presence) = record.presence() {
                self.presence.forget(presence).await;
            }
        }
        Ok(())
    }

    /// Lets the presence of `held` go, and clears away what is left of it.
    async fn forget(&self, held: Held) {
        let Held {
            record, present, ..
        } = held;
        drop(present);
        if let Some(presence) = record.presence() {
            self.presence.forget(presence).await;
        }
    }

    /// Renews `held` for another lifetime, and answers whether it is held
    /// still. Where it is not, another has it, and the holder stops.
    ///
    /// A holder whose machine slept past its lifetime learns here that it
    /// lost its claim. What it wrote before it asked is held off by its
    /// [`fence`](Held::fence) alone.
    ///
    /// # Errors
    ///
    /// As the files refuse, or where something that is no claim stands in
    /// the directory. Whether the claim is held is not known then: the
    /// holder may ask again until its lifetime since the last renewal has
    /// passed.
    pub async fn renew(&self, held: &mut Held) -> Result<bool, ClaimError> {
        if !self.holds(held).await? {
            return Ok(false);
        }
        let path = self.path(held.fence)?;
        // Counted before it is written: a write that fails and was made all
        // the same, as over a network, is followed by one that differs.
        held.record = held.record.renewed();
        self.says(&path, &held.record).await?;
        let still = self.holds(held).await?;
        if !still {
            // Another is taking the claim, and may have cleared this file
            // away already. It is left as one that is let go of and not
            // removed: the other saw it renewed, perhaps, and takes its own
            // away, and with neither there the numbers would begin again
            // below a fence that was written with.
            self.says(&path, &held.record.released()).await?;
        }
        Ok(still)
    }

    /// Writes `record` over the one at `path`, which the same holder wrote.
    ///
    /// One that is in its place and not flushed is heard. A power cut may
    /// bring the one before it back, and ends its holder with it: either
    /// says so to whoever asks after them.
    async fn says(&self, path: &Below, record: &Record) -> Result<(), ClaimError> {
        let written = record.to_string().into_bytes();
        match self.files.write(path, written, self.kept).await {
            Err(error) if !is_unflushed(&error) => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// Whether `held` is the claim as it stands. It says so of one moment:
    /// what is written after it goes with the [`fence`](Held::fence).
    ///
    /// # Errors
    ///
    /// As [`renew`](Self::renew).
    pub async fn holds(&self, held: &Held) -> Result<bool, ClaimError> {
        Ok(self.look().await?.is_held(held))
    }

    /// What `work` answers, with `held` renewed before it begins and three
    /// times in each lifetime beside it; `None` where the claim was lost,
    /// and then the work is dropped where it stands, or never begun.
    ///
    /// The work goes on for no longer than a lifetime after the last renewal
    /// that was heard was asked for, whatever holds up the next: a disk that
    /// does not answer, or one that holds the thread. The timer counts that
    /// lifetime, so it is one whose waits do not hold the thread. A machine
    /// that sleeps may stop it too, and then the [`fence`](Held::fence) alone
    /// holds off what the work writes as it wakes.
    ///
    /// The work waits while a renewal is written.
    ///
    /// # Errors
    ///
    /// Where the first renewal fails, before the work begins, or two in a
    /// row after it do, as [`renew`](Self::renew) does; and
    /// [`ClaimError::Late`] where a lifetime passed with none heard. The work
    /// is dropped then too.
    pub async fn during<W: Future + Send>(
        &self,
        held: &mut Held,
        work: W,
    ) -> Result<Option<W::Output>, ClaimError> {
        let lifetime = Duration::from_millis(self.lifetime_ms);
        let third = lifetime.checked_div(RENEWALS).unwrap_or(lifetime);
        let pause = third.max(SHORTEST);
        let mut work = Box::pin(work);
        let mut failures = 0_u32;
        // Over once the last renewal that was heard says nothing any more.
        let mut over = self.counting(lifetime);
        if !self.renewed_within(held, &mut over).await? {
            return Ok(None);
        }
        loop {
            // A renewal that held the thread kept the timer from being heard.
            // Of two waits the one that is over first is told first, so this
            // hears it before the work goes on.
            if let Raced::One(()) = first(&mut over, self.timer.sleep(SHORTEST)).await {
                return Err(ClaimError::Late);
            }
            let paused = first(&mut work, self.timer.sleep(pause));
            match first(&mut over, paused).await {
                Raced::One(()) => return Err(ClaimError::Late),
                Raced::Other(Raced::One(done)) => return Ok(Some(done)),
                Raced::Other(Raced::Other(())) => {}
            }
            // Counted from before it is written: whoever waits counts from
            // when it sees what was.
            let next = self.counting(lifetime);
            match self.renewed_within(held, &mut over).await {
                Ok(true) => {
                    failures = 0;
                    over = next;
                }
                Ok(false) => return Ok(None),
                Err(error) => {
                    failures = failures.saturating_add(1);
                    if failures >= MOST_FAILURES || error == ClaimError::Late {
                        return Err(error);
                    }
                }
            }
        }
    }

    /// A wait of `lifetime` that has begun: a timer may count from when its
    /// wait is first asked after.
    fn counting(&self, lifetime: Duration) -> Boxed<'_, ()> {
        let mut wait: Boxed<'_, ()> = Box::pin(self.timer.sleep(lifetime));
        // One that is over already says so again to whoever races it next.
        let begun = lunarlight_port::poll_once(wait.as_mut());
        if begun.is_ready() {
            return Box::pin(std::future::ready(()));
        }
        wait
    }

    /// As [`renew`](Self::renew), given up on once `over` is.
    async fn renewed_within(
        &self,
        held: &mut Held,
        over: &mut Boxed<'_, ()>,
    ) -> Result<bool, ClaimError> {
        match first(self.renew(held), over).await {
            Raced::One(renewed) => renewed,
            Raced::Other(()) => Err(ClaimError::Late),
        }
    }

    /// Lets `held` go, so that the next that asks takes the claim at once,
    /// and answers whether it was held still. Where another has it, nothing
    /// of the other's is touched.
    ///
    /// Its file stays, as one that is free: the next holder's number is one
    /// higher.
    ///
    /// # Errors
    ///
    /// As [`renew`](Self::renew). The holder is gone all the same, as one
    /// that dropped its claim is.
    pub async fn release(&self, held: Held) -> Result<bool, ClaimError> {
        let still = self.holds(&held).await?;
        if still {
            let path = self.path(held.fence)?;
            self.says(&path, &held.record.released()).await?;
        }
        self.forget(held).await;
        Ok(still)
    }

    /// The number the claim was last taken under and what its file says,
    /// [`free`](Record::is_free) where it was let go of, or no record where the
    /// file is not read, as [`Taken::Unread`] says; `None` where nobody ever
    /// took it. Whether its holder lives is not asked.
    ///
    /// # Errors
    ///
    /// As [`renew`](Self::renew).
    pub async fn standing(&self) -> Result<Option<(Fence, Option<Record>)>, ClaimError> {
        let mut look = self.look().await?;
        if let Some(fence) = look.unread() {
            return Ok(Some((fence, None)));
        }
        let standing = look.standing.pop_last();
        Ok(standing.map(|(fence, record)| (fence, Some(record))))
    }

    /// What stands in the claim's directory. A name that is no number is
    /// not looked at: a file that is being written has one.
    async fn look(&self) -> Result<Look, ClaimError> {
        let mut look = Look::default();
        let place = Place::Below(&self.directory);
        let entries = self.files.list(place, MOST_NAMES).await?;
        for entry in entries.unwrap_or_default() {
            let Some(fence) = Fence::read(entry.name()) else {
                continue;
            };
            look.highest = look.highest.max(Some(fence));
            let path = self.path(fence)?;
            // One that is gone since it was listed was cleared away by the
            // holder of a higher one.
            if let Some(bytes) = self.files.read(&path, MOST_RECORD_LENGTH).await? {
                match Record::read(&bytes) {
                    Ok(record) => {
                        look.standing.insert(fence, record);
                    }
                    Err(_) if Record::is_cut(&bytes) => look.unread.push(fence),
                    Err(error) => {
                        return Err(ClaimError::Foreign {
                            path: path.as_str().to_owned(),
                            error,
                        });
                    }
                }
            }
        }
        Ok(look)
    }

    /// The file of `fence`.
    fn path(&self, fence: Fence) -> Result<Below, ClaimError> {
        let path = Below::new(&format!("{}/{fence}", self.directory))
            .map_err(|error| FilesError::new(FilesErrorKind::Refused, &self.directory, error))?;
        Ok(path)
    }
}

/// What a person says the claim is taken from, whoever holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seized {
    Nothing,
    /// The holder they saw under this number.
    Held(Fence),
    /// Somebody unknown, whose file at this number nobody can read.
    Unread(Fence),
}

impl Seized {
    /// Whether the holder that stands in `look` under `fence` is passed,
    /// whether they live or not: the one that is named, and with an unread file
    /// each up to it, where none that is read stands itself. Its maker judged those over before it took the number,
    /// and each finds itself overtaken by it as it next looks.
    fn passes(self, look: &Look, fence: Fence) -> bool {
        match self {
            Self::Nothing => false,
            Self::Held(from) => from == fence,
            Self::Unread(from) => look.unread.contains(&from) && fence <= from,
        }
    }
}

impl Look {
    /// The number somebody unknown has: the highest, where its file is not
    /// read. Below a higher number a file that is not read is nobody's: its
    /// maker looks once it is written, and gives way to the higher.
    fn unread(&self) -> Option<Fence> {
        self.highest.filter(|highest| self.unread.contains(highest))
    }

    /// Whether `held` is the highest there, and its file says what it wrote.
    fn is_held(&self, held: &Held) -> bool {
        self.highest == Some(held.fence)
            && self
                .standing
                .get(&held.fence)
                .is_some_and(|record| record.is_of(&held.record))
    }
}

/// Whether what `error` is of was done, and only not flushed.
fn is_unflushed(error: &FilesError) -> bool {
    error.reason() == FilesErrorKind::Unflushed
}

/// [`MOST_RECORD_BYTES`], as the files port counts them.
const MOST_RECORD_LENGTH: u64 = MOST_RECORD_BYTES as u64;

/// The sleeps of a wait of `bound` that looks `every` so long, the last of
/// them shorter where the bound asks for it.
fn pauses(bound: Duration, every: Duration) -> impl Iterator<Item = Duration> + Send {
    let whole = bound
        .as_nanos()
        .checked_div(every.as_nanos())
        .unwrap_or_default();
    let mut left = bound;
    (0..=whole).filter_map(move |_| {
        let pause = left.min(every);
        left = left.saturating_sub(pause);
        (!pause.is_zero()).then_some(pause)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unread_file_that_is_there_passes_each_below_it_and_one_that_is_not_none() {
        let fence = |number| Fence::read(number).unwrap();
        let look = Look {
            unread: vec![fence("3")],
            ..Look::default()
        };
        let unread = Seized::Unread(fence("3"));
        assert!(unread.passes(&look, fence("2")));
        assert!(!unread.passes(&look, fence("4")));
        assert!(!Seized::Unread(fence("5")).passes(&look, fence("2")));
    }

    #[test]
    fn a_wait_sleeps_for_its_bound_and_no_longer() {
        let ms = Duration::from_millis;
        let slept = |bound, every| pauses(ms(bound), ms(every)).collect::<Vec<_>>();
        assert_eq!(slept(0, 10), Vec::<Duration>::new());
        assert_eq!(slept(5, 10), [ms(5)]);
        assert_eq!(slept(20, 10), [ms(10), ms(10)]);
        assert_eq!(slept(25, 10), [ms(10), ms(10), ms(5)]);
    }
}
