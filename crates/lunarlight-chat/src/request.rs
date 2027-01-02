//! The request for one message of a thread.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::base::{LED, led_from};
use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_secret::{Secret, SecretText};

use crate::act::{escaped, segment};
use crate::answer::{MOST_ANSWER_BYTES, Posted, names_thread};
use crate::error::{Error, Kind};
use crate::target::{Access, Later, Shown, Target, Way};
use crate::thread::Thread;
use crate::vendor::{MOST_DISCORD_NONCE_CHARS, Vendor};
use crate::write::{self, Ids};

/// The content type of every body: JSON, in UTF-8, as Slack and Teams ask
/// it to be named.
pub(crate) const JSON: &str = "application/json; charset=utf-8";
/// The header a Gotify application's token is carried in, and a client's
/// (<https://gotify.net/docs/pushmsg>, <https://gotify.net/api-docs>).
pub(crate) const GOTIFY_KEY: &str = "X-Gotify-Key";
/// The event every Matrix message is
/// (<https://spec.matrix.org/latest/client-server-api/#mroommessage>).
pub(crate) const MATRIX_MESSAGE: &str = "m.room.message";
/// The tag a Discord nonce is drawn under from a key too long to be one.
const NONCE_KEY: &str = "lunarlight-chat/nonce/1";

impl Target {
    /// The request for message `index` of `thread`, which this target cut,
    /// where `posted` holds the vendor's answers to the messages before it,
    /// in order.
    ///
    /// A message after the first is a reply where the vendor threads: on
    /// Slack's Web API in the thread of the first (`thread_ts`), on Matrix
    /// in the thread the first opens and in reply to the one before it, on
    /// Mastodon in reply to the one before it, on Discord in the thread the
    /// answer to the first names (the one a forum post opened, or the one
    /// the first was posted into), and from a [`threaded`](Self::threaded)
    /// Teams bot in the first's thread.
    /// Through a webhook, on Discord, a Teams bot, ntfy, Gotify and Apprise, it is
    /// posted after the one before it. A Discord bot's first message to a
    /// forum starts the post's thread, and carries no nonce. A Matrix
    /// message is sent under a transaction id, a Mastodon status under an
    /// `Idempotency-Key` and a Discord bot's message under a nonce, each
    /// drawn from the post's [`key`](crate::Post::key), and such a request
    /// may be sent again where its answer was lost.
    ///
    /// The request reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `thread` was cut for another vendor, or
    /// the target is in [no place](Self::is_placed); [`Kind::NoToken`] where
    /// it is one that holds none ([`discord_unsigned`](Self::discord_unsigned));
    /// [`Kind::NoPart`] where it has no message `index`;
    /// [`Kind::Unthreaded`] where the vendor threads and `posted` holds no
    /// id of the message this one replies to, or for a Discord forum post
    /// no answer to its first message; [`Kind::NoKey`] for Matrix,
    /// where the post has no key.
    pub fn request(
        &self,
        thread: &Thread,
        index: usize,
        posted: &[Posted],
    ) -> Result<Request, Error> {
        self.requested(thread, index, posted, thread.part_key(index))
    }

    /// The request for message `index` of `thread`, as
    /// [`request`](Self::request) writes it, sent under `key`, which the
    /// caller chose for this message alone in place of one drawn from the
    /// post's [`key`](crate::Post::key): a caller that keeps a key of its
    /// own for each message sends it again under the same one. A Matrix
    /// message's transaction id is `key`, a Mastodon status's
    /// `Idempotency-Key` is `key`, and a Discord bot's nonce is `key` where
    /// it is at most [`MOST_DISCORD_NONCE_CHARS`] characters, and otherwise
    /// the first [`MOST_DISCORD_NONCE_CHARS`] hexadecimal digits of a
    /// SHA-256 of it, which Discord takes as a nonce
    /// (<https://discord.com/developers/docs/resources/message#create-message>).
    ///
    /// # Errors
    ///
    /// As [`request`](Self::request), and [`Kind::Unsupported`] where the
    /// target sends no message under a key: a webhook, Slack, a Teams bot,
    /// ntfy, Gotify, Apprise, and the first message of a Discord forum post, which
    /// opens its thread and takes no nonce.
    pub fn request_keyed(
        &self,
        thread: &Thread,
        index: usize,
        posted: &[Posted],
        key: &IdempotencyKey,
    ) -> Result<Request, Error> {
        self.tokened()?;
        let keyed = match (&self.way, self.vendor) {
            (Way::Api { .. }, Vendor::Matrix) | (Way::Server { .. }, Vendor::Mastodon) => {
                key.as_str().to_owned()
            }
            (Way::Api { .. }, Vendor::Discord) if index != 0 || !self.forum => nonce(key),
            _ => return Err(Error::of(Kind::Unsupported, self.vendor)),
        };
        self.requested(thread, index, posted, Some(keyed))
    }

    /// The request for message `index` of `thread`, sent under `key` where
    /// there is one.
    fn requested(
        &self,
        thread: &Thread,
        index: usize,
        posted: &[Posted],
        key: Option<String>,
    ) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        if thread.vendor() != vendor {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let part = thread
            .parts
            .get(index)
            .ok_or_else(|| Error::of(Kind::NoPart, vendor))?;
        let first = index == 0;
        let ids = self.ids(index, posted, key.clone())?;
        let body = write::body(self, &thread.head, part, first, &ids);
        let json = |method: Method, url: String| {
            self.authorized(Request::new(method, SecretText::plain(url)))
                .header("Content-Type", SecretText::plain(JSON))
        };
        let request = match &self.way {
            Way::Webhook { url } => {
                // A webhook that is not addressed has no URL to write to.
                let url = url
                    .as_ref()
                    .ok_or_else(|| Error::of(Kind::BadUrl, vendor))?;
                if vendor == Vendor::Apprise {
                    return Ok(self.relayed(self.hooked(url, url.expose()), body));
                }
                let buttons = first && !thread.head.buttons.is_empty();
                let url = self.hook(url, ids.root.as_deref(), buttons);
                self.authorized(
                    Request::new(Method::Post, url).header("Content-Type", SecretText::plain(JSON)),
                )
            }
            Way::Api { base, place, .. } => match vendor {
                Vendor::Discord if first && self.forum => {
                    json(Method::Post, format!("{base}/channels/{place}/threads"))
                }
                Vendor::Discord => {
                    let channel = ids.root.as_deref().unwrap_or(place);
                    let request = json(
                        Method::Post,
                        format!("{base}/channels/{}/messages", segment(vendor, channel)?),
                    );
                    if key.is_some() {
                        request.repeatable()
                    } else {
                        request
                    }
                }
                Vendor::Matrix => {
                    let txn = key.ok_or_else(|| Error::of(Kind::NoKey, vendor))?;
                    json(
                        Method::Put,
                        format!(
                            "{}/send/{MATRIX_MESSAGE}/{}",
                            room_url(base, place)?,
                            segment(vendor, &txn)?,
                        ),
                    )
                    .repeatable()
                }
                Vendor::Teams => {
                    let url = match &ids.root {
                        // A threaded bot's later message replies in the
                        // thread its first opened.
                        Some(root) => format!(
                            "{base}/v3/conversations/{}/replyChains/{}",
                            segment(vendor, place)?,
                            segment(vendor, root)?,
                        ),
                        None => activities_url(base, place)?,
                    };
                    json(Method::Post, url)
                }
                _ => json(Method::Post, format!("{base}/chat.postMessage")),
            },
            Way::Unplaced { .. } => return Err(Error::of(Kind::Unsupported, vendor)),
            Way::Server { base, .. } if vendor == Vendor::Gotify => {
                json(Method::Post, format!("{base}/message"))
            }
            Way::Server { base, .. } => {
                let request = json(Method::Post, format!("{base}/api/v1/statuses"));
                match key.as_deref().map(IdempotencyKey::new) {
                    Some(Ok(key)) => request.idempotent(&key),
                    _ => request,
                }
            }
            Way::Topic { base, topic, .. } => return Ok(self.notified(base, topic, body)),
        };
        let request = self.identify(request).body(body);
        Ok(request.at_most(MOST_ANSWER_BYTES))
    }

    /// The URL a message is posted to through the webhook `url`: on Discord
    /// into the thread `root` names, where it names one, and asking for the
    /// message's `buttons` to be shown, where it has any.
    fn hook(&self, url: &Secret<String>, root: Option<&str>, buttons: bool) -> SecretText {
        match (self.vendor, root) {
            // A later message of a forum post goes into the thread its first
            // opened.
            (Vendor::Discord, Some(thread)) => self
                .waited(url)
                .and(format!("&thread_id={}", escaped(thread))),
            // Discord answers with the message, and its id, only where it is
            // asked to wait for it, and shows its buttons only where it is
            // asked to.
            (Vendor::Discord, None) if buttons => self.waited(url).and("&with_components=true"),
            (Vendor::Discord, None) => self.waited(url),
            _ => self.hooked(url, url.expose()),
        }
    }

    /// The request that posts `body` to the ntfy topic or to the Apprise
    /// configuration `topic` on the server at `base`.
    ///
    /// An ntfy topic is named in the body, which is sealed: whoever knows
    /// the name of a topic nothing guards may write to it. The body is
    /// bytes, so a topic bound to hosts holds the request to them by its
    /// name and hosts, kept beside the body. An Apprise configuration is
    /// named in the URL, which holds its key as a secret.
    fn notified(&self, base: &str, topic: &Secret<String>, body: String) -> Request {
        if self.vendor == Vendor::Apprise {
            let url = SecretText::plain(format!("{base}/notify/")).and_secret(topic.clone());
            return self.relayed(url, body);
        }
        let mut request = self
            .posting(SecretText::plain(format!("{base}/")))
            .sealed_body(body);
        request.carries = topic.carried().into_iter().collect();
        request
    }

    /// The request that posts `body` to the Apprise API at `url`, which says
    /// why it refused in JSON where it is asked to. A body that names the
    /// services to notify holds their credentials, so it is sealed, and the
    /// request is held to the hosts of each that is bound to any.
    fn relayed(&self, url: SecretText, body: String) -> Request {
        let request = self
            .posting(url)
            .header("Accept", SecretText::plain("application/json"));
        if self.services.is_empty() {
            return request.body(body);
        }
        let mut request = request.sealed_body(body);
        request.carries = self.services.iter().filter_map(Secret::carried).collect();
        request
    }

    /// A `POST` of JSON to `url` with the target's credential and agent,
    /// reading at most [`MOST_ANSWER_BYTES`] of its answer, its body yet to
    /// be given.
    pub(crate) fn posting(&self, url: SecretText) -> Request {
        self.identify(self.authorized(
            Request::new(Method::Post, url).header("Content-Type", SecretText::plain(JSON)),
        ))
        .at_most(MOST_ANSWER_BYTES)
    }

    /// `request`, carrying the target's credential as its vendor takes it:
    /// a Discord bot's token under `Bot`, a Gotify application's in its own
    /// header, every other token as a bearer's, a login as it is made, and
    /// none for a chat's webhook, whose URL is its credential, a receiver or
    /// a topic nothing guards, or a bot that is not signed in, whose caller
    /// adds it.
    pub(crate) fn authorized(&self, request: Request) -> Request {
        match &self.way {
            Way::Api {
                token: Some(token), ..
            }
            | Way::Unplaced {
                token: Some(token), ..
            } if self.vendor == Vendor::Discord => {
                request.header("Authorization", token.under("Bot"))
            }
            Way::Server { token, .. } if self.vendor == Vendor::Gotify => {
                request.header(GOTIFY_KEY, token.value())
            }
            Way::Api {
                token: Some(token), ..
            }
            | Way::Unplaced {
                token: Some(token), ..
            }
            | Way::Server { token, .. } => request.bearer(token),
            Way::Api { token: None, .. } | Way::Unplaced { token: None, .. } => request,
            Way::Topic { access, .. } => guarded(request, access.as_ref()),
            Way::Webhook { .. } => guarded(request, self.guard.as_ref()),
        }
    }

    /// `written`, a URL made from the webhook's `url`, as a request holds
    /// it: its origin shown and the rest held, or all of it held where the
    /// target is [`sealed`](Self::sealed), either way under the name of
    /// `url` and bound to the hosts it is bound to.
    pub(crate) fn hooked(&self, url: &Secret<String>, written: &str) -> SecretText {
        if self.shown == Shown::Nothing {
            SecretText::secret(url.derived(written))
        } else {
            led_from(url, written, LED)
        }
    }

    /// The URL of the Discord webhook `url`, asking it to wait for the
    /// message and answer with it
    /// (<https://discord.com/developers/docs/resources/webhook#execute-webhook>),
    /// held as [`hooked`](Self::hooked) holds one.
    fn waited(&self, url: &Secret<String>) -> SecretText {
        let joint = if url.expose().contains('?') { '&' } else { '?' };
        self.hooked(url, url.expose())
            .and(format!("{joint}wait=true"))
    }

    /// `request`, saying who sends it where the target names an agent.
    pub(crate) fn identify(&self, request: Request) -> Request {
        match self.agent() {
            Some(agent) => request.identified(agent),
            None => request,
        }
    }

    /// What message `index` of a thread names beside its words: the ids of
    /// the messages it replies to, where the vendor threads, and `key`.
    fn ids(&self, index: usize, posted: &[Posted], key: Option<String>) -> Result<Ids, Error> {
        let vendor = self.vendor;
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
            // A webhook whose URL names a thread posts every message into it.
            (Way::Webhook { url: Some(url) }, Vendor::Discord) if names_thread(url.expose()) => {
                (None, None)
            }
            // A later message goes into the thread the first is in, or
            // opened in a forum, which Discord names by the first's id.
            (_, Vendor::Discord) => {
                let first = posted.first().filter(|answer| answer.vendor() == vendor);
                let thread = first.and_then(|first| self.thread_of(first));
                if self.forum && thread.is_none() {
                    return Err(Error::of(Kind::Unthreaded, vendor));
                }
                (thread.map(ToOwned::to_owned), None)
            }
            (Way::Api { .. }, Vendor::Teams) if self.later == Later::InThread => {
                (Some(id(0)?), None)
            }
            _ => (None, None),
        };
        Ok(Ids { root, before, key })
    }
}

/// `request`, carrying `access` where there is any.
fn guarded(request: Request, access: Option<&Access>) -> Request {
    match access {
        Some(Access::Token(token)) => request.bearer(token),
        Some(Access::Login(login)) => request.header("Authorization", login.clone()),
        None => request,
    }
}

/// The Discord nonce of `key`: the key where Discord takes it as one, and
/// the first hexadecimal digits of a SHA-256 of it, drawn under
/// [`NONCE_KEY`], where it is longer.
pub(crate) fn nonce(key: &IdempotencyKey) -> String {
    let key = key.as_str();
    if key.chars().count() <= MOST_DISCORD_NONCE_CHARS {
        return key.to_owned();
    }
    Parts::new(Framing::BigEndian, NONCE_KEY)
        .part(key)
        .digest()
        .hex()
        .chars()
        .take(MOST_DISCORD_NONCE_CHARS)
        .collect()
}

/// The URL of the Matrix room `room` on the homeserver at `base`.
///
/// # Errors
///
/// [`Kind::BadId`] as [`segment`].
pub(crate) fn room_url(base: &str, room: &str) -> Result<String, Error> {
    let room = segment(Vendor::Matrix, room)?;
    Ok(format!("{base}/_matrix/client/v3/rooms/{room}"))
}

/// The URL of the activities of the Teams conversation `conversation`
/// through the Bot Framework's service at `base`.
///
/// # Errors
///
/// [`Kind::BadId`] as [`segment`].
fn activities_url(base: &str, conversation: &str) -> Result<String, Error> {
    let conversation = segment(Vendor::Teams, conversation)?;
    Ok(format!("{base}/v3/conversations/{conversation}/activities"))
}

/// The URL of the activity `id` among them: one to edit, to delete or to
/// reply to.
///
/// # Errors
///
/// [`Kind::BadId`] as [`segment`].
pub(crate) fn activity_url(base: &str, conversation: &str, id: &str) -> Result<String, Error> {
    let activities = activities_url(base, conversation)?;
    Ok(format!("{activities}/{}", segment(Vendor::Teams, id)?))
}

#[cfg(test)]
mod tests;
