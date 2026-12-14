# lunarlight-chat

Layer 3, edges: a post to a chat, written as the request each vendor
takes within its limits, and the vendor's answer read.

An application that tells a team something posts the same thing to
whichever chat the team reads: Slack, Discord, Microsoft Teams, a Matrix
room or a Mastodon account, or pushes it as a notice to an ntfy topic or
a Gotify server. Each vendor takes its post its own way, and
each refuses one that is a character too long, so every application
that writes the payloads by hand learns each limit from a refusal. Each
limit is counted the vendor's way, too: Slack's and Discord's in
characters, Teams' in the bytes of the whole request, as UTF-16 for a
bot, Matrix's in the
bytes of an event, ntfy's in the bytes of a notice's message, Mastodon's
in what a reader sees as characters, with a web address counted as 23
of them however long it is. That is written
here once, from each vendor's own documentation, which each item cites,
and no I/O is done: the caller sends each request through whatever
client it has.

What is here:

- `Post`, what is said: a title, a text in Markdown, and the link it
  leads to, with the colour and the time a vendor that shows them shows,
  and each `Mention` of a person or a group it pings.
- `Target`, where it is said and how: an incoming webhook of Slack,
  Discord or Teams, whose URL is a credential, Slack's Web API or a
  Discord bot posting to a channel, a Teams bot posting to a
  conversation through the Bot Framework, which signs in at its
  `Cloud`, a Matrix room, a Mastodon account
  with its `Statuses`, an ntfy topic, whose name is a credential, or
  a Gotify server, each notice of the priority the caller gives. Its
  `Limits` are the vendor's own
  unless the caller sets others, since vendors change theirs.
- `Target::cut` writes the post in the vendor's markup, over
  `lunarlight_markdown`'s chat profiles, and cuts it into a `Thread`
  of messages that each fit, measured as each is sent. A text that is
  too long is continued in the messages after the first, as a reply in
  the thread where the vendor threads, or, where the target is
  `single`, cut off with `…` in one message.
- `Target::request` writes the request for one message of the thread,
  with the ids of the messages before it where the vendor threads by
  them, and `Target::read` reads the vendor's answer into `Posted`,
  with the id of the message where the vendor gives one, or into an
  `Error` whose kind tells a rate limit with the wait asked for, a
  credential refused, a webhook or a channel that is gone, a message
  too large and a vendor that is down apart.
- A message posted is acted on, each `Act` one request:
  `Target::edit` makes it say the post as it reads now,
  `Target::delete` deletes it, `Target::pin` and `Target::unpin`
  pin it to its channel, and `Target::read_act` reads the answer,
  where a message already as asked is done. A Matrix room's `Pins`
  are read, changed and written whole.
- A post carries a `marker` where the target reads its
  history back, and `Target::history` asks for the channel's
  messages, page by page, which `Target::read_history` reads into a
  `Page` of the `Account`'s own, each `Found` with its marker, so
  that an application finds what it posted without keeping it.
- What a chat sends in, a `Command` or a `Press`, is read by an
  `Inbox` once `lunarlight-webhook` has vouched for the delivery: a
  Slack, Discord or Matrix delivery verified under
  `Inbox::scheme`, or a Teams bot's token checked by
  `Inbox::check_token` with the keys `Inbox::endorsed` keeps.
  `Inbox::acknowledgement` is what it is answered with at once, and
  `Target::answer` writes the answer its `Reply` goes through.

Whatever the Markdown says, nothing posted mentions anyone the post does
not name: the title and the text are written inert, as
`lunarlight_markdown::chat` writes them, and each mention the post names
is written by this crate alone, in the vendor's own form. Discord and
Matrix are told to ping exactly those, and no one else.

A webhook's URL and every token is a `Secret`,
which no `Debug` shows; a request carries it, and its `Debug` and
`Display` show the URL's origin alone.

With the `problem` feature, which is off by default, an `Error`
explains itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
