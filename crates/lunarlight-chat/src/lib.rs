//! Layer 2, engines: a post to a chat, written as the request each vendor
//! takes within its limits, and the vendor's answer read.
//!
//! An application that tells a team something posts the same thing to
//! whichever chat the team reads: Slack, Discord, Microsoft Teams, a Matrix
//! room or a Mastodon account, or pushes it as a notice to an ntfy topic, a
//! Gotify server, an Apprise API or a webhook of the reader's own.
//!
//! Each vendor takes its post its own way, and each refuses one that is a
//! character too long, so every application that writes the payloads by
//! hand learns each limit from a refusal. Each limit is counted the vendor's
//! way, too:
//!
//! - Slack's and Discord's in characters;
//! - Teams' in the bytes of the whole request, as UTF-16 for a bot;
//! - Matrix's in the bytes of an event;
//! - ntfy's in the bytes of a notice's message;
//! - Mastodon's in what a reader sees as characters, with a web address
//!   counted as 23 of them however long it is.
//!
//! That is written here once, from each vendor's own documentation, which
//! each item cites, and no I/O is done: the caller sends each request
//! through whatever client it has.
//!
//! What is here:
//!
//! - [`Post`], what is said: a title, a text in Markdown, and the link it
//!   leads to, with the colour and the time a vendor that shows them shows,
//!   and each [`Mention`] of a person or a group it pings.
//! - [`Target`], where it is said and how: an incoming webhook of Slack,
//!   Discord or Teams, whose URL is a credential, Slack's Web API or a
//!   Discord bot posting to a channel, a Teams bot posting to a
//!   conversation through the Bot Framework, which signs in at its
//!   [`Cloud`], a Matrix room, a Mastodon account
//!   with its [`Statuses`], an ntfy topic, whose name is a credential, a
//!   Gotify server, each notice of the priority the caller gives, an
//!   Apprise API, or [whatever takes JSON](Target::json_webhook). Its
//!   [`Limits`] are the vendor's own
//!   unless the caller sets others, since vendors change theirs.
//! - [`Target::cut`] writes the post in the vendor's markup, over
//!   `lunarlight_markdown`'s chat profiles, and cuts it into a [`Thread`]
//!   of messages that each fit, measured as each is sent. A text that is
//!   too long is continued in the messages after the first, as a reply in
//!   the thread where the vendor threads, or, where the target is
//!   [`single`](Target::single), cut off with `…` in one message.
//!   [`Target::cut_with`] cuts it with a profile of the caller's, for its
//!   own bullet, task marks or rule, held to the vendor's escaping, links
//!   and fences, and to marks that can write no mention or link.
//! - [`Target::request`] writes the request for one message of the thread,
//!   with the ids of the messages before it where the vendor threads by
//!   them, and [`Target::read`] reads the vendor's answer into [`Posted`],
//!   with the id of the message where the vendor gives one, or into an
//!   [`Error`] whose kind tells a rate limit with the wait asked for, a
//!   credential refused, a webhook or a channel that is gone, a message
//!   too large and a vendor that is down apart.
//! - A message posted is acted on, each [`Act`] one request:
//!   [`Target::edit`] makes it say the post as it reads now,
//!   [`Target::delete`] deletes it, [`Target::pin`] and [`Target::unpin`]
//!   pin it to its channel, and [`Target::read_act`] reads the answer,
//!   where a message already as asked is done, and so is one to delete
//!   that is gone. A Matrix room's [`Pins`] are read, changed and written
//!   whole, and a list that is not read whole is refused, never read as
//!   one of none.
//! - A post carries a [`marker`](Post::marker) where the target reads its
//!   history back, and [`Target::history`] asks for the channel's
//!   messages, page by page, which [`Target::read_history`] reads into a
//!   [`Page`] of the [`Account`]'s own, each [`Found`] with its marker, so
//!   that an application finds what it posted without keeping it.
//! - What a chat sends in, a [`Command`] or a [`Press`], is read by an
//!   [`Inbox`] once `lunarlight-webhook` has vouched for the delivery: a
//!   Slack, Discord or Matrix delivery verified under
//!   [`Inbox::scheme`], over the very body that is read and, where
//!   the inbox is [`Inbox::keyed`], with its own key, or a Teams bot's
//!   token checked by
//!   [`Inbox::check_token`] with the keys [`Inbox::endorsed`] keeps.
//!   [`Inbox::acknowledgement`] is what it is answered with at once, and
//!   [`Target::answer`] writes the answer its [`Reply`] goes through; an
//!   answer to a Slack slash command or a press in Teams may be said in the
//!   response itself ([`Inbox::at_once`]).
//!
//! Beside those, each vendor's own ways are written as its pages give
//! them:
//!
//! - A post's first message may carry a [`Button`], a link or an action,
//!   on Slack, Discord and Teams, and end with a
//!   [`footer`](Post::footer) after its mentions; mentions the first
//!   message has no room for are pinged in messages after it, within
//!   [`Limits::mentions`]. Each message may be sent under the caller's own
//!   key ([`Target::request_keyed`]), as a Matrix edit and redaction may
//!   ([`Target::edit_keyed`], [`Target::delete_keyed`]), and a post may
//!   carry a [`route`](Post::route) beside its marker.
//! - A link button's address and an action's id, one word of any script,
//!   are each held to their own vendor's length
//!   ([`Vendor::most_button_url`], [`Vendor::most_button_id`]), and the
//!   limits cap how many mentions the first message pings
//!   ([`Limits::first_mentions`]) and each message of mentions alone
//!   after it ([`Limits::rest_mentions`]).
//! - A Slack button may carry any text ([`Button::plain_value`]) and have a
//!   member asked in a dialog, a [`Confirm`], before its press is sent in
//!   ([`Button::confirm`]). A vendor that does neither refuses it.
//! - A target is made before it has its credential, for what cuts a post
//!   and holds none: a Teams bot not signed in
//!   ([`Target::teams_bot_unsigned`]), which is [`signed`](Target::signed)
//!   later or whose caller adds the token to each request, and a Teams or a
//!   Slack webhook with no URL ([`Target::teams_webhook_unaddressed`],
//!   [`Target::slack_webhook_unaddressed`]), which is
//!   [`addressed`](Target::addressed) by what sends.
//! - [`Limits::lenient`] posts a text however it reads: a piece no
//!   message holds is cut, and Markdown that is not read is posted as
//!   itself, and [`Thread::literal`] says why.
//! - A Discord target may post into a forum ([`Target::forum`]), each
//!   post a thread of its own, named by its title or as the caller names
//!   it ([`Thread::named`]), and a bot may crosspost a message and open,
//!   rename, archive and lock its thread ([`Target::open_thread`]); a
//!   Teams bot may post later messages in its first's reply chain
//!   ([`Target::threaded`]); a Slack app installed across an organization
//!   names its workspace ([`Target::in_team`]).
//! - [`Target::note`] says one line about a message posted, in its thread
//!   or quoting it, as [`Noting`] says, and [`Target::note_written`] a
//!   line already [`Written`] as Slack, a Discord bot or a Matrix room
//!   shows one, as it is written.
//! - A Mastodon status whose text is written already is a
//!   [`WrittenStatus`], posted or a reply ([`Target::status_written`]) and
//!   edited ([`Target::status_rewritten`]) as it is written.
//! - A Discord webhook writes a post's marker on its link where it is
//!   asked to ([`Target::marking_links`]), for a bot that reads the
//!   channel to find.
//! - A Discord application's commands are registered as [`Registered`]
//!   ([`Target::register`]), and a server's roles given, taken, listed and
//!   made ([`Target::give_role`]), each [`Role`] with what it grants, where
//!   it stands and who may mention it, and a bot's [`Standing`] says which
//!   of them it may give. Why it was done is kept in the server's audit log
//!   ([`Target::reasoned`]).
//! - A bot that does only what needs no channel, room or conversation is
//!   made with none ([`Target::discord_unplaced`] and its like), and posts
//!   nowhere. An app that holds no token is made without one, and answers
//!   its commands and presses ([`Target::discord_unsigned`],
//!   [`Target::slack_unsigned`]).
//! - ntfy's notices carry [`tags`](Target::tags), which pick whom an
//!   Apprise API notifies, and either is [logged in
//!   to](Target::logged_in) by name and password. What an ntfy topic holds
//!   is read back [whole](Account::of_topic).
//! - A server of the caller's own, ntfy's, Gotify's, an Apprise API or what
//!   takes JSON, may be reached over plain `http` on another machine where
//!   the caller says so ([`Target::ntfy_allowing_http`] and its like, which
//!   say what that shows to whom). A Gotify notice is Markdown, or
//!   [plain text](Target::plain_text).
//! - A Gotify server's notices are read back page by page, of every
//!   application ([`Account::of_server`]) or of one, with a client's token
//!   beside the application's that posts ([`Target::reading_with`]).
//! - Whatever takes JSON may be sent a body the caller writes, a
//!   [`Payload`], byte for byte ([`Target::request_json`]), with a bearer's
//!   token or a login beside its URL. An Apprise API may be posted to at an
//!   address of its own ([`Target::apprise_at`]), which passes a text on as
//!   it stands to the services it is given ([`Target::to_services`]).
//! - What was posted is read back: one message by its id
//!   ([`Target::message`]), its link ([`Target::permalink`]), the replies
//!   in its thread ([`Target::replies`]), a channel's pins
//!   ([`Target::pinned_messages`]) and a Discord forum's pinned posts
//!   ([`Target::pinned_posts`]); a Slack token's scopes
//!   ([`Account::scopes`]), the app its bot belongs to ([`Target::app`])
//!   and its channel ([`Target::conversation`]), the
//!   server a Discord bot's channel is in ([`Target::guild`]), and the
//!   [`Permissions`] the bot holds in the channel
//!   ([`Target::permissions`]).
//! - Who may read what is posted is read before it is: the [`Viewers`] of a
//!   Discord channel ([`Target::viewers`]), the [`JoinRules`] and the
//!   [`HistoryVisibility`] of a Matrix room, and whether a Mastodon account
//!   approves its followers ([`Account::locked`]). So is what may be
//!   posted: a Matrix room's [`PowerLevels`] and the longest status
//!   a Mastodon server takes ([`StatusLimits`]).
//! - A [`Command`] and a [`Press`] name the workspace, the thread and the
//!   member they came from. A Discord member typing into an option that
//!   completes is answered with choices ([`Inbox::completed`], or
//!   [`Target::callback`] for an interaction the bot's own Gateway session
//!   received, which [`Inbox::read_dispatch`] reads from its dispatch
//!   alone), a press of a Teams card may be refused with Teams' own
//!   error ([`Inbox::refusal`]), and an answer may carry buttons
//!   ([`Target::answer_with`]). A Matrix room that no homeserver pushes
//!   from is read through the bot's own sync ([`Target::sync`],
//!   [`Inbox::read_sync`]).
//! - A Slack press gives each of its actions, and what an app's own Socket
//!   Mode session received is read from its envelope alone
//!   ([`Inbox::read_envelope`]). An answer to either may be parts already
//!   [`Written`] ([`Target::answer_written`]), as one on every service may,
//!   and be gathered as the sections of one message
//!   ([`Target::gathering_sections`]).
//! - A Matrix bot syncs every room it is joined to
//!   ([`Target::sync_joined`], [`Inbox::read_joined`]), its user known by
//!   id or by localpart ([`Inbox::matrix_local`], [`Inbox::owned_by`]).
//!   It answers in parts already [`Written`]
//!   ([`Target::answer_written`]) to a [`Reply`] read or kept
//!   ([`Reply::kept`]), as many as [`Limits::answer_parts`] allows, and
//!   reads a reply to its own answer, read or kept, as a press of the
//!   action it carries ([`Pressing`], [`Target::pressed_answer`],
//!   [`Inbox::read_press`]). A [`Syncing`] says since when it syncs, how
//!   long it waits and how many of a room's messages it asks for.
//! - How long a Matrix command's prefix and a transaction may be, and
//!   whether a command may have a blank before its prefix, is a
//!   [`CommandRules`] of the caller's ([`Inbox::matrix_with`]). An answer in
//!   parts is sent under the caller's own keys, one each
//!   ([`Target::answer_written_keyed`]), and a press is read with no inbox
//!   ([`Target::read_pressed`]).
//! - Each event a homeserver sends is read by itself, so that no member of
//!   one room stops the commands of all: one that cannot be read is
//!   [`Interaction::Unreadable`], and passed over in a page of history,
//!   which counts them ([`Page::unreadable`]).
//! - A homeserver's transaction is read to 16 MiB, where the
//!   [`CommandRules`] say nothing else, and sent again for good
//!   where it is refused, so what stands in front of the application has to
//!   let a body of [`Inbox::most_bytes`] through. The token is checked before
//!   the body is read, as that method shows, and a host that takes less, such
//!   as AWS Lambda with its 6 MB, reads the rooms through the bot's own sync.
//! - An [`Error`] keeps the vendor's own words for why
//!   ([`Error::message`]) and the scopes Slack says a token lacks
//!   ([`Error::needed`]), and one for a post too narrow says how long
//!   what does not fit is and how long it may be ([`Error::sizes`]).
//!
//! Whatever the Markdown says, nothing posted mentions anyone the post does
//! not name: the title and the text are written inert, as
//! `lunarlight_markdown::chat` writes them, and each mention the post names
//! is written by this crate alone, in the vendor's own form. Discord and
//! Matrix are told to ping exactly those, and no one else, and Slack to
//! read no plain name in the text (`verbatim`).
//!
//! A webhook's URL and every token is a [`Secret`](lunarlight_secret::Secret),
//! which no `Debug` shows; a request carries it, and its `Debug` and
//! `Display` show the URL's origin alone, or nothing of it where the
//! target is [`sealed`](Target::sealed).
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod act;
mod answer;
mod app;
mod bot;
mod button;
mod commands;
mod conversation;
mod error;
mod forum;
mod history;
mod inbox;
mod limits;
mod lookup;
mod marked;
mod members;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod mention;
mod note;
mod payload;
mod pinned;
mod post;
#[cfg(feature = "problem")]
mod problem;
mod request;
mod room;
mod server;
mod standing;
mod status;
#[cfg(test)]
mod tables;
mod target;
#[cfg(test)]
mod testing;
mod thread;
mod vendor;
mod verbatim;
mod viewers;
mod write;
mod written;

pub use act::{Act, Pins};
pub use answer::{MOST_ANSWER_BYTES, MOST_CODE, MOST_ID_BYTES, MOST_NEEDED_BYTES, Posted};
pub use bot::{Cloud, MOST_TEAMS_BOT_BYTES};
pub use button::{
    Button, Confirm, MOST_BUTTON_ID_CHARS, MOST_BUTTON_LABEL_CHARS, MOST_BUTTON_VALUE_CHARS,
    MOST_BUTTONS, MOST_CONFIRM_LABEL_CHARS, MOST_CONFIRM_TEXT_CHARS, MOST_CONFIRM_TITLE_CHARS,
    MOST_DISCORD_BUTTON_ID_CHARS, MOST_DISCORD_BUTTON_URL_CHARS, MOST_SLACK_BUTTON_URL_CHARS,
    Style,
};
pub use commands::{
    Choice, MOST_COMMAND_DESCRIPTION_CHARS, MOST_COMMAND_NAME_CHARS, MOST_COMMANDS, MOST_OPTIONS,
    MOST_REASON_CHARS, MOST_ROLE_NAME_CHARS, MOST_ROLES_BYTES, Registered, Role, Takes,
};
pub use conversation::{Conversation, MOST_SCOPES_BYTES, Permission, Permissions};
pub use error::{Error, Kind};
pub use history::{
    Account, Cursor, Found, FoundThread, MARKING, MOST_MARKER_BYTES, MOST_MARKING_BYTES,
    MOST_PAGE_BYTES, MOST_TOPIC_BYTES, PAGE_EVENTS, PAGE_MESSAGES, PAGE_NOTICES, PAGE_STATUSES,
    Page,
};
pub use inbox::{
    Callback, Command, CommandRules, Completing, Inbox, Interaction, MOST_CHOICE_CHARS,
    MOST_CHOICES, MOST_DELIVERY_BYTES, MOST_JOINED_BYTES, MOST_PREFIX_BYTES, MOST_SLACK_ANSWERS,
    MOST_SYNC_BYTES, MOST_SYNC_MESSAGES, MOST_SYNC_WAIT_MS, MOST_TRANSACTION_BYTES, Press,
    Pressing, Reply, SLACK_HOOKS, SYNC_MESSAGES, Seen, Synced, Syncing, TEAMS_CHANNEL, Vouched,
};
pub use limits::{ANSWER_PARTS, Limits, MOST_ANSWER_PARTS, MOST_PARTS};
pub use mention::{MOST_MENTION_NAME_CHARS, MOST_MENTIONS, Mention, Whom};
pub use note::Noting;
pub use payload::{MOST_PAYLOAD_BYTES, Payload};
pub use pinned::PAGE_PINS;
pub use post::Post;
pub use room::{HistoryVisibility, JoinRule, JoinRules, Power, PowerLevels, RoomAct};
pub use server::StatusLimits;
pub use standing::Standing;
pub use status::WrittenStatus;
pub use target::{
    ArchiveAfter, DISCORD_API, MASTODON_LANGUAGES, MOST_NTFY_TOPIC_BYTES, MOST_PLACE_BYTES,
    Statuses, Target, Tone, Visibility,
};
pub use thread::Thread;
pub use vendor::{
    MASTODON_URL_LENGTH, MOST_APPRISE_KEY_BYTES, MOST_APPRISE_TAGS, MOST_APPRISE_URLS,
    MOST_APPRISE_URLS_BYTES, MOST_DISCORD_ALLOWED_MENTIONS, MOST_DISCORD_CONTENT_CHARS,
    MOST_DISCORD_DESCRIPTION_CHARS, MOST_DISCORD_EMBED_CHARS, MOST_DISCORD_NONCE_CHARS,
    MOST_DISCORD_THREAD_NAME_CHARS, MOST_DISCORD_TITLE_CHARS, MOST_MASTODON_STATUS,
    MOST_MASTODON_TITLE, MOST_MATRIX_CONTENT_BYTES, MOST_MATRIX_TITLE_BYTES,
    MOST_NOTICE_TITLE_BYTES, MOST_NTFY_MESSAGE_BYTES, MOST_NTFY_TAGS_BYTES, MOST_SLACK_BLOCKS,
    MOST_SLACK_SECTION_CHARS, MOST_SLACK_TEXT_CHARS, MOST_SLACK_TITLE_CHARS, MOST_TEAMS_BYTES,
    MOST_TEAMS_TITLE_BYTES, Vendor,
};
pub use viewers::Viewers;
pub use written::Written;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// post was not sent, or a delivery not read, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
