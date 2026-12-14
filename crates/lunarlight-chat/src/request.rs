//! The request for one message of a thread.

use lunarlight_http::base::{LED, led};
use lunarlight_http::percent::{Kept, encode};
use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_secret::{Secret, SecretText};

use crate::answer::{MOST_ANSWER_BYTES, Posted};
use crate::error::{Error, Kind};
use crate::target::{Target, Way};
use crate::thread::Thread;
use crate::vendor::Vendor;
use crate::write::{self, Ids};

/// The content type of every body: JSON, in UTF-8, as Slack and Teams ask
/// it to be named.
const JSON: &str = "application/json; charset=utf-8";
/// The header a Gotify application's token is carried in
/// (<https://gotify.net/docs/pushmsg>).
const GOTIFY_KEY: &str = "X-Gotify-Key";
/// The event every Matrix message is
/// (<https://spec.matrix.org/latest/client-server-api/#mroommessage>).
const MATRIX_MESSAGE: &str = "m.room.message";

impl Target {
    /// The request for message `index` of `thread`, which this target cut,
    /// where `posted` holds the vendor's answers to the messages before it,
    /// in order.
    ///
    /// A message after the first is a reply where the vendor threads: on
    /// Slack's Web API in the thread of the first (`thread_ts`), on Matrix
    /// in the thread the first opens and in reply to the one before it, on
    /// Mastodon in reply to the one before it. Through a webhook, on
    /// Discord, a Teams bot, ntfy and Gotify, it is posted after the one
    /// before it. A Matrix message is sent under a transaction id, a Mastodon status under an
    /// `Idempotency-Key` and a Discord bot's message under a nonce, each
    /// drawn from the post's [`key`](crate::Post::key), and such a request
    /// may be sent again where its answer was lost.
    ///
    /// The request reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `thread` was cut for another vendor;
    /// [`Kind::NoPart`] where it has no message `index`;
    /// [`Kind::Unthreaded`] where the vendor threads and `posted` holds no
    /// id of the message this one replies to; [`Kind::NoKey`] for Matrix,
    /// where the post has no key.
    pub fn request(
        &self,
        thread: &Thread,
        index: usize,
        posted: &[Posted],
    ) -> Result<Request, Error> {
        let vendor = self.vendor;
        if thread.vendor() != vendor {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let part = thread
            .parts
            .get(index)
            .ok_or_else(|| Error::of(Kind::NoPart, vendor))?;
        let first = index == 0;
        let ids = self.ids(thread, index, posted)?;
        let body = write::body(self, &thread.head, part, first, &ids);
        let key = thread.part_key(index);
        let request = match &self.way {
            Way::Webhook { url } => {
                let url = match vendor {
                    // Discord answers with the message, and its id, only
                    // where it is asked to wait for it.
                    Vendor::Discord => waited(url),
                    _ => led(url.expose(), LED),
                };
                Request::new(Method::Post, url).header("Content-Type", SecretText::plain(JSON))
            }
            Way::Api { base, token, place } => match vendor {
                Vendor::Discord => {
                    let url = format!("{base}/channels/{place}/messages");
                    let request = Request::new(Method::Post, SecretText::plain(url))
                        .header("Authorization", token.under("Bot"))
                        .header("Content-Type", SecretText::plain(JSON));
                    if key.is_some() {
                        request.repeatable()
                    } else {
                        request
                    }
                }
                Vendor::Matrix => {
                    let txn = key.ok_or_else(|| Error::of(Kind::NoKey, vendor))?;
                    let url = format!(
                        "{base}/_matrix/client/v3/rooms/{}/send/{MATRIX_MESSAGE}/{}",
                        encode(place.as_bytes(), Kept::UNRESERVED),
                        encode(txn.as_bytes(), Kept::UNRESERVED),
                    );
                    Request::new(Method::Put, SecretText::plain(url))
                        .bearer(token)
                        .header("Content-Type", SecretText::plain(JSON))
                        .repeatable()
                }
                Vendor::Teams => Request::new(
                    Method::Post,
                    SecretText::plain(format!(
                        "{base}/v3/conversations/{}/activities",
                        encode(place.as_bytes(), Kept::UNRESERVED)
                    )),
                )
                .bearer(token)
                .header("Content-Type", SecretText::plain(JSON)),
                _ => Request::new(
                    Method::Post,
                    SecretText::plain(format!("{base}/chat.postMessage")),
                )
                .bearer(token)
                .header("Content-Type", SecretText::plain(JSON)),
            },
            Way::Server { base, token } if vendor == Vendor::Gotify => {
                Request::new(Method::Post, SecretText::plain(format!("{base}/message")))
                    .header(GOTIFY_KEY, token.value())
                    .header("Content-Type", SecretText::plain(JSON))
            }
            Way::Server { base, token } => {
                let request = Request::new(
                    Method::Post,
                    SecretText::plain(format!("{base}/api/v1/statuses")),
                )
                .bearer(token)
                .header("Content-Type", SecretText::plain(JSON));
                match key.as_deref().map(IdempotencyKey::new) {
                    Some(Ok(key)) => request.idempotent(&key),
                    _ => request,
                }
            }
            Way::Topic { base, token, .. } => {
                let request = Request::new(Method::Post, SecretText::plain(format!("{base}/")))
                    .header("Content-Type", SecretText::plain(JSON));
                match token {
                    Some(token) => request.bearer(token),
                    None => request,
                }
            }
        };
        let request = self.identify(request);
        // An ntfy topic is named in the body, which is sealed: whoever
        // knows the name of a topic no token guards may write to it.
        let request = match &self.way {
            Way::Topic { .. } => request.sealed_body(body),
            _ => request.body(body),
        };
        Ok(request.at_most(MOST_ANSWER_BYTES))
    }

    /// `request`, saying who sends it where the target names an agent.
    pub(crate) fn identify(&self, request: Request) -> Request {
        match self.agent() {
            Some(agent) => request.identified(agent),
            None => request,
        }
    }

    /// What message `index` of `thread` names beside its words: the ids of
    /// the messages it replies to, where the vendor threads, and its key.
    fn ids(&self, thread: &Thread, index: usize, posted: &[Posted]) -> Result<Ids, Error> {
        let vendor = self.vendor;
        let key = thread.part_key(index);
        let Some(earlier) = index.checked_sub(1) else {
            return Ok(Ids {
                key,
                ..Ids::default()
            });
        };
        let id = |at: usize| {
            posted
                .get(at)
                .filter(|answer| answer.vendor() == vendor)
                .and_then(Posted::id)
                .map(ToOwned::to_owned)
                .ok_or_else(|| Error::of(Kind::Unthreaded, vendor))
        };
        let (root, before) = match (&self.way, vendor) {
            (Way::Api { .. }, Vendor::Slack) => (Some(id(0)?), None),
            (Way::Api { .. }, Vendor::Matrix) => (Some(id(0)?), Some(id(earlier)?)),
            (Way::Server { .. }, Vendor::Mastodon) => (None, Some(id(earlier)?)),
            _ => (None, None),
        };
        Ok(Ids { root, before, key })
    }
}

/// The URL of the Discord webhook `url`, asking it to wait for the message
/// and answer with it (<https://discord.com/developers/docs/resources/webhook#execute-webhook>),
/// its origin shown and the rest held.
fn waited(url: &Secret<String>) -> SecretText {
    let joint = if url.expose().contains('?') { '&' } else { '?' };
    led(url.expose(), LED).and(format!("{joint}wait=true"))
}

#[cfg(test)]
mod tests;
