//! What the tests of more than one module share.
//!
//! An address a request may be sent to has to be outside every range set
//! aside for documentation, because those are refused. The ones used here are
//! in ranges with no host of anyone's behind them: the relays of a retired
//! transition mechanism, and the first part of the global range, which was
//! never handed out.

use std::collections::VecDeque;
use std::future::{Future, ready};
use std::net::IpAddr;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use lunarlight_http::{Http, HttpError, Request, Response};

use crate::resolver::{Resolver, Unresolved};

/// An IPv4 address that is out on the internet.
pub(crate) const OUT_V4: &str = "192.88.99.10";
/// An IPv6 address that is out on the internet.
pub(crate) const OUT_V6: &str = "2000::7";

/// What `future` answers, for a future that answers at once, as every fake
/// in this crate's tests does.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    let mut answer = None;
    let _: Poll<()> = pin!(future)
        .poll(&mut Context::from_waker(Waker::noop()))
        .map(|ready| answer = Some(ready));
    answer.expect("a future of these tests answers at once")
}

/// The address written, read as one.
pub(crate) fn ip(written: &str) -> IpAddr {
    written.parse().expect("a test writes an address")
}

/// A resolver that gives each answer it was handed once, in order, and the
/// last one from then on, and notes what it was asked.
pub(crate) struct Standing {
    answers: Mutex<VecDeque<Result<Vec<IpAddr>, Unresolved>>>,
    asked: Mutex<Vec<String>>,
}

impl Standing {
    /// Every name stands for each of `answers` in turn.
    pub(crate) fn rebinding(answers: &[&[&str]]) -> Self {
        Self::answering(
            answers
                .iter()
                .map(|found| Ok(found.iter().map(|written| ip(written)).collect()))
                .collect(),
        )
    }

    /// Every name stands for `addresses`.
    pub(crate) fn at(addresses: &[&str]) -> Self {
        Self::rebinding(&[addresses])
    }

    /// No name can be looked up.
    pub(crate) fn failing(why: &str) -> Self {
        Self::answering([Err(Unresolved(why.to_owned()))].into())
    }

    fn answering(answers: VecDeque<Result<Vec<IpAddr>, Unresolved>>) -> Self {
        Self {
            answers: Mutex::new(answers),
            asked: Mutex::default(),
        }
    }

    /// The names it was asked for.
    pub(crate) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl Resolver for Standing {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send {
        self.asked.lock().unwrap().push(host.to_owned());
        let mut answers = self.answers.lock().unwrap();
        let answer = answers.pop_front().expect("a resolver was given an answer");
        if answers.is_empty() {
            answers.push_back(answer.clone());
        }
        ready(answer)
    }
}

/// A client that gives each response it was handed, in order, and keeps what
/// it was sent.
pub(crate) struct Scripted {
    answers: Mutex<VecDeque<Response>>,
    sent: Mutex<Vec<Request>>,
}

impl Scripted {
    pub(crate) fn new(answers: impl IntoIterator<Item = Response>) -> Self {
        Self {
            answers: Mutex::new(answers.into_iter().collect()),
            sent: Mutex::default(),
        }
    }

    /// The requests it was sent.
    pub(crate) fn sent(&self) -> Vec<Request> {
        self.sent.lock().unwrap().clone()
    }
}

impl Http for Scripted {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.sent.lock().unwrap().push(request);
        let answer = self.answers.lock().unwrap().pop_front();
        ready(Ok(
            answer.expect("a client was sent no more than it was scripted for")
        ))
    }
}
