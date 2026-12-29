//! `Lunarlight\Cassette\Recorder`: sends each request through the
//! application's own client, and records it with its answer.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, ZendClassObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_bridge::Step;
use lunarlight_bridge::cassette as bridge;
use serde_json::{Value, json};

use super::sent::{answer, sent};
use super::{Cassette, Refused, Scrub};
use crate::http::{HttpError, Request, Response, held, held_by};
use crate::lent::Lent;
use crate::{failure, number, time};

/// What sends each request through a client and records it with its answer.
/// It holds what it recorded, and hands it over scrubbed, by `cassette()`
/// alone.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Recorder")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Recorder {
    engine: bridge::Recorder,
    client: Zval,
    clock: Option<Zval>,
    /// The moment PHP's clock told last, in milliseconds since the Unix
    /// epoch, as the bits of a float: what the engine reads as its clock. It
    /// may read it on any thread, as far as its type says, and PHP's clock
    /// is asked on PHP's own, just before each call.
    told: Arc<AtomicU64>,
}

/// What the client made of a request: its response, or the `HttpError` it
/// threw, which is thrown again once it is recorded.
enum Went {
    Answered(lunarlight_http::Response),
    Unanswered(&'static str, Zval),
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
    /// `Refused` where the rules of `scrub` make no redactor, and what the
    /// clock throws.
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
        let mut lent = Lent::default();
        let recording = json!({
            "scrub": Scrub::given(scrub, &mut lent),
            "timing": timing,
            "naming": naming,
        });
        let told = Arc::new(AtomicU64::default());
        let now = Arc::clone(&told);
        let now = move || f64::from_bits(now.load(Ordering::Relaxed));
        let engine = bridge::Recorder::new(&recording.to_string(), &lent.all(), now);
        Ok(Self {
            engine: engine.map_err(|failure| Refused::thrown(&failure))?,
            client: client.shallow_clone(),
            clock: clock.map(Zval::shallow_clone),
            told,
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
        let (given, lent) = sent(request)?;
        self.tell()?;
        let mut step = self.engine.send(&given, &lent.all());
        // Each is made before it is known to be needed: the engine asks the
        // client of every request it is sent, and records what it answers.
        let mut went = Err(failure::failed(UNRECORDED, "its client was not asked"));
        loop {
            match step {
                Step::Asks(task) => {
                    let asked = self.asked(request)?;
                    self.tell()?;
                    step = task.answer(&asked.told().to_string());
                    went = Ok(asked);
                }
                Step::Done(done) => {
                    // This one too is made before it is known to be needed:
                    // the engine records every answer a `Response` holds.
                    let unkept = failure::failed(UNRECORDED, "its answer was not read");
                    return match went? {
                        Went::Unanswered(_, error) => Err(failure::throw(error)),
                        Went::Answered(response) => {
                            done.map(|_| Response(Some(response))).or(Err(unkept))
                        }
                    };
                }
            }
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
        cassette.map_err(|failure| Refused::thrown(&failure))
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
        let now = number::millis(time::told(self.clock.as_ref())?);
        self.told.store(now.to_bits(), Ordering::Relaxed);
        Ok(())
    }

    /// What the client makes of `request`.
    ///
    /// # Errors
    ///
    /// What it throws that is no `HttpError`, which stays thrown, and a
    /// `TypeError` where it answers no `Response`.
    fn asked(&self, request: &lunarlight_http::Request) -> Result<Went, PhpException> {
        let handed = Request(Some(request.clone())).into_zval(false)?;
        let client = ZendCallable::new(&self.client)?;
        let answered = client.try_call(vec![&handed]);
        let unanswered = ExecutorGlobals::get()
            .exception()
            .and_then(ZendClassObject::<HttpError>::from_zend_obj)
            .and_then(|error| error.try_borrow().ok()?.kind().ok());
        if let Some(kind) = unanswered {
            // It is taken, as PHP's clock is asked before it is thrown
            // again, and PHP runs nothing while one is pending.
            let error = ExecutorGlobals::take_exception().into_zval(false)?;
            return Ok(Went::Unanswered(kind, error));
        }
        let answered = answered.map_err(|_| failure::thrown())?;
        let wanted = "a client answers an Http\\Response";
        let answered = held_by::<Response, _>(&answered, wanted, |answered| answered.0.as_ref())?;
        Ok(Went::Answered(answered.within(request.reads())))
    }
}

impl Went {
    /// What the client made of the request, as the bridge reads it.
    fn told(&self) -> Value {
        match self {
            Self::Answered(response) => json!({ "ok": answer(response) }),
            Self::Unanswered(kind, _) => json!({ "error": kind }),
        }
    }
}
