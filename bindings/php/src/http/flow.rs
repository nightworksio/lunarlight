//! `Lunarlight\Http\Flow`, a conversation with a service an application
//! writes as values, and `Step`, what it asks for after an answer.
//!
//! A flow sends nothing itself: its `start()` is the first request, and its
//! `answer()` reads each response and asks for another request or says it
//! is done. The extension asks an application's flow from inside the
//! crate's, as a session does, and sends each request through the caller's
//! own sender, a callable that answers a `Response` or throws where
//! nothing did. A request no client sends is not handed to it: it is the
//! `HttpError` of `unsendable` every client answers it with.

use std::cell::RefCell;

use ext_php_rs::args::Arg;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::convert::{FromZval, IntoZval as _};
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::gc::{GcRoots, GcTrace};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, ZendObject, Zval};

use super::{HttpError, Request, Response, SessionError, held, held_by};
use crate::refusal::Refusal as _;
use crate::thrown::made_by_factories;
use crate::{calling, failure, interface};

/// The name of the interface an application's flow implements.
const FLOW: &str = "Lunarlight\\Http\\Flow";

/// Registers `Flow`: `start()` answers the first request, and starts the
/// conversation over where it is asked again, and `answer()` reads the
/// response to the last request it asked for and answers the `Step` that
/// follows, or throws where the service refused or answered what it
/// cannot read.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let start = FunctionBuilder::new_abstract("start").returns(
        DataType::object("Lunarlight\\Http\\Request"),
        false,
        false,
    );
    let answer = FunctionBuilder::new_abstract("answer")
        .arg(Arg::new(
            "response",
            DataType::object("Lunarlight\\Http\\Response"),
        ))
        .returns(DataType::object("Lunarlight\\Http\\Step"), false, false);
    interface::declare(FLOW, &[], vec![start, answer])
}

/// An application's flow, as a method that runs one is handed it: an
/// object that implements `Flow`.
#[derive(Clone, Copy)]
pub struct Flow<'a>(&'a ZendObject);

impl<'a> FromZval<'a> for Flow<'a> {
    const TYPE: DataType = DataType::object(FLOW);

    fn from_zval(value: &'a Zval) -> Option<Self> {
        let object = value.object()?;
        let flow = interface::declared(FLOW)?;
        object.instance_of(flow).then_some(Self(object))
    }
}

/// What a flow asks for after an answer: a request sent, whose answer
/// goes back to it, or nothing more, with what it found. Only the extension
/// makes one, by `send()` or `done()`.
#[php_class]
#[php(name = "Lunarlight\\Http\\Step")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Step(Option<Asks>);

/// What a step asks.
enum Asks {
    /// This request sent.
    Send(lunarlight_http::Request),
    /// Nothing more: the flow found this.
    Done(Zval),
}

// SAFETY: a step that is done owns what it found, the one value of PHP's it
// keeps, and reports it once, without interior mutability: it is set as the
// step is made and never changed.
unsafe impl GcTrace for Asks {
    unsafe fn gc_trace(&self, roots: &mut GcRoots) {
        if let Self::Done(found) = self {
            // SAFETY: what was found is this step's own, reported this once.
            unsafe { found.gc_trace(roots) };
        }
    }
}

#[php_impl]
impl Step {
    /// Send `request`, and hand its answer to the flow.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made `request` with no constructor, which it
    /// never does.
    pub fn send(request: &Request) -> Result<Self, PhpException> {
        Ok(Self(Some(Asks::Send(held(request.0.as_ref())?.clone()))))
    }

    /// The flow is done, and `found` is what it found.
    #[php(sensitive(found))]
    pub fn done(found: Option<&Zval>) -> Self {
        Self(Some(Asks::Done(
            found.map_or_else(Zval::new, Zval::shallow_clone),
        )))
    }

    /// Whether it asks for nothing more.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn is_done(&self) -> Result<bool, PhpException> {
        Ok(matches!(held(self.0.as_ref())?, Asks::Done(_)))
    }

    /// What a dump shows of it: whether it sends or is done, and nothing
    /// it carries.
    ///
    /// # Errors
    ///
    /// As `isDone()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("done", self.is_done()?)?;
        Ok(shown)
    }
}

/// Why a flow the extension runs stopped: what PHP threw, or a session
/// that was not opened.
pub(crate) enum Fault {
    /// What a flow, a sender or a clock threw, or a refusal of what one
    /// answered.
    Thrown(PhpException),
    /// The session the flow was signed by was not opened.
    Session(lunarlight_http::SessionError),
}

impl From<lunarlight_http::SessionError> for Fault {
    fn from(refused: lunarlight_http::SessionError) -> Self {
        Self::Session(refused)
    }
}

impl From<PhpException> for Fault {
    fn from(thrown: PhpException) -> Self {
        Self::Thrown(thrown)
    }
}

impl From<Fault> for PhpException {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Thrown(thrown) => thrown,
            Fault::Session(refused) => SessionError::thrown(refused),
        }
    }
}

/// An application's flow, as the crate asks one. The crate's `start()`
/// cannot fail, so what fails as the first request is asked for is kept,
/// and the run that asked it stops before anything is sent.
pub(crate) struct Asked<'a> {
    flow: Flow<'a>,
    failed: &'a RefCell<Option<PhpException>>,
}

impl<'a> Asked<'a> {
    /// `flow`, keeping in `failed` what fails as it starts.
    pub(crate) const fn of(flow: Flow<'a>, failed: &'a RefCell<Option<PhpException>>) -> Self {
        Self { flow, failed }
    }

    /// The first request `flow` asks for.
    ///
    /// # Errors
    ///
    /// What `start()` threw, and a `TypeError` where it answered no
    /// `Request`. A `Flow` has the method, so the call is made, and what it
    /// throws is PHP's to throw.
    fn started(&self) -> Result<lunarlight_http::Request, PhpException> {
        let started = calling::method(self.flow.0, "start", vec![]).ok();
        let started = started.ok_or_else(failure::thrown)?;
        held_by(
            &started,
            "a flow starts with a Request",
            |request: &Request| request.0.as_ref(),
        )
    }
}

impl lunarlight_http::Flow for Asked<'_> {
    type Output = Zval;
    type Error = Fault;

    fn start(&mut self) -> lunarlight_http::Request {
        self.started().unwrap_or_else(|failed| {
            self.failed.borrow_mut().get_or_insert(failed);
            // Never sent: the run stops before it sends anything.
            let none = lunarlight_secret::SecretText::plain("");
            lunarlight_http::Request::new(lunarlight_http::Method::Get, none)
        })
    }

    fn answer(
        &mut self,
        response: lunarlight_http::Response,
    ) -> Result<lunarlight_http::Step<Zval>, Fault> {
        let response = Response(Some(response))
            .into_zval(false)
            .map_err(PhpException::from)?;
        // As in `started()`.
        let answered = calling::method(self.flow.0, "answer", vec![&response]).ok();
        let answered = answered.ok_or_else(failure::thrown)?;
        let step = answered.extract::<ClassRef<Step>>();
        let step = step.ok_or_else(|| failure::type_error("a flow answers a Step"))?;
        Ok(match held(step.0.as_ref())? {
            Asks::Send(request) => lunarlight_http::Step::Send(request.clone()),
            Asks::Done(found) => lunarlight_http::Step::Done(found.shallow_clone()),
        })
    }
}

/// What `flow` finds, each request it asks for sent through `send`, and
/// `told` asked before each step, as a jar is told the time.
///
/// # Errors
///
/// What `flow`, `send` or `told` throws; a `TypeError` where `send` is no
/// callable or answers no `Response`; an `HttpError` of `unsendable` where
/// a request is one no client sends, which is not sent; and a
/// `SessionError` where the flow's session is not opened.
pub(crate) fn run<F>(
    mut flow: F,
    failed: &RefCell<Option<PhpException>>,
    send: &Zval,
    told: impl Fn() -> Result<(), PhpException>,
) -> Result<Zval, PhpException>
where
    F: lunarlight_http::Flow<Output = Zval, Error = Fault>,
{
    let send = calling::callable(send)
        .map_err(|_| failure::type_error("a callable that sends a Request was expected"))?;
    told()?;
    let mut request = flow.start();
    loop {
        if let Some(thrown) = failed.borrow_mut().take() {
            return Err(thrown);
        }
        if let Some(refused) = request.unsendable() {
            return Err(HttpError::thrown(refused));
        }
        let asked = Request(Some(request)).into_zval(false)?;
        let answered = calling::call(&send, vec![&asked]).map_err(|_| failure::thrown())?;
        let wanted = "the sender answered no Response";
        let response = held_by(&answered, wanted, |response: &Response| response.0.as_ref())?;
        told()?;
        match flow.answer(response)? {
            lunarlight_http::Step::Send(next) => request = next,
            lunarlight_http::Step::Done(found) => return Ok(found),
        }
    }
}
