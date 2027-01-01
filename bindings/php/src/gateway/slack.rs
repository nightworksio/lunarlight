//! `Lunarlight\Gateway\Slack\…`: a Socket Mode session's settings and the
//! session itself, over the crate's. Its request for a connection is
//! `http`'s, which the caller's own client sends, and what it came to an
//! `http` response or the `HttpError` of a request nothing answered.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_gateway::slack;

use super::{GatewayError, Limits, SlackEffect, domains_of, drawing, millis, randomizer};
use crate::backoff::Backoff;
use crate::crypto::Drawn;
use crate::http::{HttpError, Request, Response, held, held_by};
use crate::number::count;
use crate::secret::Secret;
use crate::time::{date, given};

/// Where a session asks for a connection and connects, how long it waits
/// before it asks again, and how much of a frame it reads. Each setting
/// answers new settings.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Slack\\Settings")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Settings(slack::Settings);

#[php_impl]
impl Settings {
    /// Slack's Web API, connecting only under `slack.com`, waiting as
    /// `Backoff`'s standard waits, greeted within `Session::HELLO_WITHIN`,
    /// renewing `Session::RENEW_BEFORE` before a connection ends and
    /// reading within the default `Limits`.
    pub fn __construct() -> Self {
        Self(slack::Settings::new())
    }

    /// The same, asking for a connection of the Web API at `api`, as where
    /// a proxy or a test server stands in for Slack's.
    pub fn api(&self, api: &str) -> Self {
        Self(self.0.clone().api(api))
    }

    /// The same, the request for a connection saying it is sent by `agent`
    /// in its `User-Agent`, as an app names itself in each request it sends
    /// Slack's Web API.
    ///
    /// # Errors
    ///
    /// A `GatewayError` of `bad_agent` where `agent` is empty, or holds a
    /// byte the header would not carry as it is written.
    pub fn agent(&self, agent: &str) -> Result<Self, PhpException> {
        let settings = self.0.clone().agent(agent);
        settings
            .map(Self)
            .map_err(|refused| GatewayError::thrown(refused, None))
    }

    /// The same, connecting under `domains` alone, each a host name.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one is no text, and a `HostNameError` where one
    /// is no host name.
    pub fn domains(&self, domains: &ZendHashTable) -> Result<Self, PhpException> {
        let domains = domains_of(domains)?;
        Ok(Self(slack::Settings::domains(self.0.clone(), domains)))
    }

    /// The same, waiting before it asks again as `backoff` says.
    pub fn backoff(&self, backoff: &Backoff) -> Self {
        Self(self.0.clone().backoff(backoff.held()))
    }

    /// The same, closing a connection Slack has not greeted within
    /// `milliseconds` of the session connecting, and asking for another
    /// after a wait.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `milliseconds` is below 0.
    pub fn hello_within(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let hello = millis(milliseconds, "the wait for a greeting")?;
        Ok(Self(slack::Settings::hello_within(self.0.clone(), hello)))
    }

    /// The same, asking for the connection that is to take over
    /// `milliseconds` before the one held ends, and never sooner than
    /// halfway through its lifetime.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `milliseconds` is below 0.
    pub fn renew_before(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let renew = millis(milliseconds, "the margin before a connection ends")?;
        Ok(Self(self.0.clone().renew_before(renew)))
    }

    /// The same, holding a connection for `milliseconds` at most, and for
    /// that long where Slack did not say. Less than ten minutes is those ten.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `milliseconds` is below 0.
    pub fn lasts_at_most(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let lasts = millis(milliseconds, "the longest a connection is held")?;
        Ok(Self(self.0.clone().lasts_at_most(lasts)))
    }

    /// The same, reading each frame within `limits`.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self(self.0.clone().limits(limits.0))
    }
}

/// One Socket Mode session of a Slack app, which does no I/O: it is told
/// the time, what its requests came to and each frame, and answers the
/// effects to carry out, in order. It asks `apps.connections.open` for an
/// address, connects there, hands over each envelope for the caller to
/// acknowledge, opens the next connection before Slack ends the one it
/// holds, and stops where Slack refuses the token or Socket Mode is turned
/// off. Each connection is a number, its link. It holds the app-level token
/// and the randomizer its waits are spread with, and shows neither.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Slack\\Session")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Session {
    session: slack::Session<Drawn>,
    random: Option<Zval>,
}

#[php_impl]
impl Session {
    /// Where a session asks for a connection unless its settings say
    /// otherwise.
    const API: &str = lunarlight_slack::API;

    /// The domain a session connects under unless its settings say
    /// otherwise.
    const DOMAIN: &str = slack::DOMAIN;

    /// The most bytes of Slack's answer to the request for a connection
    /// that are read.
    const MOST_ANSWER_BYTES: usize = slack::MOST_ANSWER_BYTES;

    /// The code a session closes a connection with.
    const CLOSE: u16 = slack::CLOSE;

    /// How long a session waits for Slack's greeting unless its settings
    /// say otherwise, in milliseconds.
    const HELLO_WITHIN: u64 = slack::HELLO_WITHIN.as_secs() * 1000;

    /// How long before a connection ends a session asks for the next unless
    /// its settings say otherwise, in milliseconds.
    const RENEW_BEFORE: u64 = slack::RENEW_BEFORE.as_secs() * 1000;

    /// How long a session holds a connection at most unless its settings
    /// say otherwise, in milliseconds.
    const LONGEST_LIFETIME: u64 = slack::LONGEST_LIFETIME.as_secs() * 1000;

    /// A session of the app whose app-level token is `token`, under
    /// `settings`, its waits spread by draws from `random`, a
    /// `Random\Randomizer`, or from PHP's own `random_bytes()` where it is
    /// `null`. A randomizer that throws or gives nothing leaves a wait
    /// unspread, as the crate waits where its source gives nothing.
    ///
    /// # Errors
    ///
    /// A `GatewayError` of `bad_token` where `token` is empty, or holds a
    /// byte its header would not carry as it is; a `ValueError` where it is
    /// not UTF-8, and a `TypeError` where `random` is no randomizer.
    #[php(sensitive(token))]
    pub fn __construct(
        token: &Secret,
        settings: &Settings,
        random: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        let (token, random) = (token.text()?, randomizer(random)?);
        let session = slack::Session::new(token, settings.0.clone(), Drawn::default());
        let session = session.map_err(|refused| GatewayError::thrown(refused, None))?;
        Ok(Self { session, random })
    }

    /// Starts the session: asks for a connection. A session that started
    /// already does nothing more.
    ///
    /// # Errors
    ///
    /// Memory for the effects.
    pub fn start(&mut self) -> Result<Vec<SlackEffect>, PhpException> {
        SlackEffect::all(self.session.start())
    }

    /// The request that asks Slack for a connection: a `POST` to
    /// `apps.connections.open`, with the app-level token as its bearer. It
    /// holds the token, so it is a method.
    pub fn opening(&self) -> Request {
        Request(Some(self.session.opening()))
    }

    /// When `tick()` is next to be called: the soonest of when the wait
    /// before asking again is over, when the session gives up on a
    /// greeting, and when it asks for the connection that is to take over.
    /// `null` where none of them is to come.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws making the date.
    pub fn deadline(&self) -> Result<Option<Zval>, PhpException> {
        self.session.deadline().map(date).transpose()
    }

    /// What to do with what the request for a connection came to at `at`,
    /// a `Response`, or the `HttpError` of a request nothing answered:
    /// connect where Slack answered with an address, stop where it refused
    /// the token or the address is outside the session's domains, and ask
    /// again after a wait otherwise. An answer that comes while no request
    /// is out changes nothing.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date or `answer` neither of the two.
    pub fn answered(&mut self, at: &Zval, answer: &Zval) -> Result<Vec<SlackEffect>, PhpException> {
        let (now, answer) = (given(at)?, answer_of(answer)?);
        let session = &mut self.session;
        let effects = drawing(self.random.as_ref(), || Ok(session.answered(now, &answer)))?;
        SlackEffect::all(effects)
    }

    /// What to do with the text `frame` the connection `link` received at
    /// `at`. A frame that comes over a connection the session no longer
    /// holds is that connection's last, and is not read.
    ///
    /// # Errors
    ///
    /// A `GatewayError` where the frame is not JSON, is larger or deeper
    /// than the session's `Limits`, names a member twice, or is not written
    /// as Slack writes one: the session is then as it was. A `TypeError`
    /// where `at` is no date, and a `ValueError` where `link` is below 0.
    #[php(sensitive(frame))]
    pub fn received(
        &mut self,
        at: &Zval,
        link: i64,
        frame: &str,
    ) -> Result<Vec<SlackEffect>, PhpException> {
        let (now, link) = (given(at)?, linked(link)?);
        let session = &mut self.session;
        let effects = drawing(self.random.as_ref(), || session.received(now, link, frame))?;
        SlackEffect::all(effects)
    }

    /// The frame that acknowledges the envelope `id`, carrying `payload`, a
    /// JSON value, where the envelope accepts one. It goes over the newest
    /// connection Slack greeted, whichever the envelope came by.
    ///
    /// # Errors
    ///
    /// A `GatewayError`: `not_ready` where no connection is open, and
    /// `bad_payload` where `payload` is not JSON.
    #[php(sensitive(payload))]
    pub fn acknowledge(
        &self,
        id: &str,
        payload: Option<&str>,
    ) -> Result<Vec<SlackEffect>, PhpException> {
        let effects = self.session.acknowledge(id, payload);
        SlackEffect::all(effects.map_err(|refused| GatewayError::thrown(refused, None))?)
    }

    /// What to do now that the connection `link` closed at `at` with
    /// `code`, or was lost or never opened with none: go on over the one
    /// that was to take over from it, or ask for another after a wait.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date, and a `ValueError` where `link`
    /// is below 0 or `code` outside 0 to 65535.
    pub fn closed(
        &mut self,
        at: &Zval,
        link: i64,
        code: Option<i64>,
    ) -> Result<Vec<SlackEffect>, PhpException> {
        let (now, link) = (given(at)?, linked(link)?);
        let code = code.map(super::code).transpose()?;
        let session = &mut self.session;
        let effects = drawing(self.random.as_ref(), || Ok(session.closed(now, link, code)))?;
        SlackEffect::all(effects)
    }

    /// What to do now that the time is `at`: close a connection Slack did
    /// not greet in time, ask for the connection that is to take over from
    /// one Slack is about to end, and ask for a connection where the wait
    /// before asking again is over.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date.
    pub fn tick(&mut self, at: &Zval) -> Result<Vec<SlackEffect>, PhpException> {
        let now = given(at)?;
        let session = &mut self.session;
        SlackEffect::all(drawing(self.random.as_ref(), || Ok(session.tick(now)))?)
    }

    /// Ends the session: closes every connection it holds.
    ///
    /// # Errors
    ///
    /// Memory for the effects.
    pub fn stop(&mut self) -> Result<Vec<SlackEffect>, PhpException> {
        SlackEffect::all(self.session.stop())
    }
}

/// `link`, the number of a connection, as the crate names one.
///
/// # Errors
///
/// A `ValueError` where it is below 0.
fn linked(link: i64) -> Result<slack::Link, PhpException> {
    count(link, "a connection's link").map(slack::Link::new)
}

/// What the request for a connection came to, as PHP handed it over.
///
/// # Errors
///
/// A `TypeError` where it is neither a `Response` nor an `HttpError`.
fn answer_of(
    answer: &Zval,
) -> Result<Result<lunarlight_http::Response, lunarlight_http::HttpError>, PhpException> {
    if let Some(unanswered) = answer.extract::<ClassRef<HttpError>>() {
        return held(unanswered.0.as_ref()).cloned().map(Err);
    }
    let wanted = "a Lunarlight\\Http\\Response or a Lunarlight\\Http\\HttpError was expected";
    held_by::<Response, _>(answer, wanted, |answered| answered.0.as_ref()).map(Ok)
}
