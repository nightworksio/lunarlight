//! The shared vectors of `vectors/chat/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory, and its second names the
//! vendor. Each case's `input` names a `target`:
//!
//! - `target` is `{ "vendor" }`, the vendor `slack`, `discord`, `teams`,
//!   `matrix`, `mastodon`, `ntfy`, `gotify`, `apprise` or `webhook`, the
//!   last a plain one, with `webhook`, a webhook's
//!   URL, or else `token`, which ntfy may go without, with `place`, a Slack
//!   or a Discord channel, a Teams bot's conversation, a Matrix room an
//!   ntfy topic or the key of an Apprise configuration, and `base`, the API's base, which a Teams bot, Matrix,
//!   Mastodon, ntfy, Gotify and Apprise need and Slack and Discord take in place of
//!   their own. It may have `agent`, the
//!   `User-Agent`; `priority`, each ntfy or Gotify notice's; `marking`,
//!   the name each post is marked under; `team`, the workspace a Slack
//!   app installed across an organization names on every Web API call;
//!   `statuses`, Mastodon's `{ "visibility", "language",
//!   "language_unlisted", "warning", "url_length" }`, each of which may be
//!   left out;
//!   `limits`, `{ "title", "first", "rest", "message", "parts",
//!   "markdown_bytes" }`, each of which may be left out, and is then the
//!   vendor's own; and `single`, whether each post is cut to one message.
//!   The keys a target, its limits and a post may have past these are
//!   written at the head of `vectors/common.rs`.
//!
//! The kinds:
//!
//! - `post/<vendor>/…`: `input` is `{ "target", "post" }`, the post `{
//!   "title", "markdown" }` with `link`, `color` as `[red, green, blue]`,
//!   `time` in RFC 3339, `key`, `marker` and `mentions`, each `{ "user" }` or `{
//!   "role" }` with the vendor's id and perhaps `name`, each of which may
//!   be left out. It may
//!   have `posted`, the id the vendor answered each message with, in
//!   order, `null` for one it answered with none, and `keys` and
//!   `profile`, as `vectors/posting.rs` says. `expect` is `{ "ok": {
//!   "title", "requests" } }`: the title as it is posted, and the request
//!   for each message, each written with the ids of those before it, as `{
//!   "method", "url", "headers", "body", "repeatable" }`, each header as
//!   `Name: value`, credentials shown, and the body as the JSON value it
//!   is. A refusal names `count` and `most` where it is of how many
//!   messages a post is cut into, of how many mentions it names, or of
//!   how long what fits no message is, as `Error::sizes` says, and
//!   `markdown`, the kind `lunarlight_markdown` names, where the Markdown
//!   is not read.
//! - `answer/<vendor>/…`: `input` is `{ "target", "status", "headers",
//!   "body" }`, the headers as pairs and the body a text or `null`, one
//!   longer than a request reads. `expect` is `{ "ok": { "id", "permalink",
//!   "thread" } }`, each `null` where there is none; a refusal names
//!   `status`, and `code` and `wait_ms` where it has them.
//! - `act/<vendor>/…`: `input` is `{ "target", "act", "message" }`, the
//!   act `edit`, `delete`, `pin` or `unpin` done to the message whose id
//!   the vendor gave as `message`, and for `edit` the `post` as it reads
//!   now and the `index` of the message in it, 0 where it is left out,
//!   and `thread` and `edit_key` as `vectors/acting.rs` says.
//!   `expect` is `{ "ok": <request> }`, the request written as a `post/`
//!   case writes each, its body `null` where it has none.
//! - `done/<vendor>/…`: `input` is `{ "target", "act", "status",
//!   "headers", "body" }`, the answer to the request of `act`, written as
//!   an `answer/` case writes one. `expect` is `{ "ok": {} }` where the act
//!   is done, and a refusal as an `answer/` case names one.
//! - `whoami/<vendor>/…`: `input` is `{ "target" }` and `expect` the
//!   request that asks who the target posts as; or `{ "target", "status",
//!   "headers", "body" }`, its answer, and `expect` `{ "ok": { "account" }
//!   }`, the account's id, with `scopes` and `enterprise_install` as
//!   `vectors/reading.rs` says.
//! - `history/<vendor>/…`: `input` is `{ "target", "account" }`, the
//!   account's id, which an ntfy topic has none of and a whole Gotify
//!   server neither, a number being one of its applications, with `cursor`
//!   where the page is a later one, and `expect` the request for the page; or `{ "target", "account",
//!   "status", "headers", "body" }`, its answer, and `expect` `{ "ok": {
//!   "found", "next" } }`, each message found as `{ "id", "permalink",
//!   "marker", "pinned", "replies_to" }`, each `null` where there is none,
//!   with `truncated` where the vendor held older messages back,
//!   `unreadable` where messages could not be read, how many, and
//!   `route`, `crossposted`, `system` and `thread` as
//!   `vectors/reading.rs` says.
//! - `pins/<vendor>/…`: `input` is `{ "target" }` and `expect` the request
//!   that reads the room's pins; or `{ "target", "status", "headers",
//!   "body" }`, its answer, and `expect` `{ "ok": { "pinned" } }`, the ids
//!   read; or `{ "target", "pinned" }`, the ids to set, and `expect` the
//!   request that sets them.
//! - `interaction/<vendor>/…`: `input` is a delivery: `{ "inbox", "now",
//!   "headers", "body" }`, with `keys`, the secrets its scheme checks it
//!   with, or for Teams `key_set`, the Bot Framework's key set, and
//!   perhaps `seen`, `asker` or `everyone`, and `said`. `inbox` is `{
//!   "vendor" }` with Discord's `application`, Matrix's `prefix` and
//!   `own`, or Teams' `app` and perhaps `cloud` and `issuer`, who issues its
//!   tokens in place of the cloud, and perhaps `at`. The
//!   delivery is checked as `lunarlight-webhook` checks one, at `now`, and
//!   `expect` is `{ "error" }`, its refusal's name, or `{ "ok": {
//!   "read", "acknowledgement" } }`: each interaction read, `{ "kind" }`,
//!   `ping`, `other`, `command` with `name`, `text`, `options`, `place`,
//!   `user`, `reply` and `service`, `press` with `action`, `value`,
//!   `message`, `place`, `user`, `reply` and `service`, or `completing`,
//!   `reply` naming the service the answer goes to; and the body it is
//!   answered with at once. A command and a press also name `workspace`,
//!   `enterprise`, `parent`, `roles`, `member` and `interaction`, a
//!   command `replies_to`, `thread` and `at`, each `null` where the
//!   service names none, and a delivery may name `gateway`, all as
//!   `vectors/inbound.rs` says.
//! - `reply/<vendor>/…`: `input` is a delivery, as `interaction/` has it,
//!   with `target` and `markdown`, and `expect` the requests that answer
//!   its first interaction with the Markdown, seen as `seen` says, with
//!   `buttons` where the answer carries them.
//!
//! A request past these kinds is a call, a case under `call/<vendor>/…`,
//! whose `input` names it as `call`. What it is asked with and what it
//! expects is written at the head of the module under `vectors/` that
//! answers it: `posting.rs`, `acting.rs`, `reading.rs`, `placing.rs` or
//! `inbound.rs`.
//!
//! An error is its kind, as `Kind::name` writes it. Where the vendor
//! answered, it names `status`, and `code`, `wait_ms`, `message`, the
//! vendor's own sentence for why with every credential withheld, and
//! `needed`, the scopes Slack says the token lacks, where it has them.

#[cfg(test)]
#[path = "vectors/acting.rs"]
mod acting;

#[cfg(test)]
#[path = "vectors/call.rs"]
mod call;

#[cfg(test)]
#[path = "vectors/common.rs"]
mod common;

#[cfg(test)]
#[path = "vectors/inbound.rs"]
mod inbound;

#[cfg(test)]
#[path = "vectors/placing.rs"]
mod placing;

#[cfg(test)]
#[path = "vectors/posting.rs"]
mod posting;

#[cfg(test)]
#[path = "vectors/reading.rs"]
mod reading;

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use serde_json::Value as Json;

    use crate::acting::{acting, answering, done, outcome};
    use crate::inbound::{interaction, replying};
    use crate::posting::posting;
    use crate::reading::{history, pinning, whoami};

    /// The answer to the case `case`, as its vector expects it.
    fn answer(case: &str, input: Json) -> Json {
        outcome(match case.split('/').next() {
            Some("interaction") => return interaction(input),
            Some("reply") => return replying(input),
            Some("call") => return crate::call::answer(&input),
            Some("post") => posting(input),
            Some("answer") => answering(input),
            Some("act") => acting(input),
            Some("done") => done(input),
            Some("pins") => pinning(input),
            Some("whoami") => whoami(input),
            Some("history") => history(input),
            _ => panic!("{case}: no such kind of case"),
        })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/chat"),
            "chat",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
