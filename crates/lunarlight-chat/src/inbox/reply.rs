//! The answer to a command or a press, written as the requests its service
//! takes: through a Slack response URL, a Discord interaction's webhook,
//! the Matrix room in reply to the command, or the Teams conversation in
//! reply to its activity.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::base::{led, origin_of};
use lunarlight_http::{Method, Request};
use lunarlight_json::New;
use lunarlight_markdown::chat::{Measure, Message, Part, Profile};
use lunarlight_markdown::escaped;
use lunarlight_secret::{Secret, SecretText};

use super::discord::TOKEN;
use super::slack::RESPONSE_URL;
use super::{DISCORD_EPHEMERAL, Reply, Seen, To, under};
use crate::act::segment;
use crate::answer::MOST_ANSWER_BYTES;
use crate::bot::MOST_TEAMS_BOT_BYTES;
use crate::button::{self, Button, MOST_BUTTONS};
use crate::error::{Error, Kind};
use crate::request::{JSON, MATRIX_MESSAGE, activities_url, room_url};
use crate::target::{DISCORD_API, Target, Way};
use crate::vendor::{
    MOST_DISCORD_CONTENT_CHARS, MOST_MATRIX_CONTENT_BYTES, MOST_SLACK_SECTION_CHARS, Vendor,
};
use crate::write::{CARD_VERSION, MATRIX_HTML, MATRIX_THREAD, block, card};

/// The most messages an answer is cut into: the five a Slack response URL
/// takes in its thirty minutes
/// (<https://docs.slack.dev/interactivity/handling-user-interaction#message_responses>),
/// and a Discord interaction's webhook of a user's app in its fifteen.
pub const MOST_ANSWER_PARTS: usize = 5;

/// The tag each Matrix answer's transaction id is drawn under, from the
/// command's event and the answer's place, so that an answer sent again
/// is the same message.
const ANSWER_TXN: &str = "lunarlight-chat/answer/1";
/// The kind of Matrix message an answer is: a notice, which no bot answers,
/// so that two bots never answer each other
/// (<https://spec.matrix.org/latest/client-server-api/#mnotice>).
const NOTICE: &str = "m.notice";

impl Target {
    /// The requests that answer `reply` with `markdown`, seen as `seen`
    /// says where the service shows an answer to one member, in order.
    ///
    /// The Markdown is written in the service's markup, inert as a post's
    /// is, and cut into the fewest messages that fit, at most
    /// [`MOST_ANSWER_PARTS`]. Slack's go to the response URL, which needs
    /// no token, each a message of its own that replaces none. Discord's first takes the place of the word that the app
    /// is working, and each other follows it, through the interaction's
    /// webhook, which needs none either. A Matrix answer is a notice in
    /// reply to the command, in its thread where it was given in one, under
    /// a transaction id drawn from the command, and may be sent again.
    /// Matrix shows no answer to one member alone, so one seen by the
    /// asker alone opens a thread under the command, where it does not
    /// fill the room. A Teams answer replies to the activity, through the
    /// service it named, with the bot's token, which goes to the target's
    /// own service origin alone, as an Adaptive Card of its text, as a
    /// post to Teams is written, so that its Markdown is shown as a post's
    /// is. A Matrix or Teams answer is held to the target's
    /// [`Limits::message`](crate::Limits::message) where it is set, as a
    /// post is, and a Teams answer is counted in bytes of UTF-16, as the
    /// Bot Framework counts it, card and all. A target whose limits are
    /// [`lenient`](crate::Limits::lenient) answers with the text however it
    /// reads, as it posts one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `reply` is another service's, or the
    /// target of a Matrix or Teams answer is not its API's or its bot's;
    /// [`Kind::BadUrl`] where a Teams reply names a service off the
    /// target's origin; [`Kind::Markdown`] and [`Kind::TooNarrow`] as a
    /// post's are; [`Kind::TooManyParts`] where it is cut into more than
    /// [`MOST_ANSWER_PARTS`].
    pub fn answer(&self, reply: &Reply, markdown: &str, seen: Seen) -> Result<Vec<Request>, Error> {
        self.answer_with(reply, markdown, seen, &[])
    }

    /// The requests that answer `reply` as [`answer`](Self::answer) does,
    /// `buttons` under its last message, as a post carries them: Slack's in
    /// an `actions` block below a section of the text, Discord's as its
    /// `components`, and Teams' as its card's actions.
    ///
    /// Matrix shows no buttons, so a Matrix answer carries a link as a line
    /// of its own after the text, and an action's id on each of its
    /// messages, as the member the target's marking names with `.button`
    /// after it: a reader of a reply to one of them, which is how a member
    /// presses it, finds there which action it presses. It carries one
    /// action at most, which a reply then names alone.
    ///
    /// Each message is measured as though it carried the buttons, as which
    /// one is last is known once it is cut.
    ///
    /// # Errors
    ///
    /// As [`answer`](Self::answer)'s, and as a post's buttons are refused:
    /// [`Kind::Unsupported`], [`Kind::TooManyButtons`] and
    /// [`Kind::BadButton`]. Matrix refuses an action that carries a value,
    /// which it has no place for, as [`Kind::Unsupported`], and a second
    /// action as [`Kind::TooManyButtons`].
    pub fn answer_with(
        &self,
        reply: &Reply,
        markdown: &str,
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let vendor = self.vendor;
        if reply.vendor() != vendor {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let (buttons, action, links) = if vendor == Vendor::Matrix {
            let (action, links) = matrix_buttons(buttons)?;
            (Vec::new(), action, links)
        } else {
            (self.held_buttons(buttons)?, None, String::new())
        };
        let lined;
        let markdown = if links.is_empty() {
            markdown
        } else {
            lined = format!("{markdown}\n\n{links}");
            lined.as_str()
        };
        let member = format!("{}.button", self.marking);
        let pressed = action.map(|id| (member.as_str(), id));
        let profile = vendor.profile().limits(self.limits.markdown_limits());
        let lenient = self.limits.is_lenient();
        let parts = match &reply.to {
            To::Slack { .. } => chunked(
                &profile.length(Measure::Chars, MOST_SLACK_SECTION_CHARS),
                markdown,
                lenient,
            ),
            To::Discord { .. } => chunked(
                &profile.length(Measure::Chars, MOST_DISCORD_CONTENT_CHARS),
                markdown,
                lenient,
            ),
            To::Matrix { event, thread, .. } => {
                let most = self
                    .limits
                    .most_message()
                    .unwrap_or(MOST_MATRIX_CONTENT_BYTES);
                chunked_fitting(&profile, markdown, lenient, |message: &Message, _: Part| {
                    matrix(message, event, thread.as_deref(), seen, pressed).len() <= most
                })
            }
            // The Bot Framework counts a message in bytes of UTF-16, two to
            // each unit, as a post's is counted.
            To::Teams { activity, .. } => {
                let most = self.limits.most_message().unwrap_or(MOST_TEAMS_BOT_BYTES);
                chunked_fitting(&profile, markdown, lenient, |message: &Message, _: Part| {
                    Measure::Utf16
                        .count(&teams(message, activity, &buttons))
                        .saturating_mul(2)
                        <= most
                })
            }
        }
        .map_err(|error| Error::unreadable(&error, vendor))?;
        if parts.len() > MOST_ANSWER_PARTS {
            return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), MOST_ANSWER_PARTS));
        }
        let last = parts.len().saturating_sub(1);
        parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let shown = if index == last { &buttons[..] } else { &[] };
                let carried = Carried {
                    buttons: shown,
                    pressed,
                };
                self.answered(&reply.to, index, part, seen, &carried)
            })
            .collect()
    }

    /// The request for message `index` of an answer to `to`, `part`,
    /// carrying what `carried` says beside it.
    fn answered(
        &self,
        to: &To,
        index: usize,
        part: &Message,
        seen: Seen,
        carried: &Carried<'_>,
    ) -> Result<Request, Error> {
        let vendor = self.vendor;
        // Where the target reaches its vendor's API: a Matrix or Teams
        // answer goes there alone, and Discord's goes to its own otherwise.
        let api = match &self.way {
            Way::Api { base, .. } => Some(base.as_str()),
            _ => None,
        };
        let unsupported = || Error::of(Kind::Unsupported, vendor);
        match to {
            To::Slack { url } => {
                let shown = match seen {
                    Seen::Asker => "ephemeral",
                    Seen::Everyone => "in_channel",
                };
                // Each says it replaces nothing, as Slack's page warns an
                // answer to a press must, or it takes the pressed message's
                // place (<https://docs.slack.dev/interactivity/handling-user-interaction#message_responses>).
                let mut members = vec![
                    ("response_type", New::String(shown)),
                    ("replace_original", New::Bool(false)),
                    ("text", New::String(part.body())),
                ];
                // Blocks are shown in place of the text, which stays as
                // what a notification shows.
                if let Some(actions) = button::slack(carried.buttons) {
                    let section = New::Object(vec![
                        ("type", New::String("section")),
                        (
                            "text",
                            New::Object(vec![
                                ("type", New::String("mrkdwn")),
                                ("text", New::String(part.body())),
                            ]),
                        ),
                    ]);
                    members.push(("blocks", New::Array(vec![section, actions])));
                }
                let body = New::Object(members).compact();
                let request = Request::new(Method::Post, led(url.expose(), RESPONSE_URL));
                Ok(self.tokenless(request, body))
            }
            To::Discord {
                application, token, ..
            } => {
                let base = api.unwrap_or(DISCORD_API);
                let hook = SecretText::plain(format!("{base}/webhooks/{}/", segment(application)))
                    .and_secret(Secret::named(TOKEN, segment(token.expose())));
                let content = ("content", New::String(part.body()));
                let components = button::discord(carried.buttons).map(|rows| ("components", rows));
                let nobody = New::Object(vec![("parse", New::Array(Vec::new()))]);
                let mentions = ("allowed_mentions", nobody);
                // The first takes the place of the word that the app is
                // working, and is seen as that word was.
                let (request, body) = if index == 0 {
                    let mut members = vec![content];
                    members.extend(components);
                    members.push(mentions);
                    let body = New::Object(members).compact();
                    let url = hook.and("/messages/@original");
                    (Request::new(Method::Patch, url), body)
                } else {
                    let mut members = vec![content];
                    members.extend(components);
                    if seen == Seen::Asker {
                        members.push(("flags", New::Number(DISCORD_EPHEMERAL)));
                    }
                    members.push(mentions);
                    (
                        Request::new(Method::Post, hook),
                        New::Object(members).compact(),
                    )
                };
                Ok(self.tokenless(request, body))
            }
            To::Matrix {
                room,
                event,
                thread,
            } => {
                let base = api.ok_or_else(unsupported)?;
                let place_of = u64::try_from(index).unwrap_or(u64::MAX);
                let txn = Parts::new(Framing::BigEndian, ANSWER_TXN)
                    .part(event.as_str())
                    .part(place_of.to_be_bytes())
                    .digest()
                    .half_hex();
                let url = format!("{}/send/{MATRIX_MESSAGE}/{txn}", room_url(base, room));
                let request = Request::new(Method::Put, SecretText::plain(url)).repeatable();
                let body = matrix(part, event, thread.as_deref(), seen, carried.pressed);
                Ok(self.sent(request, Some(body)))
            }
            To::Teams {
                service,
                conversation,
                activity,
            } => {
                let base = api.ok_or_else(unsupported)?;
                // The service an activity named is answered on the bot's own
                // origin alone, and a base with no origin every reader
                // agrees on has none.
                if origin_of(base).is_none_or(|own| under(service, &own).is_none()) {
                    return Err(Error::of(Kind::BadUrl, vendor));
                }
                let url = format!(
                    "{}/{}",
                    activities_url(service, conversation),
                    segment(activity)
                );
                let request = Request::new(Method::Post, SecretText::plain(url));
                Ok(self.sent(request, Some(teams(part, activity, carried.buttons))))
            }
        }
    }

    /// `request`, carrying `body` as JSON and the target's agent and no
    /// credential, its URL being one, reading at most
    /// [`MOST_ANSWER_BYTES`] of its answer.
    pub(super) fn tokenless(&self, request: Request, body: String) -> Request {
        let request = request
            .header("Content-Type", SecretText::plain(JSON))
            .body(body);
        self.identify(request).at_most(MOST_ANSWER_BYTES)
    }
}

/// What a message of an answer carries beside its text: the buttons, on
/// the last, and on each Matrix message the member that names its action,
/// and the action's id.
struct Carried<'a> {
    buttons: &'a [Button],
    pressed: Option<(&'a str, &'a str)>,
}

/// The buttons of a Matrix answer: the id of its one action, where it has
/// one, and its links, each a line of Markdown of its own.
///
/// # Errors
///
/// [`Kind::TooManyButtons`] where there are more than [`MOST_BUTTONS`], or
/// more than one action; [`Kind::Unsupported`] where the action carries a
/// value.
fn matrix_buttons(buttons: &[Button]) -> Result<(Option<&str>, String), Error> {
    let too_many = |count, most| Error::of(Kind::TooManyButtons, Vendor::Matrix).sized(count, most);
    if buttons.len() > MOST_BUTTONS {
        return Err(too_many(buttons.len(), MOST_BUTTONS));
    }
    let actions: Vec<&Button> = buttons
        .iter()
        .filter(|button| button.id().is_some())
        .collect();
    if actions.len() > 1 {
        return Err(too_many(actions.len(), 1));
    }
    if actions.iter().any(|action| action.carries().is_some()) {
        return Err(Error::of(Kind::Unsupported, Vendor::Matrix));
    }
    let lines: Vec<String> = buttons
        .iter()
        .filter_map(|button| {
            let url = button.url()?;
            Some(format!("[{}](<{url}>)", escaped(button.label())))
        })
        .collect();
    let action = actions.first().and_then(|action| action.id());
    Ok((action, lines.join("\n\n")))
}

/// A Matrix answer, `part`, as a notice in reply to the command `event`, in
/// the thread `thread` names where it was given in one, mentioning no one.
/// One given outside a thread and seen as `seen` says by the asker alone
/// opens a thread under it, replying to it as a client that shows no
/// threads falls back to
/// (<https://spec.matrix.org/latest/client-server-api/#fallback-for-unthreaded-clients>).
fn matrix(
    part: &Message,
    event: &str,
    thread: Option<&str>,
    seen: Seen,
    pressed: Option<(&str, &str)>,
) -> String {
    let replied = New::Object(vec![("event_id", New::String(event))]);
    let threaded = |root, falling_back| {
        New::Object(vec![
            ("rel_type", New::String(MATRIX_THREAD)),
            ("event_id", New::String(root)),
            ("is_falling_back", New::Bool(falling_back)),
            ("m.in_reply_to", replied.clone()),
        ])
    };
    let relation = match (thread, seen) {
        (Some(root), _) => threaded(root, false),
        (None, Seen::Asker) => threaded(event, true),
        (None, Seen::Everyone) => New::Object(vec![("m.in_reply_to", replied.clone())]),
    };
    let mut members = vec![
        ("msgtype", New::String(NOTICE)),
        ("body", New::String(part.body())),
    ];
    if let Some(html) = part.html() {
        members.push(("format", New::String(MATRIX_HTML)));
        members.push(("formatted_body", New::String(html)));
    }
    members.push(("m.mentions", New::Object(Vec::new())));
    members.push(("m.relates_to", relation));
    if let Some((member, id)) = pressed {
        members.push((member, New::String(id)));
    }
    New::Object(members).compact()
}

/// `markdown` cut by `profile`'s lengths, and where the target is
/// `lenient`, cut however it reads, as a post's text is.
fn chunked(
    profile: &Profile,
    markdown: &str,
    lenient: bool,
) -> Result<Vec<Message>, lunarlight_markdown::Error> {
    if lenient {
        return Ok(profile.chunk_or_literal(markdown).into_written());
    }
    profile.chunk(markdown)
}

/// `markdown` cut into the parts `fits` holds for, as
/// [`chunked`] cuts it by the profile's lengths.
fn chunked_fitting(
    profile: &Profile,
    markdown: &str,
    lenient: bool,
    fits: impl Fn(&Message, Part) -> bool,
) -> Result<Vec<Message>, lunarlight_markdown::Error> {
    if lenient {
        return Ok(profile
            .chunk_fitting_or_literal(markdown, fits)
            .into_written());
    }
    profile.chunk_fitting(markdown, fits)
}

/// A Teams answer, `part`, as a message in reply to the activity
/// `activity` that carries one Adaptive Card of its text, and `buttons` as
/// its actions.
fn teams(part: &Message, activity: &str, buttons: &[Button]) -> String {
    let (actions, version) = button::teams(buttons, CARD_VERSION);
    let card = card(vec![block(part.body())], actions, Vec::new(), version);
    New::Object(vec![
        ("type", New::String("message")),
        ("attachments", New::Array(vec![card])),
        ("replyToId", New::String(activity)),
    ])
    .compact()
}
