//! The turns of a request in an isolate of Cloudflare Workers, which
//! [`apart`] runs each piece of work by. This file compiles only for
//! wasm32-unknown-unknown, and is proved by the hosts of Moth over Fetch, whose
//! tests ask several requests at once inside workerd.

use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use js_sys::{Function, Promise, Reflect};
use lunarlight_clock::Timer as _;
use lunarlight_egress_fetch::FetchTimer;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::apart::{Apart, Crosses, Live, Local, Misses, Turns};

/// How often a request beats.
const BEAT: Duration = Duration::from_millis(250);

thread_local! {
    /// The work under way in this isolate: what one request holds is to be
    /// given back by another where the runtime cut it, and no value reaches
    /// both. An isolate is one thread, so a state of the thread is its own.
    static LIVE: Rc<Live> = Rc::new(Live::new());
}

/// The turns of the request this runs in.
struct Request;

impl Turns for Request {
    fn beat(&self) -> Local {
        Box::pin(async { FetchTimer.sleep(BEAT).await })
    }

    /// A promise this request makes, which another resolves: the runtime has
    /// what follows a promise run in the turn of the request that made it,
    /// where the Worker's compatibility date is 2024-10-14 or later.
    fn crossing(&self) -> (Crosses, Local) {
        let mut settle: Option<Function> = None;
        let crossed = Promise::new(&mut |resolve, _| settle = Some(resolve));
        // The isolate has one thread, which it is never sent from.
        let resolves = SendWrapper::new(settle);
        let crosses = move || {
            if let Some(resolves) = &*resolves {
                // One whose request is gone is dropped by the runtime.
                let _resolved = resolves.call0(&JsValue::UNDEFINED);
            }
        };
        let crossing = async move {
            // It is only ever resolved.
            let _crossed = JsFuture::from(crossed).await;
        };
        (Arc::new(crosses), Box::pin(crossing))
    }
}

/// Whether this is an isolate of Cloudflare Workers, by what it alone has: a
/// process has one turn for everything, and cuts nothing.
fn among_requests() -> bool {
    let pair = Reflect::get(&js_sys::global(), &JsValue::from("WebSocketPair"));
    pair.is_ok_and(|pair| !pair.is_undefined())
}

/// `future`, run by the request this is called in and by no other, and dropped
/// where the runtime cut that request.
///
/// It is for every future of an event that may wait for another event, for a
/// lock or a start of the whole application: what a host hands
/// `future_to_promise` or `spawn_local` in a Worker. In a process it is
/// `future` and nothing more.
pub fn apart<T: 'static>(future: impl Future<Output = T> + 'static) -> impl Future<Output = T> {
    let misses = LIVE.with(|live| live.misses());
    missing(future, misses)
}

/// The same for a call of a Durable Object, whose timers wait while it reads
/// its storage.
pub fn apart_in_object<T: 'static>(
    future: impl Future<Output = T> + 'static,
) -> impl Future<Output = T> {
    missing(future, Misses::OBJECT)
}

/// `future`, which may miss `misses` beats.
async fn missing<T: 'static>(future: impl Future<Output = T> + 'static, misses: Misses) -> T {
    if among_requests() {
        Apart::new(Request, LIVE.with(Rc::clone), misses, future).await
    } else {
        future.await
    }
}
