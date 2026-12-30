//! A request's body, asked of the runtime as its handler asks for it. This file
//! compiles only for wasm32-unknown-unknown, and is proved by the shared
//! suite, which the hosts over this crate ask in Node and inside workerd.

use std::pin::Pin;
use std::task::{Context, Poll, ready};

use js_sys::Uint8Array;
use lunarlight_moth::{BodySource, Unread};
use lunarlight_store_js::member;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{ReadableStream, ReadableStreamDefaultReader};

/// The body of a request, none where the runtime gives it none.
///
/// The runtime runs JavaScript on one thread, so what reads it, which is the
/// runtime's, is `Send` as the application asks.
pub struct Asked(Option<SendWrapper<Reading>>);

/// What reads a body, and the read it waits for.
struct Reading {
    reader: ReadableStreamDefaultReader,
    waiting: Option<JsFuture>,
}

impl Asked {
    /// `body`, not read yet.
    #[must_use]
    pub fn of(body: Option<ReadableStream>) -> Self {
        Self(body.map(|body| {
            SendWrapper::new(Reading {
                reader: body.get_reader().unchecked_into(),
                waiting: None,
            })
        }))
    }
}

impl BodySource for Asked {
    fn poll_piece(&mut self, context: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        let Some(reading) = &mut self.0 else {
            return Poll::Ready(None);
        };
        let Reading { reader, waiting } = &mut **reading;
        let chunk = waiting.get_or_insert_with(|| JsFuture::from(reader.read()));
        let chunk: Result<JsValue, JsValue> = ready!(Pin::new(chunk).poll(context));
        *waiting = None;
        Poll::Ready(match chunk {
            Ok(chunk) => {
                // The read past the end has no value. The end is read from that, so
                // nothing takes an end for a piece and reads on for ever.
                let piece = member(&chunk, "value");
                if piece.is_undefined() {
                    None
                } else {
                    let piece = piece.dyn_into::<Uint8Array>();
                    Some(
                        piece
                            .map(|piece| piece.to_vec())
                            .map_err(|_| Unread::Broken),
                    )
                }
            }
            Err(_) => Some(Err(Unread::Broken)),
        })
    }
}

/// What is left of the body is let go of, so that its client stops sending.
impl Drop for Reading {
    fn drop(&mut self) {
        let cancelled = JsFuture::from(self.reader.cancel());
        spawn_local(async move {
            let _cancelled = cancelled.await;
        });
    }
}
