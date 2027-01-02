# @nightworksio/lunarlight-gateway

Discord's Gateway and Slack's Socket Mode as sessions that do no I/O: the
greeting, the heartbeat, acknowledgements, resuming, reconnecting after a
wait, and the close codes that end a session, with the WebSocket, the timer
and the HTTP client left to the caller.

It holds each session as the Rust crate `lunarlight-gateway` does, and the
shared vectors in `vectors/gateway` hold both to that. It needs
`@nightworksio/lunarlight-backoff`, `-bytes`, `-json` and `-secret`, and
nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { Secret } from '@nightworksio/lunarlight-secret';
import { discord } from '@nightworksio/lunarlight-gateway';

const session = new discord.Session(
    Secret.of(env.DISCORD_TOKEN),
    new discord.Identify(1 << 9).properties('linux', 'my-bot', 'my-bot'),
);
const act = (effects: discord.Effect[]) => {
    for (const effect of effects) {
        // `connect`: open a WebSocket at `effect.url`; `send`: send
        // `effect.frame.expose()`; `close`: close it with `effect.code`;
        // `dispatch`: an event; `stop`: reconnecting cannot help.
    }
};
act(session.start(new Date()));
// Each text frame: act(session.received(new Date(), text));
// Each end: act(session.closed(new Date(), code));
// At session.deadline(): act(session.tick(new Date()));
```

- `discord.Session` identifies with the bot's token, beats at the interval
  Discord's greeting names, the first beat at a random share of it,
  reconnects where a beat goes unacknowledged or Discord asks, resumes where
  Discord allows it and at the address Discord named for it, under the
  session's domains alone, identifies afresh where it does not, and stops on
  the close codes reconnecting cannot help. `send` holds what the caller
  sends to Discord's rate limit, with room kept for the beats.
  `resumable()` hands over what another process needs to take the session
  up with `Session.resumeFrom`, after `suspend()` closed it and kept it on
  Discord's side. Its session id is a `Secret`, and its string, its JSON
  and what Node's inspector prints show it redacted.
- A caller that keeps the time itself makes the session with
  `new discord.Settings().callerWaits()`: each loss is told with no wait,
  and the session connects when it is next ticked. `beatEvery()` says how
  often the connection beats and `takenUp()` whether Discord took the
  session up on it.
- `slack.Session` hands out the request for `apps.connections.open`, with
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
  `GatewayError` has the `kind` it has in every language, and never quotes
  the frame.

Every token is a `Secret` and every frame that carries one a `SecretText`;
an event's data and an envelope's payload are shown by their length alone.
Times are `Date`s and waits milliseconds. A count past 2^53 − 1 in a frame,
which a number cannot hold exactly, is read as no count. This package is
TypeScript alone: a session is a few comparisons for each frame, and the
wasm module does not carry it.

## What is the crate's alone

- `discord::Driven` and `slack::Driven`, which open the sockets and wait for a
  session, and the `Handler` each serves with the `Flow` it answers. Here the
  caller carries out each effect with its runtime's `WebSocket` and timer.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
