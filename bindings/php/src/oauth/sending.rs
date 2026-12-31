//! The `Http` port over the caller's own client: a callable that sends a
//! `Lunarlight\Http\Request` and answers its `Lunarlight\Http\Response`.
//!
//! The provider's keys and an introspection are fetched inside the crate,
//! which sends through a port that is `Sync`. A PHP value is not, so the
//! callable is kept for the thread the call runs on, as `Drawn` keeps a
//! randomizer, and a send on another thread finds none and is unanswered.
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

use crate::failure;
use crate::http::{Request, Response, held_by};

/// What the call running on this thread was handed to send with, what it
/// threw where it threw, and what failed where it answered no response.
struct Handed {
    send: Option<Zval>,
    thrown: Option<ZBox<ZendObject>>,
    failed: Option<PhpException>,
}

thread_local! {
    static HANDED: RefCell<Handed> = const {
        RefCell::new(Handed {
            send: None,
            thrown: None,
            failed: None,
        })
    };
}

/// A client that sends each request through what the call running on its
/// thread was handed.
pub(super) struct Sent;

impl lunarlight_http::Http for Sent {
    fn send(
        &self,
        request: lunarlight_http::Request,
    ) -> impl Future<Output = Result<lunarlight_http::Response, HttpError>> + Send {
        std::future::ready(sent(request))
    }
}

/// The response the callable answers `request` with, or the error of a
/// request nothing answered.
fn sent(request: lunarlight_http::Request) -> Result<lunarlight_http::Response, HttpError> {
    if let Some(refused) = request.unsendable() {
        return Err(refused);
    }
    let unanswered = HttpError::new(
        UnansweredKind::Broken,
        &request.url,
        "the sender answered nothing",
    );
    answered(request).ok_or(unanswered)
}

/// The response the callable answers `request` with, or none where it
/// threw, answered no `Response`, or there is none to call: a send on
/// another thread than the call's, or after a sender answered no response
/// before.
fn answered(request: lunarlight_http::Request) -> Option<lunarlight_http::Response> {
    // A clone of the callable, so that nothing is borrowed while PHP runs
    // it: what it runs may check a token of its own.
    let send = HANDED.with_borrow(|handed| {
        let failed = handed.failed.is_some();
        handed
            .send
            .as_ref()
            .filter(|_| !failed)
            .map(Zval::shallow_clone)
    });
    let callable = ZendCallable::new(send.as_ref()?).ok()?;
    let reads = request.reads();
    let handed = Request(Some(request)).into_zval(false).ok()?;
    let answered = callable.try_call(vec![&handed]);
    if let Some(thrown) = ExecutorGlobals::take_exception() {
        HANDED.with_borrow_mut(|handed| {
            handed.thrown.get_or_insert(thrown);
        });
        return None;
    }
    let answered = answered.ok()?;
    let wanted = "a sender answers an Http\\Response";
    match held_by::<Response, _>(&answered, wanted, |response| response.0.as_ref()) {
        Ok(response) => Some(response.within(reads)),
        Err(failed) => {
            HANDED.with_borrow_mut(|handed| {
                handed.failed.get_or_insert(failed);
            });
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
    let handed = Handed {
        send: Some(send.shallow_clone()),
        thrown: None,
        failed: None,
    };
    // What was handed before is put back after, as a sender may check a
    // token of its own while it sends for this one.
    let before = HANDED.replace(handed);
    let answered = work(&Sent);
    let after = HANDED.replace(before);
    if let Some(failed) = after.failed {
        return Err(failed);
    }
    answered.map_err(|error| {
        let previous = after.thrown.and_then(|thrown| thrown.into_zval(false).ok());
        thrown(error, previous)
    })
}
