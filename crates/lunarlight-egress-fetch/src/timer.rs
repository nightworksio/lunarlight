//! A wait on the host's `setTimeout`, which a request is given up by.

use std::future::Future;
use std::time::Duration;

use js_sys::{Function, Promise};
use lunarlight_egress::{Timeout, Timer, timer_millis};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = setTimeout)]
    fn set_timeout(then: &Function, milliseconds: i32) -> JsValue;

    #[wasm_bindgen(js_name = clearTimeout)]
    fn clear_timeout(timer: &JsValue);
}

/// The [`Timer`] a policy's deadline is kept by where `fetch` sends: the
/// `setTimeout` of the host this runs in.
///
/// A wait begins once it is first waited on, and one longer than a timer goes
/// is as long as one goes, about 24 days. One given up on leaves no timer
/// behind to go off. In a Worker time passes only where it waits on
/// something else, so a deadline is noticed then.
#[derive(Debug, Clone, Copy, Default)]
pub struct FetchTimer;

impl Timer for FetchTimer {
    /// The future is made and awaited on one thread, as `FetchHttp`'s is,
    /// which makes it `Send` as the port asks.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        // A wait of no time is one of the next turn.
        let milliseconds = Timeout::new(duration).map_or(0, timer_millis);
        SendWrapper::new(async move {
            let mut alarm = Alarm(JsValue::UNDEFINED);
            let rang = Promise::new(&mut |ring, _| {
                alarm.0 = set_timeout(&ring, milliseconds);
            });
            // It only ever rings.
            let _ = JsFuture::from(rang).await;
        })
    }
}

/// A timer of the host's, cleared where it is dropped.
struct Alarm(JsValue);

impl Drop for Alarm {
    fn drop(&mut self) {
        clear_timeout(&self.0);
    }
}
