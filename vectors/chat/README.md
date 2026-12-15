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
messages on it, each with the marker a post carried. `interaction/<vendor>/…`
checks a command or a press a chat sends in as `lunarlight-webhook` checks
a delivery, reads it and writes the body it is answered with at once, and
`reply/<vendor>/…` writes the requests its answer is. `call/<vendor>/…`
is each request past these, its `input` naming its `call`, as the head of
the module of `crates/lunarlight-chat/tests/vectors/` that answers it
says: `permalink` asks Slack for the link to a message posted, and reads
it. A case named
`documented-…`, or `published-…`, is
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
| Slack | `team_id` on every Web API call of an app installed across an Enterprise Grid organization, and `chat.getPermalink` | [chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage/); [chat.getPermalink](https://docs.slack.dev/reference/methods/chat.getPermalink/) |
| Slack | the scopes a token lacks, named as `needed` beside `missing_scope` | [chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage/), its errors |
| Discord, Matrix, Mastodon, Microsoft Teams, ntfy, Gotify | the vendor's own sentence for a refusal: Discord's `message`, the `error` of Matrix, Mastodon and ntfy, the Bot Framework's `error.message`, Gotify's `errorDescription` | [Error messages](https://discord.com/developers/docs/reference#error-messages); [Standard error response](https://spec.matrix.org/latest/client-server-api/#standard-error-response); [Error](https://docs.joinmastodon.org/entities/Error/); [ErrorResponse](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-api-reference?view=azure-bot-service-4.0#errorresponse-object); [Limitations](https://docs.ntfy.sh/publish/#limitations); [API](https://gotify.net/api-docs) |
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
| Slack | a slash command and a press of a button, signed with the app's signing secret, each answered through its response URL | [Verifying requests from Slack](https://docs.slack.dev/authentication/verifying-requests-from-slack); [Slash commands](https://docs.slack.dev/interactivity/implementing-slash-commands); [block_actions](https://docs.slack.dev/reference/interaction-payloads/block_actions-payload); [Message responses](https://docs.slack.dev/interactivity/handling-user-interaction#message_responses) |
| Discord | an interaction signed with Ed25519, its ping, a command with its subcommands and options, a press, and the deferred answer edited through the interaction's webhook | [Receiving and responding](https://discord.com/developers/docs/interactions/receiving-and-responding); [Application command options](https://discord.com/developers/docs/interactions/application-commands#application-command-object-application-command-option-structure) |
| Matrix | a transaction pushed to an application service with its token, and an answer as `m.notice` in reply | [Application service API](https://spec.matrix.org/latest/application-service-api/#put_matrixappv1transactionstxnid); [m.notice](https://spec.matrix.org/latest/client-server-api/#mnotice); [Rich replies](https://spec.matrix.org/latest/client-server-api/#rich-replies) |
| Microsoft Teams | an activity's token from the Bot Framework, its `serviceurl` claim, in lower case as the Bot Connector writes it (one spelt `serviceUrl` vouches for no service), and the endorsement of its key, a message to the bot, a press of a card's `Action.Execute`, and a reply to the activity | [Authenticate requests from the Bot Connector service](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication); [Universal actions](https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model); [Reply to activity](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-send-and-receive-messages) |
| Matrix | sending `m.room.message` under a transaction id, threads, mentions, and an event's 65,536 bytes | [Client-server API](https://spec.matrix.org/latest/client-server-api/) |
| Mastodon | posting a status, its options, `in_reply_to_id` and `Idempotency-Key` | [statuses](https://docs.joinmastodon.org/methods/statuses/#create) |
| Mastodon | 500 characters, each web address counted as 23 | [instance](https://docs.joinmastodon.org/methods/instance/#v2), `configuration.statuses` |
| ntfy | publishing as JSON, the topic in the body, `click`, `priority` and an access token | [Publish as JSON](https://docs.ntfy.sh/publish/#publish-as-json); [Message priority](https://docs.ntfy.sh/publish/#message-priority); [Access tokens](https://docs.ntfy.sh/publish/#access-tokens) |
| ntfy | 4096 bytes of a message, and the codes of its errors | [Message limits](https://docs.ntfy.sh/config/#message-limits); [Limitations](https://docs.ntfy.sh/publish/#limitations) |
| Gotify | posting a message with `X-Gotify-Key`, its priority and its answer | [Push messages](https://gotify.net/docs/pushmsg); [API](https://gotify.net/api-docs) |
| Gotify | the message shown as Markdown, and the link a notice opens | [Message extras](https://gotify.net/docs/msgextras) |
