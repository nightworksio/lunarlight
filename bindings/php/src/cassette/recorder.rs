//! `Lunarlight\Cassette\Recorder`: sends each request through the
//! application's own client, and records it with its answer.
//!
//! The crate's recorder sends through a client port and reads a clock, and
//! both are PHP's: the port calls the callable PHP handed over, and the
//! clock reads the moment PHP's clock told just before. Each is set for the
//! one call that runs on PHP's thread, and the call is done before it
//! returns.

use std::cell::Cell;
use std::task::Poll;

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use jiff::Timestamp;
use lunarlight_http::{Http as _, UnansweredKind};

use super::{Cassette, Refused, Scrub};
use crate::http::{HttpError, Request, Response, held, held_by};
use crate::{calling, failure, time};

thread_local! {
    /// The moment PHP's clock told last, which the crate's recorder reads
    /// as its clock's.
    static TOLD: Cell<Timestamp> = const { Cell::new(Timestamp::UNIX_EPOCH) };
    /// The call a recorder's client is asked in, while a recorder sends on
    /// this thread.
    static ASKING: Cell<Option<Asking>> = const { Cell::new(None) };
}

/// The clock the crate's recorder reads: the moment PHP's clock told just
/// before.
#[derive(Debug, Clone, Copy, Default)]
struct Told;

impl lunarlight_clock::Clock for Told {
    fn now(&self) -> Timestamp {
        TOLD.with(Cell::get)
    }
}

/// The client the crate's recorder sends through: the callable of the
/// recorder that sends on this thread.
#[derive(Debug, Clone, Copy, Default)]
struct Client;

impl lunarlight_http::Http for Client {
    fn send(&self, request: lunarlight_http::Request) -> impl Future<Output = Answer> + Send {
        // A request given up on is one the recorder leaves out, as it leaves
        // out one no client sends. It is made before it is known to be
        // needed, as the request is handed on.
        let given_up = lunarlight_http::HttpError::new(
            UnansweredKind::Unsendable,
            &request.url,
            "the application's client gave it up",
        );
        let answer = ASKING.take().and_then(|mut asking| {
            let answer = asking.ask(request);
            ASKING.set(Some(asking));
            answer
        });
        std::future::ready(answer.unwrap_or(Err(given_up)))
    }
}

/// What the client port answers the crate's recorder.
type Answer = Result<lunarlight_http::Response, lunarlight_http::HttpError>;

/// The call a recorder's client is asked in: the callable, the clock that
/// is told once it answers, and what PHP is told of it after.
struct Asking {
    client: Zval,
    clock: Option<Zval>,
    went: Option<Went>,
}

/// What the client made of a request.
enum Went {
    /// It answered, and the recorder answers what it did.
    Answered,
    /// It threw this `HttpError`, which is recorded and thrown again.
    Unanswered(Zval),
    /// It threw something else, or the clock did, which leaves the request
    /// out and is thrown as it is.
    Threw(PhpException),
}

impl Asking {
    /// What the client makes of `request`, as the crate's recorder is
    /// answered it, or nothing where it was given up on; what PHP is told
    /// of it is kept in `went`.
    fn ask(&mut self, request: lunarlight_http::Request) -> Option<Answer> {
        let (went, answer) = match self.asked(request) {
            Ok((went, answer)) => (went, Some(answer)),
            Err(thrown) => (Went::Threw(thrown), None),
        };
        self.went = Some(went);
        answer
    }

    /// What the client makes of `request`, and then what the clock tells.
    ///
    /// # Errors
    ///
    /// What it throws that is no `HttpError`, which stays thrown, a
    /// `TypeError` where it answers no `Response`, and what the clock
    /// throws.
    fn asked(&self, request: lunarlight_http::Request) -> Result<(Went, Answer), PhpException> {
        let reads = request.reads();
        let handed = Request(Some(request)).into_zval(false)?;
        let client = ZendCallable::new(&self.client)?;
        let answered = calling::call(&client, vec![&handed]);
        let unanswered = ExecutorGlobals::get()
            .exception()
            .and_then(ZendClassObject::<HttpError>::from_zend_obj)
            .and_then(|error| error.try_borrow().ok()?.0.clone());
        if let Some(error) = unanswered {
            // It is taken, as PHP's clock is asked before it is thrown
            // again, and PHP runs nothing while one is pending.
            let thrown = ExecutorGlobals::take_exception().into_zval(false)?;
            tell(self.clock.as_ref())?;
            return Ok((Went::Unanswered(thrown), Err(error)));
        }
        let answered = answered.map_err(|_| failure::thrown())?;
        let wanted = "a client answers an Http\\Response";
        let answered = held_by::<Response, _>(&answered, wanted, |answered| answered.0.as_ref())?;
        tell(self.clock.as_ref())?;
        Ok((Went::Answered, Ok(answered.within(reads))))
    }
}

/// Tells the crate's recorder the time `clock` tells now.
///
/// # Errors
///
/// What the clock throws.
fn tell(clock: Option<&Zval>) -> Result<(), PhpException> {
    TOLD.set(time::told(clock)?);
    Ok(())
}

/// What sends each request through a client and records it with its answer.
/// It holds what it recorded, and hands it over scrubbed, by `cassette()`
/// alone.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Recorder")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Recorder {
    engine: lunarlight_cassette::Recorder<Client, Told>,
    client: Zval,
    clock: Option<Zval>,
}

#[php_impl]
impl Recorder {
    /// A recorder that sends through `client`, a callable that is given an
    /// `Http\Request` and answers an `Http\Response`, whose body is null
    /// where it was longer than it keeps. It throws an `Http\HttpError` where
    /// a request goes unanswered, which is recorded; whatever else it
    /// throws leaves the request out.
    ///
    /// What was recorded is scrubbed by `scrub`. With `timing` how long each
    /// answer took is kept, which is another time in every recording, and
    /// with `naming` the name of each secret in a URL or a header is
    /// written, so a replay tells one token from another. It is told the
    /// time by `clock`, a `Lunarlight\Clock\Clock` or a PSR-20
    /// `ClockInterface`, or PHP's own where it is left out.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `client` is no callable or `clock` no clock, a
    /// `ValueError` where a secret `scrub` is told of is not UTF-8, and what
    /// the clock throws.
    #[php(defaults(timing = false, naming = false))]
    pub fn __construct(
        client: &Zval,
        scrub: Option<&Scrub>,
        timing: bool,
        naming: bool,
        clock: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        if !client.is_callable() {
            return Err(failure::type_error("a client is a callable"));
        }
        let clock = clock.filter(|clock| !clock.is_null());
        // A clock that is none is refused when the recorder is made, not
        // when it is first asked.
        time::told(clock)?;
        let mut engine =
            lunarlight_cassette::Recorder::new(Client, Told).scrubbing(Scrub::made(scrub)?);
        if timing {
            engine = engine.timing();
        }
        if naming {
            engine = engine.naming();
        }
        Ok(Self {
            engine,
            client: client.shallow_clone(),
            clock: clock.map(Zval::shallow_clone),
        })
    }

    /// Sends `request` through the client and records it with its answer,
    /// which it answers, read within as much of its body as the request
    /// asked to read.
    ///
    /// # Errors
    ///
    /// What the client throws, a `TypeError` where it answers no
    /// `Http\Response`, and the `Http\HttpError` of a request no client
    /// sends, which is neither sent nor recorded.
    pub fn send(&self, request: &Request) -> Result<Response, PhpException> {
        let request = held(request.0.as_ref())?;
        self.tell()?;
        let asking = Asking {
            client: self.client.shallow_clone(),
            clock: self.clock.as_ref().map(Zval::shallow_clone),
            went: None,
        };
        // A recorder its own client sends through asks in a call of its
        // own, and the one before is asked again once it is done.
        let before = ASKING.replace(Some(asking));
        let mut answered = None;
        if let Poll::Ready(answer) = lunarlight_port::poll_once(self.engine.send(request.clone())) {
            answered = Some(answer);
        }
        let went = ASKING.replace(before).and_then(|asking| asking.went);
        match went {
            Some(Went::Unanswered(error)) => Err(failure::throw(error)),
            Some(Went::Threw(thrown)) => Err(thrown),
            // The engine records every answer, and asks the client of every
            // request it does not refuse, at once.
            Some(Went::Answered) | None => answered
                .ok_or((UNRECORDED, "its answer was not read"))
                .map_err(failure::unmet)?
                .map(|response| Response(Some(response)))
                .map_err(HttpError::thrown),
        }
    }

    /// What was recorded, scrubbed: what a test writes to its file with
    /// `Cassette::written()`.
    ///
    /// # Errors
    ///
    /// A `Refused` where a credential is still in it, naming the places it
    /// is at, and what the clock throws.
    pub fn cassette(&self) -> Result<Cassette, PhpException> {
        self.tell()?;
        let cassette = self.engine.cassette().map(Cassette);
        cassette.map_err(Refused::thrown)
    }
}

/// What a request that could not be recorded is refused with.
const UNRECORDED: &str = "the request cannot be recorded";

impl Recorder {
    /// Tells the engine the time PHP's clock tells now.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    fn tell(&self) -> Result<(), PhpException> {
        tell(self.clock.as_ref())
    }
}
