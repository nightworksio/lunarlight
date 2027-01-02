# Lunarlight — specification, L2 engines that speak to chats

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines of a
chat: what Slack means by its error codes, and a post to a chat with what
the chat sends back. The session a bot keeps open with a chat is
`gateway`'s, in [L2 engines that speak to services](l2-services.md); the
others are in [L2 engines](l2.md).

## L2 `lunarlight-slack` (Rust only)

- What Slack's Web API means by the error codes it answers with, listed
  once for every component that reads them: `gateway`, which stops a
  Socket Mode session on a refused token, and `chat`, which says why a
  post was refused. `Refusal::of(code)` reads a code into `Token` (the
  token is refused, or what it may do does not cover the call: asking
  again with it is refused again), `RateLimited`, `Gone` (the webhook,
  the channel or the workspace), `TooLarge` or `Down`, and a code Slack
  lists under none of them into nothing, which leaves the status to go
  by. A code is compared as Slack writes it, case included.
- `is_code` says whether a word is written as Slack writes a code, one
  to `MOST_CODE` (64) lower-case ASCII letters and `_`, so a caller
  quotes a code in its own error and never what else a body held.
- `API` is where the Web API is, `https://slack.com/api`, with no `/` at
  its end: `chat` posts at `{API}/chat.postMessage` and `gateway` asks
  for a connection at `{API}/apps.connections.open`, each from this one
  spelling.
- No dependencies. Vectors under `vectors/slack/` (`refusal/` and
  `code/`); `gateway`'s TypeScript package holds its list of a refused
  token's codes and its `API` to `gateway`'s `tables.json`, which
  writes this crate's.

## L2 `lunarlight-chat` (Rust only)

- A webhook's URL is its credential: the request written from it keeps
  the hosts the URL is bound to, through `http`'s `base::led_from`. An
  ntfy topic bound to hosts holds the request whose body names it.
- A request shows a webhook's URL by its origin; a `sealed` target's
  shows nothing of it, where the host says too much, as a Teams
  workflow's names its region and environment.
- A target is made before it has its credential, since how a post is cut
  depends on neither. A Teams or a Slack webhook with no URL
  (`teams_webhook_unaddressed`, `slack_webhook_unaddressed`) cuts and
  reads, writes no request
  (`bad_url`), and is `addressed` by what sends. A Teams bot not signed
  in (`teams_bot_unsigned`) writes each request with no `Authorization`,
  which its caller adds, or is `signed` with its token; `signed` gives
  any target but a webhook another token, and `addressed` any webhook
  another URL.
- A post to Slack, Discord, Microsoft Teams, a Matrix room, a Mastodon
  account, an ntfy topic, a Gotify server, an Apprise API or a plain
  webhook, written as the request each vendor takes within its limits, and its answer read; nothing is sent,
  read from a clock or fetched. A `Post`
  is a title of one line, a text in Markdown and the link it leads to,
  with the colour and the time Discord shows, and each `Mention` of a
  person or a group it pings, by the vendor's id. A `Target` is a vendor and
  how it is reached: Slack's, Discord's or a Teams Workflows incoming
  webhook, Slack's Web API or a Discord bot posting to a channel, a Teams
  bot posting to a conversation, a Matrix room, a Mastodon account with
  its `Statuses`, an ntfy topic, whose name is a secret, a Gotify
  application, each notice of these two with the priority the target
  gives, an Apprise API or a plain webhook. A Teams bot's `Cloud` names where it signs in, through `oauth`'s
  client credentials grant, where it posts and who vouches for what Teams
  posts to it.
- The text is written in the vendor's markup through `markdown`'s chat
  profiles, so nothing in the title or the text mentions anyone or leads
  where it does not show. The crate stands two ranks above the engines
  that use none: it reads a Discord interaction from `gateway`'s session,
  and `gateway` reads `slack`'s codes. Only a post's own mentions ping,
  at most 100, each written by the crate in the vendor's form: Slack's `<@U…>` and `<!subteam^S…>`,
  Discord's `<@…>` and `<@&…>` with `allowed_mentions` naming exactly
  those, Matrix pills with `m.mentions`, Teams' `<at>` with its entities;
  Matrix and Teams mention people alone and Mastodon no one, and a
  mention of another shape is refused. Every sigil in the text is broken
  from what follows but on Slack, whose sections are sent `verbatim`, so
  that it reads no plain `@here` or `#general` as a mention.
- `cut` shortens the title between
  graphemes with `…`, and cuts the text into a `Thread` of messages, each
  measured as it is sent, with the longest id the vendor gives in its
  place: Slack's 150 characters of a title and 3000 of a section, Discord's
  4096 characters of an embed's description and 2000 of a message's
  content, Teams' 28,000 bytes of a request, 57,344 bytes of a Matrix
  event's content (65,536 for the event, less 8,192 for what the
  homeserver writes around it), and Mastodon's 500 graphemes of a status,
  its warning with it, each web address counted as 23 and the post's own
  link as the more of its length and 23. Each is the vendor's until the
  caller's `Limits` sets another, as vendors change theirs; a post is cut
  into ten messages at most unless the limits say otherwise.
- `cut_with` cuts a post with a profile the caller gives, started from
  the vendor's own, for a bullet, task marks, a rule, headings or marks of
  its own. The limits stay the target's. A profile is held to the
  vendor's by `Profile::held_to`, and refused (`bad_profile`) where it
  is not, so that no profile makes a post mention anyone or lead where
  it does not show:
  - it escapes, writes links and HTML, and shows a link's target as the
    vendor's does, breaks every sigil and keeps every mention's link as
    text that the vendor's does, and fences no code where the vendor's
    fences none, as unfenced code is escaped and fenced code is not;
  - its marks are written unescaped, so each is the vendor's own or a
    safe one: around emphasis, strong or struck text or a heading, one
    or two of the same `*`, `_` or `~`; a bullet, a task's mark or a
    rule of spaces, `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^`,
    `%` and the signs outside ASCII such a mark is drawn with (dashes,
    bullets, arrows, mathematical operators such as `≈`, box drawing,
    shapes, dingbats, miscellaneous symbols and emoji, none of which any
    Unicode normalisation folds into ASCII), none of them a sigil.
    Headings of hashes hold only where the vendor's are hashes at least
    as deep, as a target that reads no headings shows the `#`.
- A message after the first continues the text: a reply in the first's
  thread on Slack's Web API and on Matrix, a reply to the one before it on
  Mastodon, and the next message elsewhere. A `single` target keeps the
  first message alone, its text ended with `…` where the rest was cut
  off, measured with the `…` in it. A Matrix message is sent under
  a transaction id, a Mastodon status under an `Idempotency-Key` and a
  Discord bot's message under a nonce, each drawn from the post's key and
  the message's place, so that one sent twice is taken once; or under a
  key the caller gives each message, a Discord nonce being a digest where
  the key is longer than 25 characters.
- A Discord target may post into a forum, each post a thread of its own
  named by its title, cut to 100 characters, or as the caller names it;
  a bot starts the thread and may say when it is archived, a webhook
  names it, and a Discord message after the first goes into the thread
  the answer to the first names. A webhook's edit of a message that
  carries buttons asks Discord to keep them (`with_components`). A
  Teams bot may reply in its first message's thread through
  `replyChains`, a Microsoft preview. A Slack target of an app installed
  across an Enterprise Grid organization names the workspace it posts in,
  and every Web API request names it as `team_id`.
- A post's first message may carry buttons, links or actions, on Slack,
  Discord and Teams; a vendor that shows none refuses them rather than
  posting without them. It may end with a footer after its mentions,
  never cut. Mentions the first message has no room for are pinged in
  messages of mentions alone after the text, each pinging exactly its
  own; a Discord message pings at most 100 users and 100 roles.
- A link button's address is of any length, and its target holds it to
  the vendor's own: 512 characters on Discord, 3000 on Slack, and on
  Teams what the card's bytes leave it. One past it is a `bad_button`
  that says how long it is and how long it may be.
- An action's id is one word of any script: 1 to 255 characters, none a
  control character or white space. Its target holds it to the vendor's
  own length, Discord's 100 characters of a `custom_id`; Slack's 255 of
  an `action_id` is the longest, and holds on Teams and Matrix, which
  name none. A press names the id as it was written.
- An action's value is a JSON object, which Slack and Teams carry, or any
  text of 1 to 2000 characters, which Slack alone does; Discord carries
  neither. An action may ask to be confirmed in a dialog, which Slack
  alone shows, its title, its text and its two labels held to the 100,
  300 and 30 characters Slack documents. A target that carries no such
  value or shows no dialog refuses the action.
- The limits cap how many mentions the first message pings
  (`first_mentions`) and each message of mentions alone (`rest_mentions`),
  whatever its room holds; none is dropped. A `single` target naming
  more than its first may ping, and a post that leaves mentions where no
  message of mentions alone may ping any, is `too_many_mentions`.
- What is `too_narrow` says how long what does not fit is and how long
  it may be, as the vendor counts that bound: the title, a field of the
  vendor's, a mention alone, or the whole message. A piece of the text
  wider than its room says none.
- Lenient limits post a text however it reads: a piece no message holds
  is cut, and Markdown that is not read is posted as itself, saying why;
  the title, the link, the mentions and the footer are never cut. Slack's
  mrkdwn has no escape, so a text Slack is sent as itself may still show
  its markup.
- `read` reads an answer into `Posted`, with the message's id where the
  vendor gives one, or into an `Error` whose kind tells a rate limit with
  the wait the answer asks for, a refused credential, a webhook or a
  channel that is gone, a message too large, a vendor that is down and
  any other refusal apart, with the vendor's own code for it, and with
  the status and headers read as `lunarlight-http`'s `Refusal` reads them
  where it names none; a wait in Discord's or Matrix's body is read as
  json's `Node::duration` reads it.
  An error keeps the vendor's own sentence for why, withheld and cut as
  any excerpt is and never in its `Display`, and the scopes Slack says a
  token lacks.
  A webhook's
  URL and every token is a `Secret`: a request shows a webhook's origin
  alone, and an error quotes what a vendor said only as an excerpt with
  every credential withheld. Behind the `problem` feature an error
  explains itself as a `Problem`.
- An answer is read up to 1 MiB, since Slack and Discord answer a post
  with the whole message again. A `2xx` of Slack's Web API that is longer
  still is a message posted, with no id: a refusal is a few words, and a
  post told as refused would be sent twice. A Slack answer's channel is
  kept by its id beside the message's.
- A message posted is acted on, each `Act` one request: `edit` makes it
  say the post as it reads now, `delete` deletes it, `pin` and `unpin`
  pin it to its channel, and `read_act` reads the answer, where a message
  already as asked is done, and a delete answered 410 on any vendor. An
  id or a place of `.` or `..` is refused, as a path reads either as a
  step. A Matrix room's `Pins` are read, changed and written whole. A Matrix edit is sent under a transaction id drawn from
  the post's key, the message's place, the event it replaces and what it
  says, so that each different edit is a transaction of its own, or under
  the caller's own key, its fallback shortened to fit.
- A deletion alone is done, too, where what the message was in is not
  there: a Discord channel or thread (`10003`), a Teams conversation
  (`ConversationNotFound`). A Discord webhook that is not there (`10015`)
  is `gone`, as what it posted stays in the channel.
- A proxy or a wrong base answers `404` too, so a Discord or Matrix one is
  the vendor's word by its code alone: with none, with Discord's `0` or
  Matrix's `M_UNRECOGNIZED`, it is a refusal. `M_UNKNOWN` leaves the status
  to say it, so with a `404` the event is not there. Mastodon names no code
  and Teams may name none, and either's `404` is taken as done.
- A Matrix room's pinned events that are not read whole are refused,
  never read as none: not JSON, a member named twice, `pinned` no list
  or an entry no text. A room has none only where its list names none,
  or Matrix answers `404` with `M_NOT_FOUND`. A redaction goes under a
  transaction id drawn from its event, or under the caller's own key.
- A Discord message is read back with the thread it is in: a forum
  post's, or the one it was sent into; a thread opened under a message
  has the message's id, and the message stays in its channel. A Discord
  bot may crosspost a message, and open, rename, archive and lock the
  thread of one; a forum post is pinned by its thread's flags; a message
  in a thread is edited and deleted in it; one crossposted, or with a
  thread, already is done.
- A note says one line about a message posted, as one message cut and
  ended with `…`, pinging no one: in its thread (Slack, a Discord bot,
  Matrix, a Teams bot, Mastodon), in its thread and its channel (Slack),
  or quoting it (a Discord bot, Matrix). A Slack or Matrix reply is noted
  under its thread's root; a Teams reply chain opens none of its own.
- A Matrix inbox reads commands as its `CommandRules` say: how long its
  prefix may be and a transaction it reads, and, by name alone
  (`after_blanks`), a command with any of Unicode's white space before its
  prefix. A prefix is any text with neither white space nor a control
  character in it, counted in bytes. A sync waits past its bound only
  `wait_as_asked`.
- A Matrix answer already written is sent under keys of the caller's own,
  one for each part, by `answer_written_keyed`: each is the transaction id
  as it is, percent-encoded and with nothing added. Two parts under one key
  are refused. `Target::read_pressed` reads a press with no inbox, given
  whose answers are pressed. `Button::unlabelled` is an action for a room
  that shows no label, which every vendor that shows buttons refuses.
- A Mastodon status already written is a `WrittenStatus`, posted or a
  reply by `status_written`, under the caller's own `Idempotency-Key`, and
  edited by `status_rewritten`, one status and never cut. Its language,
  warning and visibility are its own `Statuses`: a language is one Mastodon
  lists (`MASTODON_LANGUAGES`, `zh-TW` among them), or any language tag by
  name (`language_unlisted`) for a server with a list of its own; a warning
  is kept as it is by `warning_written`, and an edit without one says
  nothing of it. A link that reads as a post's marker is rewritten, but for the one the text
  ends with where the caller vouches for that one by name
  (`vouching_for_its_last_link`); a text that ends with none is then
  refused.
- A status id of another shape than Mastodon's is no `id`:
  `Posted::unusual_id` gives it as the server wrote it, within
  `MOST_ID_BYTES`, and no path is written from it. A written status may
  reply to it, as JSON escapes it, and `Posted::kept_unusual` makes it again
  of what the caller kept.
- A line already written is said as it is written, by the one call: by
  a Discord bot in Discord's markup, in the thread or as a reply, to a
  Matrix room as the notice a note is, a plain body with its HTML beside
  it, in the message's thread or quoting it, and by Slack's Web API in
  its `mrkdwn`, in the thread or in the channel too.
- Such a line is never read as Markdown and never cut. It pings no one on
  Discord and Matrix; Slack has no word to ping none, so a mention in
  Slack's own form pings. It is refused with its sizes where it is longer
  than a message may be, 4000 characters on Slack, and a Discord or a
  Slack line with HTML is refused, as neither shows any.
- A Discord application's commands typed as text are registered over all
  it had, in one server or in every one; a server's roles are given,
  taken, listed and made. A role says what it grants, its position, and
  whether anyone may mention it and an integration manages it; a list with
  one that does not say all of it is refused, never read without it.
- A Slack, Discord, Matrix or Teams bot may be in no place: it registers
  commands, gives roles, asks who it is and answers what it was sent, and
  every post or act in a place is refused (`unsupported`).
- A Discord or a Slack app that holds no token is `discord_unsigned` or
  `slack_unsigned`. It answers commands and presses with no `Authorization`,
  and whatever needs a token is refused before it is sent (`no_token`).
- A Discord bot's act may be `reasoned`: the reason, at most 512 characters
  of any script, is sent percent-encoded for the server's audit log, and a
  blank or a longer one is refused (`bad_reason`).
- `standing` asks where a Discord bot stands in a server: whether it owns
  it, what it holds across it, and its highest role's position. `gives`
  says whether it may give a role: with Manage Roles, one strictly below
  its highest, or as the owner; never `@everyone` or a managed role.
- A post carries a marker where its target reads its history back: in a
  Slack message's metadata, a Matrix event's content, a Gotify notice's
  extras, or as the fragment
  of a Discord bot's or a Mastodon post's link, under a name the
  application chooses. `whoami` asks who the target posts as, and
  `history` asks for the channel's messages page by page, newest first,
  which `read_history` reads into the account's own, each with its marker,
  whether it is pinned and the thread it replies in. A page that
  cannot be read is refused rather than read as one that holds nothing. A
  post may carry a route beside its marker, written only where the marker
  is, and a target may let the marker replace a link's own fragment.
- No text a caller hands over names a post, as its words may be a
  stranger's. A Mastodon post's link stands last in it, after its footer,
  and its status is known by that last link alone; a Discord message is
  known by an embed an application wrote, and by none Discord made of a
  link in its text. Where a text, or a link given with no marker, leads to
  a page another post is marked on, the fragment is written so that it
  names none: `#lunarlight~release-1`.
- A page of a Matrix room's history asks for 15 events: as many as the
  4 MiB read hold where each is as long as an event may be, with its
  newest edit and its thread's latest event beside it. It names the next
  page for as long as the homeserver names an end, a page of no events
  among them, and none where it ends at the token it starts at.
- Each event of a Matrix page and each notice of a Gotify one is read by
  itself as well, as a page asked for again is the same page. One that
  cannot be read is passed over, and `Page::unreadable` counts them.
- A Discord webhook reads no history and marks nothing, unless it is
  asked to mark its links: a bot that reads the channel then finds the
  webhook's posts under the webhook's own id, by the marker on each link.
- A message found says its route, whether Discord crossposted it, whether
  the vendor wrote it rather than someone, and the thread opened from it;
  a Slack message is pinned only where it is pinned to the target's
  channel. One message posted is read back by its id, and nothing is found
  for one deleted, redacted, or another's; the replies in its thread are
  read back page by page, it left out; the link to it is asked of Slack
  apart (`chat.getPermalink`). The messages pinned in a channel are read
  back page by page, and a Discord forum's pinned posts from its server's
  active threads.
- A Slack token of no bot has an account with no id, which names its
  scopes and finds no message. The app a bot belongs to is asked of
  `bots.info`; an account that names its app finds the messages of that
  app alone, and a message found names its own.
- A Slack account names the scopes its token was granted and whether its
  app is installed across an organization, and a Slack channel says
  whether it is private, archived, and shared beyond its workspace or
  organization. A Discord bot asks its channel which server it is in,
  none for a direct message's. The permissions it holds in its channel are
  resolved from the server's roles and the channel's overwrites in the
  order Discord's permissions page gives; a bot timed out keeps only
  seeing the channel and reading its history until the timeout is over,
  and `timed_out` says until when, of its permissions and its standing.
  A timeout holds back neither the server's owner nor an administrator,
  and is said of neither.
- `viewers` asks who may view a Discord channel: its overwrites, its
  server's roles and owner, and its server's onboarding. It names whether
  `@everyone` may, each role that lets in a member who holds it alone, and
  each member let in by an overwrite of their own. It says too whether the
  onboarding shows the channel or gives one of those roles, and whether it
  is on. An answer that does not say all of it is refused.
- What a Matrix room's state says is read before a post, each event asked
  apart: `power_levels`, `join_rules` and `history_visibility`. A state
  never set is what the specification says it then is, and one that is not
  read whole is refused. `in_room` asks another room of the same target.
- A `RoomAct` takes the level its event or the act names, and a level is a
  whole number or its text. From room version 12 on, whoever made the room
  has power above every level, so the room's first event is read with its
  levels.
- A restricted room names the rooms whose members it lets in, and says
  where it has a condition that is not read.
- A Mastodon account says whether it is `locked`, approving each follower,
  and its server what it allows of a status (`status_limits`): the most
  characters, and what a web address counts as. A post is held to them
  where the caller sets them.
- What a chat sends in is read by an `Inbox` once `webhook` has vouched
  for the delivery, so nothing a forged one says is believed: a Slack,
  Discord or Matrix delivery verified under the scheme the inbox names,
  as `Verified::scheme` names it, or a Teams activity's token that
  `Inbox::check_token` checked under the Bot Framework's rules, with the
  keys endorsed for Teams, issued by the inbox's cloud for its bot, and
  its `serviceurl` claim, in lower case as the Bot Connector writes it,
  the activity's own `serviceUrl`. A delivery verified under another
  scheme, or a token checked under other rules, is not read.
  It is read into a `Command` or a `Press`, with where it was given, by
  whom, and the `Reply` its answer goes through, and the body it is
  answered with at once is written too. `Target::answer` writes the answer
  in the service's markup, cut to fit: through a Slack response URL or a
  Discord interaction's webhook, with no token, as a Matrix notice in reply
  under a transaction id drawn from the command, or as a reply to the
  Teams activity, the bot's token going to its own service origin alone.
  An answer is held to the target's `Limits` as a post is, a Teams answer
  measured in bytes of UTF-16, and cut however it reads where the limits
  are lenient.
- A command and a press name where they were given, where the service
  says: the workspace (a Slack team, a Discord server, a Teams tenant),
  the Enterprise Grid organization, the channel a thread lies under, the
  member's roles in a Discord server, the member's directory id in Teams,
  and the interaction's own id or the Teams activity's, by which one sent
  again is told from a new one; a command also names the message it
  replies to, the thread it is in and when it was given. A `Reply` equals
  another that goes to the same place.
- A Discord member typing into an option that completes is answered at
  once with at most 25 choices, each value of its option's type, and names
  the server, the thread's channel and the member's roles as a command
  does. An
  interaction the bot's own Gateway session received is read from
  `gateway`'s own `Dispatch` alone, which nothing but a session reading a
  frame makes, and answered through its callback. A press of a Teams
  card's button may be refused with Teams' own error, which the presser
  is shown.
- A Teams inbox that is `issued_by` another issuer takes the tokens that
  name it, compared as written, in place of the cloud's. Whoever holds a key
  of the set handed to it is then believed for any member, so the issuer and
  its key set are the operator's to name. Every other rule holds: RS256, a
  key endorsed for Teams, the bot, the times and the service.
- Where a service shows an answer in the response to the delivery itself,
  `at_once` writes it: a message to a Slack slash command, seen as asked, of
  50 blocks at most, and a card with its buttons to a press of a Teams
  card, in place of that card. Nothing follows it. Every other delivery has
  none there.
- A Slack press is read as each of its actions, in their order. What a
  Slack app's own Socket Mode session received is read from `gateway`'s
  own `Envelope` alone, as a Discord one from its `Dispatch`: a command, a
  press, or something else, which is acknowledged all the same.
- A Matrix answer seen by the asker alone opens a thread under the
  command, a Teams answer is an Adaptive Card, and a Slack answer
  replaces no message. An answer may carry buttons under its last
  message, as a post does; Matrix, which shows none, carries a link as a
  line and one action's id on each message, which a reply to it presses.
- Where no homeserver pushes to an application service, a Matrix room is
  read through the bot's own sync; the first sync gives no command, as
  each message it carries was given before anything listened. A `Syncing`
  says since when, how long it waits, 30 seconds at most, and how many of
  a room's messages it asks for: 20, or 1 to 100 as the caller sets.
- A homeserver's transaction is read to 16 MiB, `MOST_TRANSACTION_BYTES`:
  Synapse sends 100 events at once, each at most 64 KiB, and a state event
  with the content it replaced beside it. One refused for its length comes
  again as it was, so a lower bound lets a few long messages stop every
  command. What stands in front of the application lets as many through.
- A body that long is read from a homeserver alone: its token is in a
  header, and is checked over no body before the body is read, where the
  host hands over the head first. `Inbox::most_bytes` says how much is read.
- The answer to a sync is read to 16 MiB for one room and 31 MiB for every
  room, and further where more than 20 messages are asked for: 256 KiB for
  each message, an event with its edit and its thread's latest beside it,
  and 11 MiB for what the filter cannot leave out. That is what any user may
  send the bot's device, 100 messages of 64 KiB at a time, and it is passed
  over unread.
- Matrix bounds the bytes of an event and not its depth, and a transaction
  or a sync that is refused comes again as it was. So each event is read by
  itself, and one that cannot be read, nested too deep or with a member
  named twice, is `Interaction::Unreadable` in its place: the transaction is
  taken and the sync goes on.
- A caller counts and logs such an event with nothing of what it held. What
  lies beside the events, such as what is sent to the bot's device, is not
  read at all. The body itself is held to its bytes, and to naming each
  member once, as any delivery is.
- A Matrix bot may sync every room it is joined to, and each command
  says the room it was given in. Its first sync asks for no message. Its
  inbox knows its user by id, or by the localpart an application service
  is registered under, and passes over every user of that localpart
  until it learns the whole id.
- A Slack answer may be parts already written, each a message through the
  response URL held to a section's 3000 characters. A Discord one may be,
  each held to 2000, and pings no one, and a Teams one, each the block of a
  card.
- A Slack target that is `gathering_sections` answers with the sections of
  an answer, in Markdown or written, as blocks of one message, 50 at most
  with its buttons, and the rest in the next: a text of 150,000 characters
  is one message.
- A Matrix answer may be parts already written, each a body with its
  HTML beside it, sent where an answer in Markdown goes and under its
  transaction ids, to a reply read or made of the room, event and thread
  kept. Each part is held to a message's bound.
- An answer is of five messages at most, or as many as `answer_parts` of
  the target's `Limits` sets, up to 50. Slack's response URL takes five
  whatever is set.
- A command given in reply to a Matrix bot's answer presses the action
  that answer carries, once the answer is read back from the room. It is
  believed only where the inbox's own user sent it, by its whole id; one
  gone, redacted, another's or without an action presses nothing. Which
  words press is the caller's to say. A `Pressing` is made of the command
  read, or of the reply, the answer and the member the caller kept.
- The id read back is held to what a button may be given there, by the
  one rule: every id a Matrix answer carries presses, and a member that
  is no such id presses nothing.
- An ntfy topic is reached with a token or, `logged_in`, a user's name and
  password; an Apprise API with a login alone. Each ntfy notice may carry
  `tags`, 512 bytes of them at most, none that ntfy would read as two.
- ntfy, Gotify, an Apprise API and a plain webhook are reached over `https`,
  or plain `http` to this machine. An `_allowing_http` constructor of each
  takes plain `http` to any host, which shows the credential and every
  message to that network. It changes the scheme alone: the egress policy
  still refuses a private address unless the caller's own lets it through.
  No hosted vendor has one.
- A Gotify notice is Markdown, or `plain_text`, said to be `text/plain`.
- An ntfy topic is read back whole, or after the notice a cursor names,
  16 MiB at most. No notice says who posted it, so `Account::of_topic`
  finds every one, and an application knows its own by the marker on the
  link. One deleted since is left out, a line that is not read refuses the
  page, and a page the server cut says so (`truncated`).
- A Gotify server is read back with a client's token (`reading_with`),
  another than the application's a notice is posted with, which Gotify
  lets read nothing. A page is 50 notices, newest first, of every
  application (`Account::of_server`) or of the one whose id the account is
  kept under. The next page is asked for by the id this one ends at, never
  by the path the server writes.
- One notice is read back by its id as the newest that is not past it,
  since Gotify gives none by its id alone.
- An Apprise API passes a notice on to the services of the configuration
  its key names, a secret in the URL: those with any of the target's
  `tags`, told what the notice's `Tone` is. The text goes as Markdown.
- Its `404`, and the `204` of a server up to version 1.2, is `gone`, as
  nobody was notified. Its `424` is `refused` and never one to send again
  of itself: some services were notified.
- An Apprise API may be posted to at an address as it is given
  (`apprise_at`), its stateless `/notify` or a proxy's path: `title`,
  `body` and `type`, with no `format`, so the post's text goes out as it
  stands, nothing escaped. `to_services` names the services by their URLs,
  each a secret, in a sealed body.
- A plain webhook (`json_webhook`) is sent the crate's own object: `title`,
  `text` in plain text, `link`, `time`, `marker` and `route`, and a later
  message its `text` alone. It is bounded by the caller's limits alone, and
  signed by nothing. It may carry a bearer's token or a login beside its
  URL.
- A `Payload` is a JSON body the caller writes, sent to such a webhook byte
  for byte by `request_json`. It is made of a value, whose texts are
  escaped, or of JSON already written, held to 1 MiB, 64 deep, no key twice
  and no byte order mark (`bad_payload`). A refusal that is `transient` may
  be sent again, and a receiver that took it before it failed is told twice.
- What a refusal says is a message of the crate's catalog, and
  `Says::said(&error)` is its id with its arguments. The vendor's own code and
  the scopes it names are private arguments, and its words are in none:
  `Error::said` holds those.
- Vectors under `vectors/chat/`, from each vendor's pages and answers.
