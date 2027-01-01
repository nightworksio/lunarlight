//! The `Http` port over the caller's own client: a callable that sends a
//! `Lunarlight\Http\Request` and answers its `Lunarlight\Http\Response`.
//!
//! The provider's keys and an introspection are fetched inside the crate,
//! which sends through a port that is `Sync`. A PHP value is not, so the
//! callable is lent for the call (`lent`), as a randomizer is, and the port
//! holds where: a send on another thread finds none and is unanswered.
//! Whatever the callable throws is nothing answered, as in every language:
//! it is taken, so the crate goes on, and kept as the throwable before the
//! `OAuthError` the crate answers. An answer that is no `Response` is the
//! caller's mistake, and its `TypeError` is thrown in place of what the
//! crate answers.

use std::cell::RefCell;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval as _;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendCallable, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use lunarlight_http::{HttpError, UnansweredKind};

use crate::http::{Request, Response, held_by};
use crate::lent::{At, Lent};
use crate::{calling, failure};

/// What a call was handed to send with, what it threw where it threw, and
/// what failed where it answered no response.
struct Handed {
    send: Zval,
    thrown: RefCell<Option<ZBox<ZendObject>>>,
    failed: RefCell<Option<PhpException>>,
}

/// A client that sends each request through what the call it is made for
/// was handed.
pub(super) struct Sent(At);

impl lunarlight_http::Http for Sent {
    fn send(
        &self,
        request: lunarlight_http::Request,
    ) -> impl Future<Output = Result<lunarlight_http::Response, HttpError>> + Send {
        std::future::ready(sent(self.0, request))
    }
}

/// The response the callable lent `at` answers `request` with, or the error
/// of a request nothing answered.
fn sent(at: At, request: lunarlight_http::Request) -> Result<lunarlight_http::Response, HttpError> {
    if let Some(refused) = request.unsendable() {
        return Err(refused);
    }
    let unanswered = HttpError::new(
        UnansweredKind::Broken,
        &request.url,
        "the sender answered nothing",
    );
    answered(at, request).ok_or(unanswered)
}

/// The response the callable lent `at` answers `request` with, or none where it
/// threw, answered no `Response`, or there is none to call: a send on
/// another thread than the call's, or after a sender answered no response
/// before.
fn answered(at: At, request: lunarlight_http::Request) -> Option<lunarlight_http::Response> {
    // It is held while PHP runs the callable, and nothing is borrowed: what
    // it runs may check a token of its own.
    let held = at.lent::<Handed>();
    let held = held.filter(|held| held.failed.borrow().is_none())?;
    let callable = ZendCallable::new(&held.send).ok()?;
    let reads = request.reads();
    let handed = Request(Some(request)).into_zval(false).ok()?;
    let answered = calling::call(&callable, vec![&handed]);
    if let Some(thrown) = ExecutorGlobals::take_exception() {
        held.thrown.borrow_mut().get_or_insert(thrown);
        return None;
    }
    let answered = answered.ok()?;
    let wanted = "a sender answers an Http\\Response";
    match held_by::<Response, _>(&answered, wanted, |response| response.0.as_ref()) {
        Ok(response) => Some(response.within(reads)),
        Err(failed) => {
            held.failed.borrow_mut().get_or_insert(failed);
            None
        }
    }
}

/// What `work` answers, sending each request through `send`, a callable
/// that takes a `Request` and answers its `Response`, with what `send`
/// threw, where it threw, as the throwable before the crate's refusal.
///
/// # Errors
///
/// A `TypeError` where `send` is no callable, asked before anything is
/// sent, or where it answered no `Response`; and what `thrown` makes of the
/// refusal `work` answers.
pub(super) fn sending<T, E>(
    send: &Zval,
    work: impl FnOnce(&Sent) -> Result<T, E>,
    thrown: impl FnOnce(E, Option<Zval>) -> PhpException,
) -> Result<T, PhpException> {
    if ZendCallable::new(send).is_err() {
        return Err(failure::type_error(
            "a callable that sends a Request was expected",
        ));
    }
    let handed = Lent::of(Handed {
        send: send.shallow_clone(),
        thrown: RefCell::new(None),
        failed: RefCell::new(None),
    });
    let answered = work(&Sent(handed.at()));
    if let Some(failed) = handed.value().failed.take() {
        return Err(failed);
    }
    answered.map_err(|error| {
        let source = handed.value().thrown.take();
        let previous = source.and_then(|source| source.into_zval(false).ok());
        thrown(error, previous)
    })
}
