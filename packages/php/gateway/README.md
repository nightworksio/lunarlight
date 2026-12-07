# nightworksio/lunarlight-gateway

Discord's Gateway and Slack's Socket Mode as sessions that do no I/O: the
greeting, the heartbeat, acknowledgements, resuming, reconnecting after a
wait, and the close codes that end a session, with the WebSocket, the timer
and the HTTP client left to the caller. It holds each session as the Rust
crate `lunarlight-gateway` does, and the shared vectors in `vectors/gateway`
hold both to that. It needs `nightworksio/lunarlight-backoff`, `-bytes` and
`-secret`.

```php
use Lunarlight\Gateway\Discord\Act;
use Lunarlight\Gateway\Discord\Identify;
use Lunarlight\Gateway\Discord\Session;
use Lunarlight\Secret\Secret;

$session = new Session(
    Secret::named('DISCORD_TOKEN', $token),
    Identify::of(1 << 9)->properties('linux', 'my-bot', 'my-bot'),
);
$act = function (array $effects): void {
    foreach ($effects as $effect) {
        match ($effect->act) {
            // Open a WebSocket at $effect->url; send $effect->frame->expose();
            // close it with $effect->code; an event; reconnecting cannot help.
            Act::Connect, Act::Send, Act::Close, Act::Dispatch, Act::Stop => null,
        };
    }
};
$act($session->start(new DateTimeImmutable()));
// Each text frame: $act($session->received(new DateTimeImmutable(), $text));
// Each end: $act($session->closed(new DateTimeImmutable(), $code));
// At $session->deadline(): $act($session->tick(new DateTimeImmutable()));
```

- `Discord\Session` identifies with the bot's token, beats at the interval
  Discord's greeting names, the first beat at a random share of it,
  reconnects where a beat goes unacknowledged or Discord asks, resumes where
  Discord allows it and at the address Discord named for it, under the
  session's domains alone, identifies afresh where it does not, and stops on
  the close codes reconnecting cannot help. `send` holds what the caller
  sends to Discord's rate limit, with room kept for the beats.
  `resumable()` hands over what another process needs to take the session
  up with `Session::resumeFrom`, after `suspend()` closed it and kept it on
  Discord's side. Its session id is a `Secret`: its string, its JSON and a
  dump of it show it redacted, and it is not serialised.
- `Slack\Session` hands out the request for `apps.connections.open`, with
  the app-level token as its bearer, for any client to send, connects at
  the address Slack answers with where it is under the session's domains,
  hands over each envelope to `acknowledge`, opens the next connection
  before Slack ends the one it holds and switches over once Slack greets
  it, acknowledging over the new one an envelope the old one carried, waits
  as Slack's rate limit says, and stops where Slack refuses the token or
  Socket Mode is turned off.
- Each session waits before it connects again as a `Backoff` says, a second
  doubled to a minute and spread by a draw, and gives up on a connection the
  platform has not greeted in time. A frame is read as one JSON object
  within its `Limits`, and one that names a member twice is refused. A
  `GatewayError` has the `kind()` it has in every language, and never
  quotes the frame.

Every token is a `Secret` and every frame that carries one a `SecretText`;
an event's data and an envelope's payload are shown by their length alone.
Times are told as any `DateTimeInterface` and named as `DateTimeImmutable`,
to the microsecond, and waits are milliseconds. A count in a frame past
2^63 − 1, which an int cannot hold, is read as no count. An address is read
as `lunarlight-http`'s `Url` reads it: a host in another script is mapped by
the tables of UTS 46 where ext-intl is loaded and refused where it is not,
so the answer for such a host depends on the machine. This package is PHP alone: a session is a few comparisons for each
frame, which crossing into an extension would cost more than.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
