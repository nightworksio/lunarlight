//! What a fake socket of the targets that carry a run over one receives.
//! It is no target itself: `browser_shots` and `gateway_discord` each take
//! it in.

use std::collections::VecDeque;
use std::future::pending;
use std::sync::Mutex;

use lunarlight_http::HttpError;
use lunarlight_socket::Received;

/// What `heard` holds next, taken from it, and nothing for ever once it
/// holds no more: a socket nothing arrives on waits, and the run's own
/// time ends it.
pub async fn next(heard: &Mutex<VecDeque<Received>>) -> Result<Received, HttpError> {
    let next = heard.lock().unwrap().pop_front();
    match next {
        Some(received) => Ok(received),
        None => pending().await,
    }
}
