//! The body of each vendor's message, written as compact JSON.
//!
//! The members of an object are written in the order they are given, and a
//! string is escaped as `JSON.stringify` escapes it, so a message is the
//! same bytes in every build, which its measure and the shared vectors
//! need.

use lunarlight_json::New;
use lunarlight_lines::{Measure, graphemes_within};
use lunarlight_markdown::chat::Message;

use crate::button::{self, Button};
use crate::mention::{Mention, Whom};

use crate::answer::MOST_ID_BYTES;
use crate::target::{ArchiveAfter, Target, Way};
use crate::thread::{Head, Text};
use crate::vendor::Vendor;

/// The content type of an Adaptive Card attachment.
pub(crate) const CARD: &str = "application/vnd.microsoft.card.adaptive";
/// The schema an Adaptive Card names.
const CARD_SCHEMA: &str = "http://adaptivecards.io/schemas/adaptive-card.json";
/// The Adaptive Card version a card names: the lowest that holds a
/// `TextBlock` with `size`, `weight` and `wrap`, none of them newer than
/// 1.0 (<https://adaptivecards.io/explorer/TextBlock.html>).
pub(crate) const CARD_VERSION: &str = "1.0";
/// The format of a Matrix message's HTML.
pub(crate) const MATRIX_HTML: &str = "org.matrix.custom.html";
/// The relation of a Matrix message in a thread to the message it started
/// under (<https://spec.matrix.org/latest/client-server-api/#threading>).
pub(crate) const MATRIX_THREAD: &str = "m.thread";
/// The kind of Matrix message a note or an answer is: a notice, which no
/// bot answers, so that two bots never answer each other
/// (<https://spec.matrix.org/latest/client-server-api/#mnotice>).
const MATRIX_NOTICE: &str = "m.notice";
/// How many hexadecimal digits a message's key is.
const KEY_DIGITS: usize = 32;
/// How many characters of a message's key a Discord nonce takes.
const NONCE: usize = crate::vendor::MOST_DISCORD_NONCE_CHARS;
/// The content type Gotify shows a notice's message as Markdown by.
const MARKDOWN: &str = "text/markdown";
/// The content type of one that is plain text.
const PLAIN: &str = "text/plain";
/// What a message's text is parted from the title and the link by, where
/// they share one text.
pub(crate) const BREAK: &str = "\n\n";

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

/// What a body is written for: a message posted, naming the messages and
/// the key its ids hold, or the edit of the message whose id it holds.
#[derive(Debug, Clone, Copy)]
enum Writing<'a> {
    /// A message posted.
    Post(&'a Ids),
    /// The edit of a message posted.
    Edit(&'a str),
}

impl Writing<'_> {
    /// The ids a message names; none for an edit, which replaces what a
    /// message says and keeps where it is.
    fn ids(&self) -> &Ids {
        static NONE: Ids = Ids {
            root: None,
            before: None,
            key: None,
        };
        match self {
            Self::Post(ids) => ids,
            Self::Edit(_) => &NONE,
        }
    }
}

/// The body of `part` of a thread headed by `head`, the first message of it
/// where `first`, for `target`, naming the messages and the key `ids` holds.
pub(crate) fn body(target: &Target, head: &Head, part: &Text, first: bool, ids: &Ids) -> String {
    written(target, head, part, first, Writing::Post(ids))
}

/// The body that makes the message whose id is `id` say `part` of a thread
/// headed by `head`, the first message of it where `first`, for `target`.
pub(crate) fn edit_body(
    target: &Target,
    head: &Head,
    part: &Text,
    first: bool,
    id: &str,
) -> String {
    written(target, head, part, first, Writing::Edit(id))
}

/// The body of `part` of a thread headed by `head`, the first message of it
/// where `first`, for `target`, as `writing` says.
fn written(target: &Target, head: &Head, part: &Text, first: bool, writing: Writing<'_>) -> String {
    let text = part.body();
    let html = part.html().unwrap_or_default();
    let title = head.title.body();
    let link = head.link.as_ref().map(|(_, written)| written);
    let place = match &target.way {
        Way::Api { place, .. } => Some(place.as_str()),
        Way::Unplaced { .. } | Way::Webhook { .. } | Way::Server { .. } | Way::Topic { .. } => None,
    };
    match target.vendor {
        Vendor::Slack => {
            let fallback = joined(first, title, text, link.map(Message::body), BREAK);
            let fallback = with_mentions(&fallback, head.vendor, part, BREAK);
            let fallback = parted(&[&fallback, footer(head, first)], BREAK);
            let event = target.marking.replace('.', "_");
            let marker = head
                .marker
                .as_deref()
                .filter(|_| first)
                .map(|marker| (event.as_str(), marker, head.route.as_deref()));
            slack(
                head,
                (text, link, part.mentions()),
                place.map(|channel| (channel, target.team.as_deref())),
                writing,
                (&fallback, marker),
                first,
            )
        }
        Vendor::Discord => discord(target, head, part, writing, first),
        Vendor::Teams => teams(head, part, link, first),
        Vendor::Matrix => {
            let body = joined(first, title, text, link.map(Message::body), BREAK);
            let body = with_mentions(&body, head.vendor, part, BREAK);
            let body = parted(&[&body, footer(head, first)], BREAK);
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
            let pills: Vec<String> = part.mentions().iter().map(Mention::pill).collect();
            let formatted = if pills.is_empty() {
                formatted
            } else {
                parted(&[&formatted, &format!("<p>{}</p>", pills.join(" "))], "\n")
            };
            let ending = head
                .footer
                .as_ref()
                .filter(|_| first)
                .and_then(Message::html)
                .map(str::trim_end)
                .unwrap_or_default();
            let formatted = parted(&[&formatted, ending], "\n");
            let member = format!("{}.marker", target.marking);
            let routed = format!("{}.route", target.marking);
            let marked: Vec<(&str, &str)> = [
                head.marker
                    .as_deref()
                    .map(|marker| (member.as_str(), marker)),
                head.route.as_deref().map(|route| (routed.as_str(), route)),
            ]
            .into_iter()
            .flatten()
            .filter(|_| first)
            .collect();
            match writing {
                Writing::Post(ids) => matrix(part, (&body, &formatted), &marked, ids),
                Writing::Edit(id) => {
                    let most = target
                        .limits
                        .most_message()
                        .or_else(|| target.most_message())
                        .unwrap_or(usize::MAX);
                    matrix_edit(part, (&body, &formatted), &marked, id, most)
                }
            }
        }
        Vendor::Mastodon => {
            let status = joined(first, title, text, None, BREAK);
            let status = parted(&[&status, footer(head, first)], BREAK);
            // The link stands last, after all a caller wrote, as the last link
            // is the one a status is known by.
            let link = head
                .link
                .as_ref()
                .filter(|_| first)
                .map_or("", |(url, _)| url.as_str());
            let status = parted(&[&target.unclaimed(&status), link], BREAK);
            mastodon(target, &status, writing)
        }
        Vendor::Ntfy => ntfy(target, head, &notice(head, part, first), first),
        Vendor::Gotify => gotify(target, head, &notice(head, part, first), first),
        Vendor::Apprise => relay::apprise(target, head, &notice(head, part, first), first),
        Vendor::Webhook => relay::webhook(head, part, first),
    }
}

/// The message of an ntfy, a Gotify or an Apprise notice of `part`, the first of its
/// thread where `first`: its text, and the link and the footer after it in
/// the first; the title, where that leaves nothing, since a notice of no
/// message is refused by Gotify and said as `triggered` by ntfy.
pub(crate) fn notice(head: &Head, part: &Text, first: bool) -> String {
    let link = head.link.as_ref().map(|(_, written)| written.body());
    let message = joined(first, "", part.body(), link, BREAK);
    let message = parted(&[&message, footer(head, first)], BREAK);
    if message.is_empty() {
        head.title.body().to_owned()
    } else {
        message
    }
}

/// `mentions`, each as `vendor`'s text writes it, parted by spaces;
/// nothing where they are none.
pub(crate) fn mentioned(vendor: Vendor, mentions: &[Mention]) -> String {
    mentions
        .iter()
        .map(|mention| mention.written(vendor))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with the mentions `part` pings after it, parted by `between`
/// where both are written.
fn with_mentions(text: &str, vendor: Vendor, part: &Text, between: &str) -> String {
    parted(&[text, &mentioned(vendor, part.mentions())], between)
}

/// What the first message of a thread headed by `head` ends with, where
/// `first` and the post has a footer, in the vendor's markup; nothing
/// otherwise.
pub(crate) fn footer(head: &Head, first: bool) -> &str {
    head.footer
        .as_ref()
        .filter(|_| first)
        .map_or("", Message::body)
}

/// Each of `pieces` that is not empty, parted by `between`.
pub(crate) fn parted(pieces: &[&str], between: &str) -> String {
    pieces
        .iter()
        .filter(|piece| !piece.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(between)
}

/// The ids of `mentions` that name `whom`.
fn ids_of(mentions: &[Mention], whom: Whom) -> Vec<&str> {
    mentions
        .iter()
        .filter(|mention| mention.whom() == whom)
        .map(Mention::id)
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

/// A Slack section of `mrkdwn` text, `verbatim`, so that Slack reads the
/// markup and the mentions written into it and turns no plain `@here` or
/// `#general` of the text into a mention. It links no bare address either,
/// which the profile writes as a link itself
/// (<https://docs.slack.dev/reference/block-kit/composition-objects/text-object>).
pub(crate) fn section(text: &str) -> New<'_> {
    New::Object(vec![
        ("type", New::String("section")),
        (
            "text",
            New::Object(vec![
                ("type", New::String("mrkdwn")),
                ("text", New::String(text)),
                ("verbatim", New::Bool(true)),
            ]),
        ),
    ])
}

/// What a Slack message's metadata holds: the event it is typed by, the
/// post's marker, and its route where it has one.
type Metadata<'a> = (&'a str, &'a str, Option<&'a str>);

/// A Slack message: a header of the title, a section of the text, one of
/// the link, and after the mentions one of the footer and an `actions`
/// block of the buttons for the first, a section of the text for a later
/// one, one of the mentions where it pings anyone, and the text the
/// notification shows beside them. The links it holds are not unfurled, so
/// that it shows nothing it does not say
/// (<https://docs.slack.dev/reference/methods/chat.postMessage/>).
///
/// A message of an app installed across an organization names the
/// workspace it is posted in as `team_id`, after its channel.
///
/// Its edit names the message by its channel and its `ts`, and says what
/// the message says now; the unfurling stays as the message was posted
/// (<https://docs.slack.dev/reference/methods/chat.update/>).
///
/// A first message that carries the post's marker holds it in its
/// metadata, with its route where it has one, typed by the event the
/// marker's pair names, which `conversations.history` gives back
/// (<https://docs.slack.dev/messaging/message-metadata/>).
fn slack(
    head: &Head,
    (text, link, mentions): (&str, Option<&Message>, &[Mention]),
    channel: Option<(&str, Option<&str>)>,
    writing: Writing<'_>,
    (fallback, marker): (&str, Option<Metadata<'_>>),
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
    let mentioned = mentioned(head.vendor, mentions);
    if !mentioned.is_empty() {
        blocks.push(section(&mentioned));
    }
    let ending = footer(head, first);
    if !ending.is_empty() {
        blocks.push(section(ending));
    }
    if let Some(actions) = button::slack(&head.buttons).filter(|_| first) {
        blocks.push(actions);
    }
    let mut members = Vec::new();
    if let Some((channel, team)) = channel {
        members.push(("channel", New::String(channel)));
        if let Some(team) = team {
            members.push(("team_id", New::String(team)));
        }
        match writing {
            Writing::Post(Ids {
                root: Some(root), ..
            }) => members.push(("thread_ts", New::String(root))),
            Writing::Edit(ts) => members.push(("ts", New::String(ts))),
            Writing::Post(_) => {}
        }
    }
    members.extend([
        ("text", New::String(fallback)),
        ("blocks", New::Array(blocks)),
    ]);
    if let Some((event, marker, route)) = marker {
        let mut payload = vec![("marker", New::String(marker))];
        if let Some(route) = route {
            payload.push(("route", New::String(route)));
        }
        members.push((
            "metadata",
            New::Object(vec![
                ("event_type", New::String(event)),
                ("event_payload", New::Object(payload)),
            ]),
        ));
    }
    if let Writing::Post(_) = writing {
        members.extend([
            ("unfurl_links", New::Bool(false)),
            ("unfurl_media", New::Bool(false)),
        ]);
    }
    New::Object(members).compact()
}

/// A Discord message: an embed of the title, the text, the link, the colour
/// and the time for the first, with its mentions and the post's footer
/// as its content and the post's buttons as its `components`, the text and
/// its mentions as content for a later one. Each may ping the users and the
/// roles it mentions itself and no one else, whatever its text holds
/// (<https://discord.com/developers/docs/resources/message#allowed-mentions-object>).
/// A bot's message carries a nonce, so that one sent twice is taken once.
///
/// The first message of a post to a forum opens its thread. A webhook's
/// names the thread as `thread_name`
/// (<https://discord.com/developers/docs/resources/webhook#execute-webhook>);
/// a bot's is the message of the thread it starts, beside the thread's name
/// and how long it is left before it is archived, and carries no nonce,
/// which a thread's first message does not take
/// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>).
///
/// An edit carries no nonce, and the first message's content even where it
/// mentions no one, since what an edit leaves out Discord keeps
/// (<https://discord.com/developers/docs/resources/message#edit-message>).
fn discord(target: &Target, head: &Head, part: &Text, writing: Writing<'_>, first: bool) -> String {
    let bot = matches!(target.way, Way::Api { .. });
    let text = part.body();
    let color = head.color;
    let time = head.time.map(|at| at.to_string());
    let mentions = part.mentions();
    let mentioned = mentioned(Vendor::Discord, mentions);
    let content = parted(&[&target.unclaimed(text), &mentioned], BREAK);
    let leading = parted(&[&mentioned, &target.unclaimed(footer(head, first))], BREAK);
    let edit = matches!(writing, Writing::Edit(_));
    let mut members = Vec::new();
    if first && (edit || !leading.is_empty()) {
        members.push(("content", New::String(&leading)));
    }
    if first {
        let mut embed = vec![("title", New::String(&head.plain))];
        if !text.is_empty() {
            embed.push(("description", New::String(text)));
        }
        if let Some(color) = color {
            embed.push(("color", New::from(color)));
        }
        if let Some(time) = &time {
            embed.push(("timestamp", New::String(time)));
        }
        if let Some((url, _)) = &head.link {
            embed.push(("url", New::String(url)));
        }
        members.push(("embeds", New::Array(vec![New::Object(embed)])));
    } else {
        members.push(("content", New::String(&content)));
    }
    let mut allowed = vec![("parse", New::Array(Vec::new()))];
    let (users, roles) = (ids_of(mentions, Whom::User), ids_of(mentions, Whom::Role));
    if !users.is_empty() {
        allowed.push(("users", New::strings(&users)));
    }
    if !roles.is_empty() {
        allowed.push(("roles", New::strings(&roles)));
    }
    members.push(("allowed_mentions", New::Object(allowed)));
    let opening = head.thread.as_deref().filter(|_| first && !edit);
    if let (Some(name), false) = (opening, bot) {
        members.push(("thread_name", New::String(name)));
    }
    if let Some(rows) = button::discord(&head.buttons).filter(|_| first) {
        members.push(("components", rows));
    }
    if let (Some(name), true) = (opening, bot) {
        let message = New::Object(members).compact();
        let minutes = target.archive.map(ArchiveAfter::minutes);
        let mut thread = vec![("name", New::String(name))];
        if let Some(minutes) = minutes {
            thread.push(("auto_archive_duration", New::from(minutes)));
        }
        thread.push(("message", New::Raw(&message)));
        return New::Object(thread).compact();
    }
    let nonce = writing
        .ids()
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
pub(crate) fn block(text: &str) -> New<'_> {
    New::Object(vec![
        ("type", New::String("TextBlock")),
        ("text", New::String(text)),
        ("wrap", New::Bool(true)),
    ])
}

/// A Teams message: one Adaptive Card of the title, large and bold, the
/// text and the link, with the buttons as its actions, for the first, of
/// the text for a later one, and the mentions where it pings anyone, the
/// first's footer last, in the message activity a Workflows webhook takes.
/// A mention is `<at>` and its name in the card's text, and an entity
/// naming whom it pings (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format#mention-support-within-adaptive-cards>).
fn teams(head: &Head, part: &Text, link: Option<&Message>, first: bool) -> String {
    let text = part.body();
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
    let mentioned = mentioned(Vendor::Teams, part.mentions());
    let written: Vec<String> = part
        .mentions()
        .iter()
        .map(|mention| mention.written(Vendor::Teams))
        .collect();
    let entities: Vec<New<'_>> = part
        .mentions()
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
    if !entities.is_empty() {
        body.push(block(&mentioned));
    }
    let ending = footer(head, first);
    if !ending.is_empty() {
        body.push(block(ending));
    }
    let none: &[Button] = &[];
    let buttons = if first { head.buttons.as_slice() } else { none };
    let (actions, version) = button::teams(buttons, CARD_VERSION);
    New::Object(vec![
        ("type", New::String("message")),
        (
            "attachments",
            New::Array(vec![card(body, actions, entities, version)]),
        ),
    ])
    .compact()
}

/// The attachment of an Adaptive Card that names `version` and shows
/// `body`, then `actions` where it has any, pinging the people `entities`
/// mention (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-reference#adaptive-card>).
/// A message to Teams, a post's and an answer's alike, carries its words
/// as such a card, so each is written the one way here.
pub(crate) fn card<'a>(
    body: Vec<New<'a>>,
    actions: Option<New<'a>>,
    entities: Vec<New<'a>>,
    version: &'a str,
) -> New<'a> {
    New::Object(vec![
        ("contentType", New::String(CARD)),
        ("contentUrl", New::Null),
        ("content", bare_card(body, actions, entities, version)),
    ])
}

/// The Adaptive Card itself, as [`card`] attaches it, for what takes one
/// that is attached to nothing: the answer to a press.
pub(crate) fn bare_card<'a>(
    body: Vec<New<'a>>,
    actions: Option<New<'a>>,
    entities: Vec<New<'a>>,
    version: &'a str,
) -> New<'a> {
    let mut card = vec![
        ("$schema", New::String(CARD_SCHEMA)),
        ("type", New::String("AdaptiveCard")),
        ("version", New::String(version)),
        ("body", New::Array(body)),
    ];
    if let Some(actions) = actions {
        card.push(("actions", actions));
    }
    if !entities.is_empty() {
        card.push((
            "msteams",
            New::Object(vec![("entities", New::Array(entities))]),
        ));
    }
    New::Object(card)
}

/// A Matrix message: its plain body and its HTML, the first's ending with
/// the post's footer, mentioning the users it names itself, as pills and
/// in its `m.mentions`, and no one else
/// (<https://spec.matrix.org/latest/client-server-api/#user-and-room-mentions>),
/// and for a later one its place in the thread the first opened, a reply
/// to the one before it for a client that shows no threads.
///
/// A first message that carries the post's marker holds it in its content,
/// as the member the marker's pair names, and its route beside it.
fn matrix(
    part: &Text,
    (body, formatted): (&str, &str),
    marked: &[(&str, &str)],
    ids: &Ids,
) -> String {
    let users = ids_of(part.mentions(), Whom::User);
    let mentions = if users.is_empty() {
        New::Object(Vec::new())
    } else {
        New::Object(vec![("user_ids", New::strings(&users))])
    };
    let mut members = vec![
        ("msgtype", New::String("m.text")),
        ("body", New::String(body)),
        ("format", New::String(MATRIX_HTML)),
        ("formatted_body", New::String(formatted)),
        ("m.mentions", mentions),
    ];
    members.extend(
        marked
            .iter()
            .map(|&(member, value)| (member, New::String(value))),
    );
    if let (Some(root), Some(before)) = (&ids.root, &ids.before) {
        members.push((
            "m.relates_to",
            matrix_reply(before, Some((root.as_str(), true))),
        ));
    }
    New::Object(members).compact()
}

/// How a Matrix message replies to the event `event`: in the thread whose
/// root `thread` names, where the reply is what a client that shows no
/// threads falls back to if the pair says so
/// (<https://spec.matrix.org/latest/client-server-api/#fallback-for-unthreaded-clients>),
/// or outside any thread, a reply alone.
pub(crate) fn matrix_reply<'a>(event: &'a str, thread: Option<(&'a str, bool)>) -> New<'a> {
    let replied = New::Object(vec![("event_id", New::String(event))]);
    match thread {
        Some((root, falling_back)) => New::Object(vec![
            ("rel_type", New::String(MATRIX_THREAD)),
            ("event_id", New::String(root)),
            ("is_falling_back", New::Bool(falling_back)),
            ("m.in_reply_to", replied),
        ]),
        None => New::Object(vec![("m.in_reply_to", replied)]),
    }
}

/// A Matrix notice of `body`, with `html` where its markup writes any,
/// related to the event it is about as `relation` says, mentioning no one,
/// and `extra`'s member after, where there is one. A note and an answer
/// are each one, so that they read alike and no bot answers either.
pub(crate) fn matrix_notice<'a>(
    body: &'a str,
    html: Option<&'a str>,
    relation: New<'a>,
    extra: Option<(&'a str, &'a str)>,
) -> String {
    let mut members = vec![
        ("msgtype", New::String(MATRIX_NOTICE)),
        ("body", New::String(body)),
    ];
    if let Some(html) = html {
        members.push(("format", New::String(MATRIX_HTML)));
        members.push(("formatted_body", New::String(html)));
    }
    members.push(("m.mentions", New::Object(Vec::new())));
    members.push(("m.relates_to", relation));
    if let Some((member, value)) = extra {
        members.push((member, New::String(value)));
    }
    New::Object(members).compact()
}

/// How Matrix names an event that replaces another
/// (<https://spec.matrix.org/latest/client-server-api/#event-replacements>).
pub(crate) const MATRIX_REPLACE: &str = "m.replace";
/// What marks an edit's fallback as an edit, for a client that shows an
/// edit as a message of its own.
const EDIT_FALLBACK: &str = "* ";

/// A Matrix edit of the event `id`: the message's new content, mentioning
/// whom it mentions, and beside it a fallback marked `* ` for a
/// client that shows no edits, which pings no one again
/// (<https://spec.matrix.org/latest/client-server-api/#mentions-and-edits>).
/// The new content holds no relation: the event keeps the thread it is in.
///
/// An edit says its text twice, so where it is more than `most` bytes, the
/// fallback is its plain text alone, shortened between graphemes and
/// ended with `…` until the edit fits.
fn matrix_edit(
    part: &Text,
    (body, formatted): (&str, &str),
    marked: &[(&str, &str)],
    id: &str,
    most: usize,
) -> String {
    let content = matrix(part, (body, formatted), marked, &Ids::default());
    let edit = |fallback: &str, formatted: Option<&str>| {
        let mut members = vec![
            ("msgtype", New::String("m.text")),
            ("body", New::String(fallback)),
        ];
        let prefixed = formatted.map(|formatted| format!("{EDIT_FALLBACK}{formatted}"));
        if let Some(prefixed) = &prefixed {
            members.push(("format", New::String(MATRIX_HTML)));
            members.push(("formatted_body", New::String(prefixed)));
        }
        members.extend([
            ("m.mentions", New::Object(Vec::new())),
            ("m.new_content", New::Raw(&content)),
            (
                "m.relates_to",
                New::Object(vec![
                    ("rel_type", New::String(MATRIX_REPLACE)),
                    ("event_id", New::String(id)),
                ]),
            ),
        ]);
        New::Object(members).compact()
    };
    let whole = edit(&format!("{EDIT_FALLBACK}{body}"), Some(formatted));
    if whole.len() <= most {
        return whole;
    }
    let bare = edit(EDIT_FALLBACK, None);
    let room = most.saturating_sub(bare.len());
    edit(
        &format!("{EDIT_FALLBACK}{}", escaped_within(body, room)),
        None,
    )
}

/// `text`, shortened between graphemes and ended with `…` where it was
/// cut, so that it is at most `most` bytes as a JSON string escapes it;
/// nothing where not even the `…` fits.
fn escaped_within(text: &str, most: usize) -> String {
    let escaped = |piece: &str| New::String(piece).compact().len().saturating_sub(2);
    if escaped(text) <= most {
        return text.to_owned();
    }
    let ending = crate::thread::ELLIPSIS;
    let Some(room) = most.checked_sub(escaped(ending)) else {
        return String::new();
    };
    format!("{}{ending}", graphemes_within(text, room, escaped))
}

/// A Mastodon status: its text, its language and its warning where they
/// are named, who sees it, and for a later one the status it replies to.
///
/// An edit says its text, its language and its warning, empty where there
/// is none so that a warning taken away is gone; who sees a status and what
/// it replies to are not edited
/// (<https://docs.joinmastodon.org/methods/statuses/#edit>).
fn mastodon(target: &Target, status: &str, writing: Writing<'_>) -> String {
    let statuses = &target.statuses;
    let edit = matches!(writing, Writing::Edit(_));
    let mut members = vec![("status", New::String(status))];
    if let Some(language) = statuses.language_code() {
        members.push(("language", New::String(language)));
    }
    match statuses.content_warning() {
        Some(warning) => members.push(("spoiler_text", New::String(warning))),
        None if edit => members.push(("spoiler_text", New::String(""))),
        None => {}
    }
    if !edit {
        members.push(("visibility", New::String(statuses.seen_by().name())));
    }
    if let Some(before) = &writing.ids().before {
        members.push(("in_reply_to_id", New::String(before)));
    }
    New::Object(members).compact()
}

/// An ntfy notice: the topic, the title and the link it opens for the
/// first, its message, its priority and its tags
/// (<https://docs.ntfy.sh/publish/#publish-as-json>).
fn ntfy(target: &Target, head: &Head, message: &str, first: bool) -> String {
    let priority = target.priority;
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
    if let Some(priority) = priority {
        members.push(("priority", New::from(priority)));
    }
    if !target.tags.is_empty() {
        let tags = target.tags.iter().map(|tag| New::String(tag)).collect();
        members.push(("tags", New::Array(tags)));
    }
    New::Object(members).compact()
}

/// A Gotify notice: its title for the first, its message, its priority, and
/// the extras that say whether it is Markdown or plain text and, for the first,
/// the link it opens and the marker it carries, with its route where it
/// has one (<https://gotify.net/docs/msgextras>). The server gives each
/// extra back with the notice, as it was sent.
fn gotify(target: &Target, head: &Head, message: &str, first: bool) -> String {
    let key = target.notice_mark();
    let priority = target.priority;
    let mut members = Vec::new();
    if first {
        members.push(("title", New::String(&head.plain)));
    }
    members.push(("message", New::String(message)));
    if let Some(priority) = priority {
        members.push(("priority", New::from(priority)));
    }
    let shown = if target.is_plain_text() {
        PLAIN
    } else {
        MARKDOWN
    };
    let mut extras = vec![(
        "client::display",
        New::Object(vec![("contentType", New::String(shown))]),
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
    if let (true, Some(marker)) = (first, &head.marker) {
        let mut mark = vec![("marker", New::String(marker))];
        if let Some(route) = &head.route {
            mark.push(("route", New::String(route)));
        }
        extras.push((key.as_str(), New::Object(mark)));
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
    let url = target.statuses.url_length();
    let text = joined(first, head.title.body(), part.body(), None, BREAK);
    let text = parted(&[&text, footer(head, first)], BREAK);
    let link = head.link.as_ref().filter(|_| first).map_or(0, |(link, _)| {
        Measure::Graphemes
            .count(BREAK)
            .saturating_add(Measure::Graphemes.count(link).max(url))
    });
    status_counted(target, &text).saturating_add(link)
}

/// A Mastodon status of `text`, as [`counted`] counts one: the graphemes
/// of the account's warning and of `text`, with
/// [`Statuses::url_length`](crate::Statuses::url_length) more for each web
/// address in it, which is never less than Mastodon's count.
pub(crate) fn status_counted(target: &Target, text: &str) -> usize {
    let statuses = &target.statuses;
    let lower = text.to_ascii_lowercase();
    let addresses = ["http://", "https://"]
        .iter()
        .map(|scheme| lower.matches(scheme).count())
        .fold(0_usize, usize::saturating_add);
    statuses
        .content_warning()
        .map_or(0, |warning| Measure::Graphemes.count(warning))
        .saturating_add(Measure::Graphemes.count(text))
        .saturating_add(addresses.saturating_mul(statuses.url_length()))
}

mod relay;

#[cfg(test)]
mod tests;
