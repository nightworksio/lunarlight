//! `Lunarlight\Mail\Vendors\InTurn`, `Waiting` and `Outcome`: a message
//! sent through a list of providers in turn, the next asked where one
//! refuses it for a reason another may not share or leaves it unanswered,
//! over the crate's.
//!
//! The crate's turn borrows the APIs, the message and the extras it was
//! started with, which a PHP object cannot. So a `Waiting` holds its own
//! copies and what came of each request so far, and each step starts the
//! turn again from them: a turn is pure, so the same answers reach the same
//! step, and a turn asks a handful of providers at most.

use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendClassObject, ZendHashTable, Zval};
use lunarlight_http::{HttpError as Unanswered, Response as Answered};
use lunarlight_mail::vendors;

use super::{Api, Extras, Message, Provider, VendorError};
use crate::failure;
use crate::http::{HttpError, Request, Response, held};
use crate::thrown::never_made;

/// What came of one request handed out: the provider's answer, or the
/// client's account of a request nothing answered.
type Came = Result<Answered, Unanswered>;

/// What a turn is started from: the APIs in their order, the message, what
/// it carries beside it, and whether it ends where a request may have been
/// taken.
#[derive(Clone)]
struct Started {
    apis: Vec<vendors::Api>,
    message: lunarlight_mail::Message,
    extras: vendors::Extras,
    once: bool,
}

impl Started {
    /// The step the turn is at once `came` came of its requests, in order,
    /// as PHP holds it.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    fn step(&self, came: Vec<Came>) -> Result<Zval, PhpException> {
        let turn = vendors::InTurn::new(&self.apis, &self.message, &self.extras);
        let turn = if self.once { turn.at_most_once() } else { turn };
        let (mut next, mut answers) = (turn.first(), came.iter());
        // Each answer was handed to a turn that waited, so the same turn
        // started again waits at each of them.
        while let Some(answer) = answers.next()
            && let vendors::Next::Send(_, waiting) = next
        {
            next = match answer {
                Ok(response) => waiting.answered(response),
                Err(error) => waiting.unanswered(error.clone()),
            };
        }
        match next {
            vendors::Next::Send(request, waiting) => {
                let api = waiting.api().clone();
                let refusals = waiting.refusals().to_vec();
                let waiting = Waiting {
                    started: self.clone(),
                    came,
                    request,
                    api,
                    refusals,
                };
                Ok(ZendClassObject::new(waiting).into_zval(false)?)
            }
            vendors::Next::Done(outcome) => {
                Ok(ZendClassObject::new(Outcome(outcome)).into_zval(false)?)
            }
        }
    }
}

/// A message, the extras sent beside it, and the providers it is sent
/// through, the first first, before any is asked. A refusal of a recipient,
/// and an inline part with no HTML, end the turn, since every provider
/// refuses them alike.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\InTurn")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct InTurn(Started);

#[php_impl]
impl InTurn {
    /// `message` with `extras`, or none, sent through `apis`, a list of
    /// `Api`s, in their order. With no API at all, the turn is over before
    /// it starts, the message unsent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of `apis` is no `Api`, and an `Error` where
    /// one was not made by the extension.
    pub fn __construct(
        apis: &ZendHashTable,
        message: &Message,
        extras: Option<&Extras>,
    ) -> Result<Self, PhpException> {
        let apis = apis
            .values()
            .map(|api| {
                let api = api.extract::<ClassRef<Api>>();
                let api = api.ok_or_else(|| failure::type_error("an Api was expected"))?;
                api.held().cloned()
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let extras = extras.map(|extras| extras.0.clone()).unwrap_or_default();
        Ok(Self(Started {
            apis,
            message: message.0.clone(),
            extras,
            once: false,
        }))
    }

    /// The same, ending the turn where a request went unanswered after its
    /// connection was made, rather than asking the next provider: the
    /// message then arrives at most once, and it may not arrive at all.
    pub fn at_most_once(&self) -> Self {
        Self(Started {
            once: true,
            ..self.0.clone()
        })
    }

    /// The first step: a `Waiting` with the request for the first provider
    /// that can carry the message, or the `Outcome`, where none can.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    pub fn first(&self) -> Result<Zval, PhpException> {
        self.0.step(Vec::new())
    }
}

/// A turn waiting for the answer to the request it handed out, which holds
/// the provider's credential, so it leaves through `request()` alone.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\Waiting")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Waiting {
    started: Started,
    came: Vec<Came>,
    request: lunarlight_http::Request,
    api: vendors::Api,
    refusals: Vec<vendors::Error>,
}

#[php_impl]
impl Waiting {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The API the request is for: its provider, and its base, whose region
    /// an Amazon SES request is signed for.
    #[php(getter)]
    pub fn get_api(&self) -> Api {
        Api(Some(self.api.clone()))
    }

    /// The refusals of the providers asked before this one, in turn.
    ///
    /// # Errors
    ///
    /// As a `VendorError` is made.
    #[php(getter)]
    pub fn get_refusals(&self) -> Result<Vec<Zval>, PhpException> {
        refused(&self.refusals)
    }

    /// The request to send: an Amazon SES request is signed first.
    pub fn request(&self) -> Request {
        Request(Some(self.request.clone()))
    }

    /// The next step, the request having been answered with `response`: the
    /// `Outcome` where the provider took the message or refused it for a
    /// reason every provider shares, and otherwise a `Waiting` with the
    /// request for the next provider that can carry it.
    ///
    /// # Errors
    ///
    /// An `Error` where the response was not made by the extension.
    pub fn answered(&self, response: &Response) -> Result<Zval, PhpException> {
        let response = held(response.0.as_ref())?.clone();
        self.then(Ok(response))
    }

    /// The next step, the request having gone unanswered as the client's
    /// `error` says: the request for the next provider that can carry the
    /// message, unless the request may have been taken and the turn sends
    /// it at most once.
    ///
    /// # Errors
    ///
    /// An `Error` where the error was not made by the extension.
    pub fn unanswered(&self, error: &HttpError) -> Result<Zval, PhpException> {
        let error = held(error.0.as_ref())?.clone();
        self.then(Err(error))
    }
}

impl Waiting {
    /// The next step, `came` having come of the request.
    ///
    /// # Errors
    ///
    /// As `Started::step`.
    fn then(&self, came: Came) -> Result<Zval, PhpException> {
        let mut answers = self.came.clone();
        answers.push(came);
        self.started.step(answers)
    }
}

/// What came of a turn: the message sent, and the refusals of the providers
/// asked before the one that took it; or every refusal, in turn.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\Outcome")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Outcome(vendors::Outcome);

#[php_impl]
impl Outcome {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The message as the provider that took it names it, where one did.
    ///
    /// # Errors
    ///
    /// As `Sent` is made.
    #[php(getter)]
    pub fn get_sent(&self) -> Result<Option<super::Sent>, PhpException> {
        self.0.sent().cloned().map(super::Sent::of).transpose()
    }

    /// Why each provider asked before, or in place of, the one that took the
    /// message did not, in the order they were asked: the last is why the
    /// turn ended, where none took it.
    ///
    /// # Errors
    ///
    /// As a `VendorError` is made.
    #[php(getter)]
    pub fn get_refusals(&self) -> Result<Vec<Zval>, PhpException> {
        refused(self.0.refusals())
    }

    /// The provider of each request that went unanswered after its
    /// connection was made, in the order they were asked: each may have
    /// sent the message though it never said so.
    ///
    /// # Errors
    ///
    /// As a `Provider` is named.
    #[php(getter)]
    pub fn get_perhaps_sent(&self) -> Result<Vec<Provider>, PhpException> {
        self.0.perhaps_sent().map(Provider::of).collect()
    }
}

/// Each of `refusals`, as a `VendorError` not thrown.
///
/// # Errors
///
/// As a `VendorError` is made.
fn refused(refusals: &[vendors::Error]) -> Result<Vec<Zval>, PhpException> {
    refusals.iter().cloned().map(VendorError::object).collect()
}
