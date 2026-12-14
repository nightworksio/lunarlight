# The `chat` vectors

A post written as the requests each vendor takes, and each vendor's answer
read, as `lunarlight-chat` writes and reads them, held in every language
that answers them. The shapes of `input` and `expect` are written at the
head of `crates/lunarlight-chat/tests/vectors.rs`.

`post/<vendor>/…` cuts a post and writes the request for each of its
messages, each with the ids the vendor answered the messages before it
with; `answer/<vendor>/…` reads one answer. `act/<vendor>/…` writes the
request that edits, deletes, pins or unpins a message posted, and
`done/<vendor>/…` reads its answer, where a message already as asked is
done; `pins/<vendor>/…` reads and writes a Matrix room's pinned events.
`whoami/<vendor>/…` asks who a target posts as, and `history/<vendor>/…`
asks for a page of the channel's history and reads the account's own
messages on it, each with the marker a post carried. A case named `documented-…` is
the example the vendor's own page gives. The others are the answers the
vendors were seen to give, and posts that hold each limit, written so that
a small text crosses it where the case lowers the vendor's own bound.
Where a vendor changes what it takes or answers, its page is the source of
truth, and the vectors and every implementation follow it together.

| Vendor | What | Where the vendor documents it |
|--------|------|-------------------------------|
| Slack | an incoming webhook, its `ok`, and the words it refuses with | [Sending messages using incoming webhooks](https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/) |
| Slack | `chat.postMessage`, its answer, `thread_ts`, the unfurling turned off, and its errors | [chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage/) |
| Slack | 150 characters of a header, 3000 of a section, 50 blocks | [Header block](https://docs.slack.dev/reference/block-kit/blocks/header-block/); [Section block](https://docs.slack.dev/reference/block-kit/blocks/section-block/); [Blocks](https://docs.slack.dev/reference/block-kit/blocks/) |
| Discord | executing a webhook with `wait=true`, and a bot's message with its nonce | [Execute Webhook](https://discord.com/developers/docs/resources/webhook#execute-webhook); [Create Message](https://discord.com/developers/docs/resources/message#create-message) |
| Discord | 256 characters of an embed's title, 4096 of its description, 6000 together, 2000 of a message's content | [Embed limits](https://discord.com/developers/docs/resources/message#embed-object-embed-limits) |
| Discord | `allowed_mentions` with `parse` empty | [Allowed mentions](https://discord.com/developers/docs/resources/message#allowed-mentions-object) |
| Discord | the error codes and a rate limit's `retry_after` | [JSON error codes](https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes); [Rate limits](https://discord.com/developers/docs/topics/rate-limits) |
| Microsoft Teams | a Workflows webhook, its Adaptive Card and its 28 KB | [Create an Incoming Webhook](https://learn.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook); [Format cards](https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format) |
| Microsoft Teams | a bot's activity posted to its conversation, its 80 KB counted as UTF-16, and its status codes | [Send and receive messages](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-send-and-receive-messages?view=azure-bot-service-4.0); [Format your bot messages](https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/format-your-bot-messages); [Status codes from bot conversational APIs](https://learn.microsoft.com/en-us/microsoftteams/platform/bots/build-conversational-capability#status-codes-from-bot-conversational-apis) |
| Slack | `chat.update`, `chat.delete`, `pins.add` and `pins.remove`, and the words they refuse with | [chat.update](https://docs.slack.dev/reference/methods/chat.update/); [chat.delete](https://docs.slack.dev/reference/methods/chat.delete/); [pins.add](https://docs.slack.dev/reference/methods/pins.add/); [pins.remove](https://docs.slack.dev/reference/methods/pins.remove/) |
| Discord | a message edited, deleted, pinned and unpinned, by a bot and through a webhook in its thread | [Edit Message](https://discord.com/developers/docs/resources/message#edit-message); [Delete Message](https://discord.com/developers/docs/resources/message#delete-message); [Pin Message](https://discord.com/developers/docs/resources/message#pin-message); [Edit Webhook Message](https://discord.com/developers/docs/resources/webhook#edit-webhook-message) |
| Microsoft Teams | a bot's activity updated and deleted | [Update and delete messages](https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/update-and-delete-bot-messages) |
| Matrix | an edit as `m.replace` with its fallback, a redaction, and `m.room.pinned_events` | [Event replacements](https://spec.matrix.org/latest/client-server-api/#event-replacements); [Redactions](https://spec.matrix.org/latest/client-server-api/#redactions); [m.room.pinned_events](https://spec.matrix.org/latest/client-server-api/#mroompinned_events) |
| Mastodon | a status edited, deleted, pinned and unpinned | [statuses](https://docs.joinmastodon.org/methods/statuses/#edit) |
| Slack | a marker in a message's metadata, `auth.test`'s `bot_id`, and `conversations.history` with its metadata, its pins and its cursor | [Message metadata](https://docs.slack.dev/messaging/message-metadata/); [auth.test](https://docs.slack.dev/reference/methods/auth.test/); [conversations.history](https://docs.slack.dev/reference/methods/conversations.history/) |
| Discord | the bot's own user, and a channel's messages before one | [Get Current User](https://discord.com/developers/docs/resources/user#get-current-user); [Get Channel Messages](https://discord.com/developers/docs/resources/message#get-channel-messages) |
| Matrix | `whoami`, and a room's messages read backwards from a token | [whoami](https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3accountwhoami); [Room messages](https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomidmessages) |
| Mastodon | the account a token is, and its own statuses, none of them a boost | [verify_credentials](https://docs.joinmastodon.org/methods/accounts/#verify_credentials); [statuses](https://docs.joinmastodon.org/methods/accounts/#statuses) |
| Matrix | sending `m.room.message` under a transaction id, threads, mentions, and an event's 65,536 bytes | [Client-server API](https://spec.matrix.org/latest/client-server-api/) |
| Mastodon | posting a status, its options, `in_reply_to_id` and `Idempotency-Key` | [statuses](https://docs.joinmastodon.org/methods/statuses/#create) |
| Mastodon | 500 characters, each web address counted as 23 | [instance](https://docs.joinmastodon.org/methods/instance/#v2), `configuration.statuses` |
| ntfy | publishing as JSON, the topic in the body, `click`, `priority` and an access token | [Publish as JSON](https://docs.ntfy.sh/publish/#publish-as-json); [Message priority](https://docs.ntfy.sh/publish/#message-priority); [Access tokens](https://docs.ntfy.sh/publish/#access-tokens) |
| ntfy | 4096 bytes of a message, and the codes of its errors | [Message limits](https://docs.ntfy.sh/config/#message-limits); [Limitations](https://docs.ntfy.sh/publish/#limitations) |
| Gotify | posting a message with `X-Gotify-Key`, its priority and its answer | [Push messages](https://gotify.net/docs/pushmsg); [API](https://gotify.net/api-docs) |
| Gotify | the message shown as Markdown, and the link a notice opens | [Message extras](https://gotify.net/docs/msgextras) |
