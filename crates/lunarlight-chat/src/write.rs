//! The body of each vendor's message, written as compact JSON.
//!
//! The members of an object are written in the order they are given, and a
//! string is escaped as `JSON.stringify` escapes it, so a message is the
//! same bytes in every build, which its measure and the shared vectors
//! need.

use lunarlight_json::New;
use lunarlight_markdown::chat::{Measure, Message};

use crate::mention::Whom;

use crate::answer::MOST_ID_BYTES;
use crate::target::{Target, Way};
use crate::thread::{Head, Text};
use crate::vendor::Vendor;

/// The content type of an Adaptive Card attachment.
const CARD: &str = "application/vnd.microsoft.card.adaptive";
/// The schema an Adaptive Card names.
const CARD_SCHEMA: &str = "http://adaptivecards.io/schemas/adaptive-card.json";
/// The Adaptive Card version a card names: the lowest that holds a
/// `TextBlock` with `size`, `weight` and `wrap`, none of them newer than
/// 1.0 (<https://adaptivecards.io/explorer/TextBlock.html>).
const CARD_VERSION: &str = "1.0";
/// The format of a Matrix message's HTML.
const MATRIX_HTML: &str = "org.matrix.custom.html";
/// The relation of a Matrix message in a thread to the message it started
/// under (<https://spec.matrix.org/latest/client-server-api/#threading>).
const MATRIX_THREAD: &str = "m.thread";
/// How many hexadecimal digits a message's key is.
const KEY_DIGITS: usize = 32;
/// How many characters of a message's key a Discord nonce takes.
const NONCE: usize = crate::vendor::MOST_DISCORD_NONCE_CHARS;
/// The content type Gotify shows a notice's message as Markdown by.
const MARKDOWN: &str = "text/markdown";
/// What a message's text is parted from the title and the link by, where
/// they share one text.
const BREAK: &str = "\n\n";

/// What a message names beside its own words: the first message of its
/// thread and the one straight before it, where it is a reply, and the key
/// it is sent under.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Ids {
    /// The id of the thread's first message.
    pub(crate) root: Option<String>,
    /// The id of the message straight before it.
    pub(crate) before: Option<String>,
    /// The key it is sent under.
    pub(crate) key: Option<String>,
}

impl Ids {
    /// The longest ids a vendor gives and the key, for a message measured
    /// before it is sent: no request written with its own ids is longer.
    pub(crate) fn longest(target: &Target, first: bool) -> Self {
        let id = || "x".repeat(MOST_ID_BYTES);
        let threads = !first && !target.is_webhook();
        Self {
            root: threads.then(id),
            before: threads.then(id),
            key: Some("0".repeat(KEY_DIGITS)),
        }
    }
}

/// The body of `part` of a thread headed by `head`, the first message of it
/// where `first`, for `target`, naming the messages and the key `ids` holds.
pub(crate) fn body(target: &Target, head: &Head, part: &Text, first: bool, ids: &Ids) -> String {
    let text = part.body();
    let html = part.html().unwrap_or_default();
    let title = head.title.body();
    let link = head.link.as_ref().map(|(_, written)| written);
    let place = match &target.way {
        Way::Api { place, .. } => Some(place.as_str()),
        Way::Webhook { .. } | Way::Server { .. } | Way::Topic { .. } => None,
    };
    match target.vendor {
        Vendor::Slack => {
            let fallback = joined(first, title, text, link.map(Message::body), BREAK);
            let fallback = with_mentions(fallback, head, first, BREAK);
            slack(head, text, link, place, ids, &fallback, first)
        }
        Vendor::Discord => discord(head, text, place.is_some(), ids, first),
        Vendor::Teams => teams(head, text, link, first),
        Vendor::Matrix => {
            let body = joined(first, title, text, link.map(Message::body), BREAK);
            let body = with_mentions(body, head, first, BREAK);
            let heading = format!(
                "<h4>{}</h4>",
                head.title.html().unwrap_or_default().trim_end()
            );
            let formatted = joined(
                first,
                &heading,
                html.trim_end(),
                link.and_then(Message::html).map(str::trim_end),
                "\n",
            );
            let pills: Vec<String> = head.mentions.iter().map(crate::Mention::pill).collect();
            let formatted = if first && !pills.is_empty() {
                format!("{formatted}\n<p>{}</p>", pills.join(" "))
            } else {
                formatted
            };
            matrix(head, &body, &formatted, first, ids)
        }
        Vendor::Mastodon => {
            let status = joined(
                first,
                title,
                text,
                head.link.as_ref().map(|(url, _)| url.as_str()),
                BREAK,
            );
            mastodon(target, &status, ids)
        }
        Vendor::Ntfy => ntfy(target, head, &notice(head, part, first), first),
        Vendor::Gotify => gotify(target, head, &notice(head, part, first), first),
    }
}

/// The message of an ntfy or a Gotify notice of `part`, the first of its
/// thread where `first`: its text, and the link after it in the first; the
/// title, where that leaves nothing, since a notice of no message is
/// refused by Gotify and said as `triggered` by ntfy.
pub(crate) fn notice(head: &Head, part: &Text, first: bool) -> String {
    let link = head.link.as_ref().map(|(_, written)| written.body());
    let message = joined(first, "", part.body(), link, BREAK);
    if message.is_empty() {
        head.title.body().to_owned()
    } else {
        message
    }
}

/// The mentions of a thread headed by `head`, each as its vendor's text
/// writes it, parted by spaces; nothing where it mentions no one.
pub(crate) fn mentioned(head: &Head) -> String {
    head.mentions
        .iter()
        .map(|mention| mention.written(head.vendor))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with the mentions of the thread headed by `head` after it,
/// parted by `between`, where it is the first message and mentions anyone.
/// The first message opens with its title, which is never empty, so there
/// is text to part them from.
fn with_mentions(text: String, head: &Head, first: bool, between: &str) -> String {
    let mentioned = mentioned(head);
    if first && !mentioned.is_empty() {
        format!("{text}{between}{mentioned}")
    } else {
        text
    }
}

/// The ids of the mentions of `head` that name `whom`.
fn ids_of(head: &Head, whom: Whom) -> Vec<&str> {
    head.mentions
        .iter()
        .filter(|mention| mention.whom() == whom)
        .map(crate::Mention::id)
        .collect()
}

/// The title, the text and the link of a first message, each that is not
/// empty, parted by `between`; the text alone for a later one.
fn joined(first: bool, title: &str, text: &str, link: Option<&str>, between: &str) -> String {
    if !first {
        return text.to_owned();
    }
    [Some(title), Some(text), link]
        .into_iter()
        .flatten()
        .filter(|piece| !piece.is_empty())
        .collect::<Vec<_>>()
        .join(between)
}

/// A Slack section of `mrkdwn` text.
fn section(text: &str) -> New<'_> {
    New::Object(vec![
        ("type", New::String("section")),
        (
            "text",
            New::Object(vec![
                ("type", New::String("mrkdwn")),
                ("text", New::String(text)),
            ]),
        ),
    ])
}

/// A Slack message: a header of the title, a section of the text, one of
/// the link and one of the mentions for the first, a section of the text
/// for a later one, and the
/// text the notification shows beside them. The links it holds are not
/// unfurled, so that it shows nothing it does not say
/// (<https://docs.slack.dev/reference/methods/chat.postMessage/>).
fn slack(
    head: &Head,
    text: &str,
    link: Option<&Message>,
    channel: Option<&str>,
    ids: &Ids,
    fallback: &str,
    first: bool,
) -> String {
    let mut blocks = Vec::new();
    if first {
        blocks.push(New::Object(vec![
            ("type", New::String("header")),
            (
                "text",
                New::Object(vec![
                    ("type", New::String("plain_text")),
                    ("text", New::String(&head.plain)),
                    ("emoji", New::Bool(true)),
                ]),
            ),
        ]));
    }
    if !text.is_empty() {
        blocks.push(section(text));
    }
    if first && let Some(link) = link {
        blocks.push(section(link.body()));
    }
    let mentioned = mentioned(head);
    if first && !mentioned.is_empty() {
        blocks.push(section(&mentioned));
    }
    let mut members = Vec::new();
    if let Some(channel) = channel {
        members.push(("channel", New::String(channel)));
        if let Some(root) = &ids.root {
            members.push(("thread_ts", New::String(root)));
        }
    }
    members.extend([
        ("text", New::String(fallback)),
        ("blocks", New::Array(blocks)),
        ("unfurl_links", New::Bool(false)),
        ("unfurl_media", New::Bool(false)),
    ]);
    New::Object(members).compact()
}

/// A Discord message: an embed of the title, the text, the link, the colour
/// and the time for the first, with the post's mentions as its content,
/// the text as content for a later one. Each may ping the users and the
/// roles the first mentions and no one else, whatever its text holds
/// (<https://discord.com/developers/docs/resources/message#allowed-mentions-object>).
/// A bot's message carries a nonce, so that one sent twice is taken once.
fn discord(head: &Head, text: &str, bot: bool, ids: &Ids, first: bool) -> String {
    let color = head.color.map(|color| color.to_string());
    let time = head.time.map(|at| at.to_string());
    let mentioned = mentioned(head);
    let mut members = Vec::new();
    if first && !mentioned.is_empty() {
        members.push(("content", New::String(&mentioned)));
    }
    if first {
        let mut embed = vec![("title", New::String(&head.plain))];
        if !text.is_empty() {
            embed.push(("description", New::String(text)));
        }
        if let Some(color) = &color {
            embed.push(("color", New::Number(color)));
        }
        if let Some(time) = &time {
            embed.push(("timestamp", New::String(time)));
        }
        if let Some((url, _)) = &head.link {
            embed.push(("url", New::String(url)));
        }
        members.push(("embeds", New::Array(vec![New::Object(embed)])));
    } else {
        members.push(("content", New::String(text)));
    }
    let mut allowed = vec![("parse", New::Array(Vec::new()))];
    let (users, roles) = (ids_of(head, Whom::User), ids_of(head, Whom::Role));
    if first && !users.is_empty() {
        allowed.push(("users", New::strings(&users)));
    }
    if first && !roles.is_empty() {
        allowed.push(("roles", New::strings(&roles)));
    }
    members.push(("allowed_mentions", New::Object(allowed)));
    let nonce = ids
        .key
        .as_deref()
        .filter(|_| bot)
        .map(|key| key.get(..NONCE).unwrap_or(key));
    if let Some(nonce) = nonce {
        members.push(("nonce", New::String(nonce)));
        members.push(("enforce_nonce", New::Bool(true)));
    }
    New::Object(members).compact()
}

/// A text block of an Adaptive Card that wraps.
fn block(text: &str) -> New<'_> {
    New::Object(vec![
        ("type", New::String("TextBlock")),
        ("text", New::String(text)),
        ("wrap", New::Bool(true)),
    ])
}

/// A Teams message: one Adaptive Card of the title, large and bold, the
/// text, the link and the mentions for the first, of the text for a later
/// one, in the message activity a Workflows webhook takes. A mention is
/// `<at>` and its name in the card's text, and an entity naming whom it
/// pings (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format#mention-support-within-adaptive-cards>).
fn teams(head: &Head, text: &str, link: Option<&Message>, first: bool) -> String {
    let mut body = Vec::new();
    if first {
        body.push(New::Object(vec![
            ("type", New::String("TextBlock")),
            ("text", New::String(head.title.body())),
            ("size", New::String("Large")),
            ("weight", New::String("Bolder")),
            ("wrap", New::Bool(true)),
        ]));
    }
    if !text.is_empty() {
        body.push(block(text));
    }
    if first && let Some(link) = link {
        body.push(block(link.body()));
    }
    let mentioned = mentioned(head);
    let written: Vec<String> = head
        .mentions
        .iter()
        .map(|mention| mention.written(Vendor::Teams))
        .collect();
    let entities: Vec<New<'_>> = head
        .mentions
        .iter()
        .zip(&written)
        .map(|(mention, text)| {
            New::Object(vec![
                ("type", New::String("mention")),
                ("text", New::String(text)),
                (
                    "mentioned",
                    New::Object(vec![
                        ("id", New::String(mention.id())),
                        ("name", New::String(mention.shown())),
                    ]),
                ),
            ])
        })
        .collect();
    let mentions = first && !entities.is_empty();
    if mentions {
        body.push(block(&mentioned));
    }
    let mut card = vec![
        ("$schema", New::String(CARD_SCHEMA)),
        ("type", New::String("AdaptiveCard")),
        ("version", New::String(CARD_VERSION)),
        ("body", New::Array(body)),
    ];
    if mentions {
        card.push((
            "msteams",
            New::Object(vec![("entities", New::Array(entities))]),
        ));
    }
    let card = New::Object(card);
    New::Object(vec![
        ("type", New::String("message")),
        (
            "attachments",
            New::Array(vec![New::Object(vec![
                ("contentType", New::String(CARD)),
                ("contentUrl", New::Null),
                ("content", card),
            ])]),
        ),
    ])
    .compact()
}

/// A Matrix message: its plain body and its HTML, mentioning the users the
/// first names, as pills and in its `m.mentions`, and no one else
/// (<https://spec.matrix.org/latest/client-server-api/#user-and-room-mentions>),
/// and for a later one its place in the thread the first opened, a reply
/// to the one before it for a client that shows no threads.
fn matrix(head: &Head, body: &str, formatted: &str, first: bool, ids: &Ids) -> String {
    let users = ids_of(head, Whom::User);
    let mentions = if first && !users.is_empty() {
        New::Object(vec![("user_ids", New::strings(&users))])
    } else {
        New::Object(Vec::new())
    };
    let mut members = vec![
        ("msgtype", New::String("m.text")),
        ("body", New::String(body)),
        ("format", New::String(MATRIX_HTML)),
        ("formatted_body", New::String(formatted)),
        ("m.mentions", mentions),
    ];
    if let (Some(root), Some(before)) = (&ids.root, &ids.before) {
        members.push((
            "m.relates_to",
            New::Object(vec![
                ("rel_type", New::String(MATRIX_THREAD)),
                ("event_id", New::String(root)),
                ("is_falling_back", New::Bool(true)),
                (
                    "m.in_reply_to",
                    New::Object(vec![("event_id", New::String(before))]),
                ),
            ]),
        ));
    }
    New::Object(members).compact()
}

/// A Mastodon status: its text, its language and its warning where they
/// are named, who sees it, and for a later one the status it replies to.
fn mastodon(target: &Target, status: &str, ids: &Ids) -> String {
    let statuses = &target.statuses;
    let mut members = vec![("status", New::String(status))];
    if let Some(language) = statuses.language_code() {
        members.push(("language", New::String(language)));
    }
    if let Some(warning) = statuses.content_warning() {
        members.push(("spoiler_text", New::String(warning)));
    }
    members.push(("visibility", New::String(statuses.seen_by().name())));
    if let Some(before) = &ids.before {
        members.push(("in_reply_to_id", New::String(before)));
    }
    New::Object(members).compact()
}

/// An ntfy notice: the topic, the title and the link it opens for the
/// first, its message and its priority
/// (<https://docs.ntfy.sh/publish/#publish-as-json>).
fn ntfy(target: &Target, head: &Head, message: &str, first: bool) -> String {
    let priority = target.priority.map(|level| level.to_string());
    let mut members = Vec::new();
    if let Way::Topic { topic, .. } = &target.way {
        members.push(("topic", New::String(topic.expose())));
    }
    if first {
        members.push(("title", New::String(&head.plain)));
    }
    members.push(("message", New::String(message)));
    if let (true, Some((url, _))) = (first, &head.link) {
        members.push(("click", New::String(url)));
    }
    if let Some(priority) = &priority {
        members.push(("priority", New::Number(priority)));
    }
    New::Object(members).compact()
}

/// A Gotify notice: its title for the first, its message in Markdown, its
/// priority, and the extras that say it is Markdown and, for the first,
/// the link it opens (<https://gotify.net/docs/msgextras>).
fn gotify(target: &Target, head: &Head, message: &str, first: bool) -> String {
    let priority = target.priority.map(|level| level.to_string());
    let mut members = Vec::new();
    if first {
        members.push(("title", New::String(&head.plain)));
    }
    members.push(("message", New::String(message)));
    if let Some(priority) = &priority {
        members.push(("priority", New::Number(priority)));
    }
    let mut extras = vec![(
        "client::display",
        New::Object(vec![("contentType", New::String(MARKDOWN))]),
    )];
    if let (true, Some((url, _))) = (first, &head.link) {
        extras.push((
            "client::notification",
            New::Object(vec![(
                "click",
                New::Object(vec![("url", New::String(url))]),
            )]),
        ));
    }
    members.push(("extras", New::Object(extras)));
    New::Object(members).compact()
}

/// A Mastodon status of `part`, the first of its thread where `first`, as
/// Mastodon counts it, at least: the graphemes of its warning and of its
/// text, with [`Statuses::url_length`](crate::Statuses::url_length) more
/// for each web address in its text, and the post's own link as the more
/// of its own length and the length an address counts as.
///
/// Mastodon counts a web address as that length however long it is, so a
/// short one counts more than it has, and it reads an address up to where
/// its rules end one, which a text can put anywhere. A count with the
/// whole length more for each is never less than Mastodon's. The post's
/// link stands between blank lines and is one address, which Mastodon
/// counts as the length, or, where it does not read it as one, as its own.
pub(crate) fn counted(target: &Target, head: &Head, part: &Text, first: bool) -> usize {
    let statuses = &target.statuses;
    let url = statuses.url_length();
    let text = joined(first, head.title.body(), part.body(), None, BREAK);
    let addresses = ["http://", "https://"]
        .iter()
        .map(|scheme| text.to_ascii_lowercase().matches(scheme).count())
        .fold(0_usize, usize::saturating_add);
    let link = head.link.as_ref().filter(|_| first).map_or(0, |(link, _)| {
        Measure::Graphemes
            .count(BREAK)
            .saturating_add(Measure::Graphemes.count(link).max(url))
    });
    statuses
        .content_warning()
        .map_or(0, |warning| Measure::Graphemes.count(warning))
        .saturating_add(Measure::Graphemes.count(&text))
        .saturating_add(addresses.saturating_mul(url))
        .saturating_add(link)
}

#[cfg(test)]
mod tests;
