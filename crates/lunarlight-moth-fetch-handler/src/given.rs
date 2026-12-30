//! What JavaScript hands in with each event: where to leave the work after
//! it, where to leave a job it wakes, and who sent its request. This file
//! compiles only for wasm32-unknown-unknown, and is proved by
//! `lunarlight-moth-fetch`'s tests/node.mjs, which hands each in.

use std::net::IpAddr;

use js_sys::Function;
use lunarlight_moth::Wake;
use lunarlight_port::Boxed;
use lunarlight_store_js::member;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, spawn_local};

use crate::incoming::address;
use crate::time::millis;

/// What JavaScript hands in with an event, an object of three members, each
/// of which it may leave out:
///
/// - `waitUntil(promise)`: what keeps the runtime going until the promise
///   settles, the event's `ctx.waitUntil` on a Worker. Where it is left out
///   the work runs by itself, which a process that goes on lets it finish.
/// - `wake(job, at)`: where a job an answer woke is left, its name and the
///   milliseconds since the epoch it is to run at, as a Durable Object's
///   alarm takes them. Where it is left out the job is run at that instant
///   within `waitUntil`.
/// - `client`: the address that sent the request, as Node's socket and
///   Deno's `remoteAddr` name it.
#[derive(Clone)]
pub struct Given {
    given: JsValue,
}

/// What is handed in says who sent a request, which is not shown.
impl std::fmt::Debug for Given {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Given").finish_non_exhaustive()
    }
}

impl Given {
    /// What JavaScript handed in.
    #[must_use]
    pub const fn new(given: JsValue) -> Self {
        Self { given }
    }

    /// The function `name`, where it was handed one.
    fn function(&self, name: &str) -> Option<Function> {
        member(&self.given, name).dyn_into::<Function>().ok()
    }

    /// The address that sent the request, where it was handed one that is
    /// an address. One of IPv6 may come in brackets, as a URL writes it.
    #[must_use]
    pub fn client(&self) -> Option<IpAddr> {
        let client = member(&self.given, "client").as_string()?;
        address(&client)
    }

    /// Hands `work` to `waitUntil`, which keeps the runtime going until it
    /// is done, or runs it by itself where none was handed in.
    pub fn wait_until(&self, work: Boxed<'static, ()>) {
        let Some(wait_until) = self.function("waitUntil") else {
            spawn_local(work);
            return;
        };
        let promise = future_to_promise(async move {
            work.await;
            Ok(JsValue::UNDEFINED)
        });
        // The work runs from the moment the promise is made; a runtime that
        // refuses to wait for it lets it run unwaited for, and one that stops
        // before it is done cuts it with no word.
        let _handed = wait_until.call1(&self.given, &promise);
    }

    /// Hands `wake` to `wake`, where one was handed in: `false` where none
    /// was, or it threw, for the host to wake the job itself.
    #[must_use]
    pub fn woken(&self, wake: &Wake) -> bool {
        let Some(woken) = self.function("wake") else {
            return false;
        };
        let at = JsValue::from(millis(wake.instant()));
        woken
            .call2(&self.given, &JsValue::from(wake.job()), &at)
            .is_ok()
    }
}
