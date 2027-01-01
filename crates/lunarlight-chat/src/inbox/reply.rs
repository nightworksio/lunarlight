//! The answer to a command or a press, written as the requests its service
//! takes: through a Slack response URL, a Discord interaction's webhook,
//! the Matrix room in reply to the command, or the Teams conversation in
//! reply to its activity.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::base::{led, origin_of};
use lunarlight_http::{Method, Request};
use lunarlight_json::New;
use lunarlight_lines::Measure;
use lunarlight_markdown::chat::{Message, Part};
use lunarlight_markdown::escaped;
use lunarlight_secret::{Secret, SecretText};

use super::at_once::most_sections;
use super::discord::TOKEN;
use super::slack::RESPONSE_URL;
use super::{DISCORD_EPHEMERAL, Reply, Seen, To, under};
use crate::act::segment;
use crate::answer::MOST_ANSWER_BYTES;
use crate::bot::MOST_TEAMS_BOT_BYTES;
use crate::button::{self, Button, MOST_BUTTONS};
use crate::error::{Error, Kind};
use crate::request::{JSON, MATRIX_MESSAGE, activities_url, room_url};
use crate::target::{DISCORD_API, Sections, Target};
use crate::vendor::{
    MOST_DISCORD_CONTENT_CHARS, MOST_MATRIX_CONTENT_BYTES, MOST_SLACK_SECTION_CHARS, Vendor,
};
use crate::write::{CARD_VERSION, block, card, matrix_notice, matrix_reply, section};

/// The most messages of an answer to Slack: the five a response URL takes
/// in its thirty minutes
/// (<https://docs.slack.dev/interactivity/handling-user-interaction#message_responses>).
/// No limits of the caller's raise it, as Slack takes no more.
pub const MOST_SLACK_ANSWERS: usize = 5;

/// The tag each Matrix answer's transaction id is drawn under, from the
/// command's event and the answer's place, so that an answer sent again
/// is the same message.
const ANSWER_TXN: &str = "lunarlight-chat/answer/1";

impl Target {
    /// The requests that answer `reply` with `markdown`, seen as `seen`
    /// says where the service shows an answer to one member, in order.
    ///
    /// The Markdown is written in the service's markup, inert as a post's
    /// is, and cut into the fewest messages that fit, at most as many as the
    /// target's [`Limits::answer_parts`](crate::Limits::answer_parts), and
    /// on Slack [`MOST_SLACK_ANSWERS`]. Slack's go to the response URL, which needs
    /// no token, each a message of its own that replaces none, or a section
    /// of one where the target is
    /// [`gathering_sections`](Self::gathering_sections). Discord's first takes the place of the word that the app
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
    /// post's are; [`Kind::TooManyParts`], with the
    /// [`sizes`](Error::sizes), where it is cut into more messages than
    /// that.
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
    /// which it has no place for, or asks to be confirmed, as
    /// [`Kind::Unsupported`], and a second action as
    /// [`Kind::TooManyButtons`].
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
        let (parts, _) = match &reply.to {
            To::Slack { .. } => {
                let profile = profile.length(Measure::Chars, MOST_SLACK_SECTION_CHARS);
                self.chunked(&profile, markdown, |message, part| {
                    profile.fits(message, part)
                })
            }
            To::Discord { .. } => {
                let profile = profile.length(Measure::Chars, MOST_DISCORD_CONTENT_CHARS);
                self.chunked(&profile, markdown, |message, part| {
                    profile.fits(message, part)
                })
            }
            To::Matrix { event, thread, .. } => {
                let most = self
                    .limits
                    .most_message()
                    .unwrap_or(MOST_MATRIX_CONTENT_BYTES);
                self.chunked(&profile, markdown, |message: &Message, _: Part| {
                    let line = (message.body(), message.html());
                    matrix(line, event, thread.as_deref(), seen, pressed).len() <= most
                })
            }
            // The Bot Framework counts a message in bytes of UTF-16, two to
            // each unit, as a post's is counted.
            To::Teams { activity, .. } => {
                let most = self.limits.most_message().unwrap_or(MOST_TEAMS_BOT_BYTES);
                self.chunked(&profile, markdown, |message: &Message, _: Part| {
                    Measure::Utf16
                        .count(&teams(message.body(), activity, &buttons))
                        .saturating_mul(2)
                        <= most
                })
            }
        }?;
        if let (To::Slack { url }, Sections::Blocks) = (&reply.to, self.sections) {
            let sections: Vec<&str> = parts.iter().map(Message::body).collect();
            return self.gathered(url, &sections, seen, &buttons);
        }
        self.few(parts.len())?;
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

    /// Whether `parts` messages are as few as one answer of the target's
    /// may be: its limits' own number, and no more on Slack than a
    /// response URL takes.
    ///
    /// # Errors
    ///
    /// [`Kind::TooManyParts`], with the sizes, for more.
    pub(super) fn few(&self, parts: usize) -> Result<(), Error> {
        let set = self.limits.most_answer_parts();
        let most = if self.vendor == Vendor::Slack {
            set.min(MOST_SLACK_ANSWERS)
        } else {
            set
        };
        if parts > most {
            return Err(Error::of(Kind::TooManyParts, self.vendor).sized(parts, most));
        }
        Ok(())
    }

    /// The request for message `index` of an answer to `to`, `part`,
    /// carrying what `carried` says beside it.
    pub(super) fn answered(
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
        let api = self.api_base();
        let unsupported = || Error::of(Kind::Unsupported, vendor);
        match to {
            To::Slack { url } => Ok(self.slack_sent(url, &[part.body()], carried.buttons, seen)),
            To::Discord {
                application, token, ..
            } => {
                let base = api.unwrap_or(DISCORD_API);
                let hook = SecretText::plain(format!(
                    "{base}/webhooks/{}/",
                    segment(vendor, application)?
                ))
                .and_secret(Secret::named(TOKEN, segment(vendor, token.expose())?));
                let said = self.unclaimed(part.body());
                let content = ("content", New::String(&said));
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
                        members.push(("flags", New::from(DISCORD_EPHEMERAL)));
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
                let line = (part.body(), part.html());
                let body = matrix(line, event, thread.as_deref(), seen, carried.pressed);
                Ok(self.matrix_answer(&room_url(base, room)?, event, index, body))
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
                    activities_url(service, conversation)?,
                    segment(vendor, activity)?
                );
                let request = Request::new(Method::Post, SecretText::plain(url));
                Ok(self.sent(request, Some(teams(part.body(), activity, carried.buttons))))
            }
        }
    }

    /// The requests that answer through the Slack response URL `url` with
    /// `sections` gathered into messages, each of as many as one holds
    /// beside `buttons`, which are under the last.
    ///
    /// # Errors
    ///
    /// As [`few`](Self::few), for the messages.
    pub(super) fn gathered(
        &self,
        url: &Secret<String>,
        sections: &[&str],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let messages: Vec<&[&str]> = sections.chunks(most_sections(buttons)).collect();
        self.few(messages.len())?;
        let last = messages.len().saturating_sub(1);
        Ok(messages
            .iter()
            .enumerate()
            .map(|(index, message)| {
                let shown = if index == last { buttons } else { &[] };
                self.slack_sent(url, message, shown, seen)
            })
            .collect())
    }

    /// The same target, its answers to Slack gathered: each section of an
    /// answer, as much text as Slack shows in one, is a block of one message
    /// in place of a message of its own, [`MOST_SLACK_BLOCKS`](crate::MOST_SLACK_BLOCKS) of them and the
    /// buttons at most, and what one message does not hold is in the next. So a text of some 150,000 characters is one message, where it
    /// would be fifty and a response URL takes [`MOST_SLACK_ANSWERS`]. Its
    /// notification shows the first section.
    ///
    /// It gathers an [`answer`](Self::answer) in Markdown and the parts of
    /// an [`answer_written`](Self::answer_written) alike, and the
    /// [`Limits::answer_parts`](crate::Limits::answer_parts) count its
    /// messages.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's.
    pub fn gathering_sections(self) -> Result<Self, Error> {
        if self.vendor != Vendor::Slack {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            sections: Sections::Blocks,
            ..self
        })
    }

    /// Whether its answers to Slack are gathered into as few messages as
    /// hold their sections.
    #[must_use]
    pub const fn gathers_sections(&self) -> bool {
        matches!(self.sections, Sections::Blocks)
    }

    /// The request that says `sections` through the Slack response URL
    /// `url`, `buttons` under them, seen as `seen` says.
    ///
    /// It says it replaces nothing, as Slack's page warns an answer to a
    /// press must, or it takes the pressed message's place
    /// (<https://docs.slack.dev/interactivity/handling-user-interaction#message_responses>).
    fn slack_sent(
        &self,
        url: &Secret<String>,
        sections: &[&str],
        buttons: &[Button],
        seen: Seen,
    ) -> Request {
        let mut members = slack_said(sections, buttons, seen);
        members.push(("replace_original", New::Bool(false)));
        let request = Request::new(Method::Post, led(url.expose(), RESPONSE_URL));
        self.tokenless(request, New::Object(members).compact())
    }

    /// The request that sends `body`, message `index` of the answer to
    /// the command `event`, to the Matrix room at the URL `room`, under a
    /// transaction id drawn from the two.
    pub(super) fn matrix_answer(
        &self,
        room: &str,
        event: &str,
        index: usize,
        body: String,
    ) -> Request {
        let place_of = u64::try_from(index).unwrap_or(u64::MAX);
        let txn = Parts::new(Framing::BigEndian, ANSWER_TXN)
            .part(event)
            .part(place_of.to_be_bytes())
            .digest()
            .half_hex();
        self.matrix_sent(room, &txn, body)
    }

    /// The request that sends `body` to the Matrix room at the URL `room`
    /// under the transaction id `txn`, a segment of a path as it is
    /// written there.
    pub(super) fn matrix_sent(&self, room: &str, txn: &str, body: String) -> Request {
        let url = format!("{room}/send/{MATRIX_MESSAGE}/{txn}");
        let request = Request::new(Method::Put, SecretText::plain(url)).repeatable();
        self.sent(request, Some(body))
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

/// What an answer to Slack says, seen as `seen` says: `sections`, the first
/// of them as its `text`, and, where there is more than one or `buttons`
/// under them, each as a section block, which Slack shows in place of the
/// text, the text then being what a notification shows. A section of no
/// text, which Slack refuses, is none.
pub(super) fn slack_said<'a>(
    sections: &[&'a str],
    buttons: &'a [Button],
    seen: Seen,
) -> Vec<(&'static str, New<'a>)> {
    let shown = match seen {
        Seen::Asker => "ephemeral",
        Seen::Everyone => "in_channel",
    };
    let text = sections.first().copied().unwrap_or_default();
    let mut members = vec![
        ("response_type", New::String(shown)),
        ("text", New::String(text)),
    ];
    if sections.len() > 1 || !buttons.is_empty() {
        let blocks = sections
            .iter()
            .copied()
            .filter(|text| !text.is_empty())
            .map(section)
            .chain(button::slack(buttons))
            .collect();
        members.push(("blocks", New::Array(blocks)));
    }
    members
}

/// What a message of an answer carries beside its text: the buttons, on
/// the last, and on each Matrix message the member that names its action,
/// and the action's id.
pub(super) struct Carried<'a> {
    pub(super) buttons: &'a [Button],
    pub(super) pressed: Option<(&'a str, &'a str)>,
}

/// The buttons of a Matrix answer: the id of its one action, where it has
/// one, and its links, each a line of Markdown of its own.
///
/// # Errors
///
/// [`Kind::TooManyButtons`] where there are more than [`MOST_BUTTONS`], or
/// more than one action; [`Kind::Unsupported`] where the action carries a
/// value or asks to be confirmed.
pub(super) fn matrix_buttons(buttons: &[Button]) -> Result<(Option<&str>, String), Error> {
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
    if actions
        .iter()
        .any(|action| action.carries().is_some() || action.confirms().is_some())
    {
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

/// A Matrix answer, its body and the HTML beside it, as a notice in reply
/// to the command `event`, in the thread `thread` names where it was given
/// in one, mentioning no one.
/// One given outside a thread and seen as `seen` says by the asker alone
/// opens a thread under it, replying to it as a client that shows no
/// threads falls back to
/// (<https://spec.matrix.org/latest/client-server-api/#fallback-for-unthreaded-clients>).
pub(super) fn matrix(
    (body, html): (&str, Option<&str>),
    event: &str,
    thread: Option<&str>,
    seen: Seen,
    pressed: Option<(&str, &str)>,
) -> String {
    let thread = match (thread, seen) {
        (Some(root), _) => Some((root, false)),
        (None, Seen::Asker) => Some((event, true)),
        (None, Seen::Everyone) => None,
    };
    matrix_notice(body, html, matrix_reply(event, thread), pressed)
}

/// A Teams answer, `text`, as a message in reply to the activity
/// `activity` that carries one Adaptive Card of it, and `buttons` as its
/// actions.
pub(super) fn teams(text: &str, activity: &str, buttons: &[Button]) -> String {
    let (actions, version) = button::teams(buttons, CARD_VERSION);
    let card = card(vec![block(text)], actions, Vec::new(), version);
    New::Object(vec![
        ("type", New::String("message")),
        ("attachments", New::Array(vec![card])),
        ("replyToId", New::String(activity)),
    ])
    .compact()
}
