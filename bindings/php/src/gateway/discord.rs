//! `Lunarlight\Gateway\Discord\…`: how a bot names itself to Discord, a
//! session's settings, what another session needs to take one up, and the
//! session itself, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_gateway::discord;

use super::{DiscordEffect, GatewayError, Limits, domains_of, drawing, millis, ms, randomizer};
use crate::backoff::Backoff;
use crate::crypto::Drawn;
use crate::number::count;
use crate::number::whole;
use crate::secret::Secret;
use crate::time::{date, given};

/// How the bot names itself to Discord when it identifies: the events it
/// asks for, the operating system, library and device it names, and its
/// shard. Each setting answers a new one.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Identify")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Identify(discord::Identify);

#[php_impl]
impl Identify {
    /// The bot, asking for the events of `intents`, Discord's bit field, on
    /// the host's operating system, as a library named `lunarlight`, in one
    /// shard.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `intents` is below 0.
    pub fn __construct(intents: i64) -> Result<Self, PhpException> {
        Ok(Self(discord::Identify::new(count(intents, "the intents")?)))
    }

    /// The same, naming the operating system, the library and the device
    /// as the caller says: Discord shows none of them to anyone, and reads
    /// them for its own statistics.
    pub fn properties(&self, os: &str, browser: &str, device: &str) -> Self {
        Self(self.0.clone().properties(os, browser, device))
    }

    /// The same, as shard `id` of `count`, or `null` where `id` is not below
    /// `count`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below 0 or past 32 bits, which
    /// Discord holds them in.
    pub fn shard(&self, id: i64, count: i64) -> Result<Option<Self>, PhpException> {
        let (id, count) = (
            super::shard(id, "the shard")?,
            super::shard(count, "the shards")?,
        );
        Ok(self.0.clone().shard(id, count).map(Self))
    }

    /// The intents it asks for.
    #[php(getter)]
    pub fn get_intents(&self) -> i64 {
        whole(self.0.intents())
    }
}

/// Where a session connects and resumes, how long it waits before it
/// connects again, and how much of a frame it reads. Each setting answers
/// new settings.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Settings")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Settings(discord::Settings);

#[php_impl]
impl Settings {
    /// The gateway, resuming only under `discord.gg`, waiting as
    /// `Backoff`'s standard waits, greeted within `Session::HELLO_WITHIN`
    /// and reading within the default `Limits`.
    pub fn __construct() -> Self {
        Self(discord::Settings::new())
    }

    /// The same, connecting first at `url`, as `GET /gateway/bot` answers
    /// it, with the gateway's query where it names none. A session resumes
    /// with the same query.
    ///
    /// # Errors
    ///
    /// A `GatewayError` of `bad_url` where `url` is not a `wss` URL with a
    /// host and no login.
    pub fn gateway(&self, url: &str) -> Result<Self, PhpException> {
        let settings = self.0.clone().gateway(url);
        settings
            .map(Self)
            .map_err(|refused| GatewayError::thrown(refused, None))
    }

    /// The same, resuming under `domains` alone, each a host name, as where
    /// a proxy stands in front of Discord.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one is no text, and a `HostNameError` where one
    /// is no host name.
    pub fn domains(&self, domains: &ZendHashTable) -> Result<Self, PhpException> {
        let domains = domains_of(domains)?;
        Ok(Self(discord::Settings::domains(self.0.clone(), domains)))
    }

    /// The same, waiting before it connects again as `backoff` says.
    pub fn backoff(&self, backoff: &Backoff) -> Self {
        Self(self.0.clone().backoff(backoff.held()))
    }

    /// The same, closing a connection Discord has not greeted within
    /// `milliseconds` of the session asking for it, and connecting again
    /// after a wait.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `milliseconds` is below 0.
    pub fn hello_within(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let hello = millis(milliseconds, "the wait for a greeting")?;
        Ok(Self(discord::Settings::hello_within(self.0.clone(), hello)))
    }

    /// The same, reading each frame within `limits`.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self(self.0.clone().limits(limits.0))
    }

    /// The same, leaving each wait before connecting again to the caller:
    /// the session connects at the first `tick()` after a loss, which the
    /// caller calls once its own wait is over. The wait Discord itself asks
    /// for is kept.
    pub fn caller_waits(&self) -> Self {
        Self(self.0.clone().caller_waits())
    }
}

/// What a session needs to be taken up again, by this process or another:
/// the session Discord took up, the last sequence number it gave, and where
/// it said to resume. The session id is a credential of sorts: with the
/// token, it takes over the session, so it is a `Secret`, and a method.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Resumable")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Resumable(discord::Resumable);

#[php_impl]
impl Resumable {
    /// The session `sessionId`, whose last sequence number is `sequence`,
    /// to be resumed at `url`, or at the gateway where it is `null`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `sequence` is below 0 or `sessionId` is not
    /// UTF-8, and a `GatewayError` of `bad_url` where `url` is not a `wss`
    /// URL with a host and no login.
    #[php(sensitive(sessionId))]
    pub fn __construct(
        sessionId: &Secret,
        sequence: i64,
        url: Option<&str>,
    ) -> Result<Self, PhpException> {
        let (id, sequence) = (sessionId.text()?, count(sequence, "the sequence")?);
        let made = discord::Resumable::new(id, sequence, url);
        made.map(Self)
            .map_err(|refused| GatewayError::thrown(refused, None))
    }

    /// The session Discord took up.
    pub fn session_id(&self) -> Secret {
        Secret::of_text(self.0.session_id())
    }

    /// The last sequence number Discord gave.
    #[php(getter)]
    pub fn get_sequence(&self) -> i64 {
        whole(self.0.sequence())
    }

    /// Where Discord said to resume, or `null` for the gateway.
    #[php(getter)]
    pub fn get_url(&self) -> Option<String> {
        self.0.url().map(str::to_owned)
    }
}

/// One session with Discord's Gateway, which does no I/O: it is told the
/// time and each frame, and answers the effects to carry out, in order.
/// It identifies with the bot's token, beats at the interval Discord's
/// greeting names, reconnects and resumes where Discord allows it, and
/// stops on the close codes reconnecting cannot help. It holds the token
/// and the randomizer its waits are spread with, and shows neither.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Session")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Session {
    session: discord::Session<Drawn>,
    random: Option<Zval>,
}

#[php_impl]
impl Session {
    /// Where a session connects unless its settings say otherwise.
    const GATEWAY: &str = discord::GATEWAY;

    /// The domain a session resumes under unless its settings say otherwise.
    const DOMAIN: &str = discord::DOMAIN;

    /// How many frames a connection may send in `RATE_WINDOW`.
    const MOST_SENT: usize = discord::MOST_SENT;

    /// The window the rate limit counts in, in milliseconds.
    const RATE_WINDOW: u64 = discord::RATE_WINDOW.as_secs() * 1000;

    /// The most bytes of a frame Discord takes.
    const MOST_PAYLOAD_BYTES: usize = discord::MOST_PAYLOAD_BYTES;

    /// The close code that keeps the session on Discord's side, to be
    /// taken up again.
    const RESUMING_CLOSE: u16 = discord::RESUMING_CLOSE;

    /// The close code that ends the session on Discord's side too.
    const ENDING_CLOSE: u16 = discord::ENDING_CLOSE;

    /// How long a session waits for Discord's greeting unless its settings
    /// say otherwise, in milliseconds.
    const HELLO_WITHIN: u64 = discord::HELLO_WITHIN.as_secs() * 1000;

    /// A session that identifies with `token` as `identify` says, under
    /// `settings`, its waits spread by draws from `random`, a
    /// `Random\Randomizer`, or from PHP's own `random_bytes()` where it is
    /// `null`. A randomizer that throws or gives nothing leaves a wait
    /// unspread, as the crate waits where its source gives nothing.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `token` is not UTF-8, and a `TypeError` where
    /// `random` is no randomizer.
    #[php(sensitive(token))]
    pub fn __construct(
        token: &Secret,
        identify: &Identify,
        settings: &Settings,
        random: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        let (token, random) = (token.text()?, randomizer(random)?);
        let session = discord::Session::new(
            token,
            identify.0.clone(),
            settings.0.clone(),
            Drawn::default(),
        );
        Ok(Self { session, random })
    }

    /// A session that takes up the one `resumable` says, as `__construct`
    /// makes one: its first connection opens where Discord said to resume,
    /// where that is under the session's domains, and resumes rather than
    /// identifying. Where Discord will not have it, it identifies afresh.
    ///
    /// # Errors
    ///
    /// As `__construct`.
    #[php(sensitive(token))]
    pub fn resume_from(
        token: &Secret,
        identify: &Identify,
        settings: &Settings,
        resumable: &Resumable,
        random: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        let (token, random) = (token.text()?, randomizer(random)?);
        let (identify, settings, left) =
            (identify.0.clone(), settings.0.clone(), resumable.0.clone());
        let session =
            discord::Session::resume_from(token, identify, settings, Drawn::default(), left);
        Ok(Self { session, random })
    }

    /// Starts the session at `at`: connects to the gateway. A session that
    /// started already does nothing more.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date.
    pub fn start(&mut self, at: &Zval) -> Result<Vec<DiscordEffect>, PhpException> {
        let now = given(at)?;
        let session = &mut self.session;
        DiscordEffect::all(drawing(self.random.as_ref(), || Ok(session.start(now)))?)
    }

    /// Where the next connection opens: where Discord said to resume, while
    /// the session is taken up again there, or the gateway.
    pub fn url(&self) -> String {
        self.session.url()
    }

    /// The last sequence number Discord gave, which a beat and a resumption
    /// carry.
    pub fn sequence(&self) -> Option<i64> {
        self.session.sequence().map(whole)
    }

    /// The session Discord took up, where it did.
    pub fn session_id(&self) -> Option<Secret> {
        self.session.session_id().map(Secret::of_text)
    }

    /// What another session needs to take this one up, where Discord took
    /// it up and gave a sequence number, and it was not ended on Discord's
    /// side.
    pub fn resumable(&self) -> Option<Resumable> {
        self.session.resumable().map(Resumable)
    }

    /// How often the connection beats, in milliseconds, as Discord's
    /// greeting said: `null` before a connection is greeted, and once it is
    /// lost.
    pub fn beat_every(&self) -> Option<i64> {
        self.session.beat_every().map(ms)
    }

    /// Whether Discord took the session up on the connection it holds: it
    /// dispatched `READY` or `RESUMED` there.
    pub fn taken_up(&self) -> bool {
        self.session.taken_up()
    }

    /// When `tick()` is next to be called: when the next beat is due, when
    /// the session gives up on a greeting, or when it connects again.
    /// `null` before it starts and once it stopped.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws making the date.
    pub fn deadline(&self) -> Result<Option<Zval>, PhpException> {
        self.session.deadline().map(date).transpose()
    }

    /// What to do with the text `frame` the connection received at `at`. A
    /// frame that comes while no connection is open is the last
    /// connection's, and is not read.
    ///
    /// # Errors
    ///
    /// A `GatewayError` where the frame is not JSON, is larger or deeper
    /// than the session's `Limits`, names a member twice, or is not written
    /// as Discord writes one: the session is then as it was. A `TypeError`
    /// where `at` is no date.
    #[php(sensitive(frame))]
    pub fn received(&mut self, at: &Zval, frame: &str) -> Result<Vec<DiscordEffect>, PhpException> {
        let now = given(at)?;
        let session = &mut self.session;
        DiscordEffect::all(drawing(self.random.as_ref(), || {
            session.received(now, frame)
        })?)
    }

    /// What to do now that the connection closed at `at` with `code`, or
    /// was lost or never opened with none: stop where reconnecting cannot
    /// help, start afresh where the session cannot be taken up again, and
    /// otherwise take it up again, each after a wait.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date, and a `ValueError` where `code`
    /// is outside 0 to 65535.
    pub fn closed(
        &mut self,
        at: &Zval,
        code: Option<i64>,
    ) -> Result<Vec<DiscordEffect>, PhpException> {
        let (now, code) = (given(at)?, code.map(super::code).transpose()?);
        let session = &mut self.session;
        let effects = drawing(self.random.as_ref(), || Ok(session.closed(now, code)))?;
        DiscordEffect::all(effects)
    }

    /// What to do now that the time is `at`: beat where a beat is due, or
    /// reconnect where Discord did not acknowledge the last one or did not
    /// greet the connection in time, and connect where the wait before
    /// connecting is over.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date.
    pub fn tick(&mut self, at: &Zval) -> Result<Vec<DiscordEffect>, PhpException> {
        let now = given(at)?;
        let session = &mut self.session;
        DiscordEffect::all(drawing(self.random.as_ref(), || Ok(session.tick(now)))?)
    }

    /// Sends `data`, a JSON value, as the payload of opcode `op` at `at`,
    /// such as a presence update (`3`). The session keeps room in each rate
    /// window for the beats it sends itself.
    ///
    /// # Errors
    ///
    /// A `GatewayError`: `not_ready` before Discord took the session up on
    /// this connection, `reserved` for what the session sends itself,
    /// `bad_payload` where `data` is not JSON, `oversized` past
    /// `MOST_PAYLOAD_BYTES`, and `limited`, with `$retryAfter`, where it
    /// would pass the rate limit. A `ValueError` where `op` is outside 0 to
    /// 255, and a `TypeError` where `at` is no date.
    #[php(sensitive(data))]
    pub fn send(
        &mut self,
        at: &Zval,
        op: i64,
        data: &str,
    ) -> Result<Vec<DiscordEffect>, PhpException> {
        let (now, op) = (given(at)?, super::opcode(op)?);
        let session = &mut self.session;
        DiscordEffect::all(drawing(self.random.as_ref(), || {
            session.send(now, op, data)
        })?)
    }

    /// Ends the session: closes the connection where one is open, with the
    /// code that ends the session on Discord's side too.
    ///
    /// # Errors
    ///
    /// Memory for the effects.
    pub fn stop(&mut self) -> Result<Vec<DiscordEffect>, PhpException> {
        DiscordEffect::all(self.session.stop())
    }

    /// Stops the session here and keeps it on Discord's side, for another
    /// to take up from what `resumable()` answers.
    ///
    /// # Errors
    ///
    /// Memory for the effects.
    pub fn suspend(&mut self) -> Result<Vec<DiscordEffect>, PhpException> {
        DiscordEffect::all(self.session.suspend())
    }
}
