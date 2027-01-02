# @nightworksio/lunarlight-socket

A WebSocket's values, read and written as the Rust crate `lunarlight-socket`
does them: frames a client or a server reads within bounds, the frames each
writes, close codes, a handshake and where its URL leads, and a dial. It
opens no connection: a Worker's `WebSocket` is the host's, and a server
that frames its own bytes takes these.

It needs `@nightworksio/lunarlight-shared`, `-http`, `-ip` and `-secret`, and
nothing of Node's: it runs in a Worker as it does in Node.

```ts
import {
    type Arrived,
    FrameError,
    Frames,
    frame,
    Handshake,
} from '@nightworksio/lunarlight-socket';

const frames = new Frames(); // a client's reader of a server's frames
const arrived: Arrived[] = [];
try {
    frames.feed(chunk, arrived);
} catch (error) {
    if (error instanceof FrameError) {
        error.kind; // too_long
        error.code; // 1009, the code to close with
    }
}
frame('text', utf8('hello'), crypto.getRandomValues(new Uint8Array(4)));

const handshake = new Handshake(secretUrl).header('Authorization', token).protocol('v1');
handshake.unsendable(); // why it cannot be sent, or undefined
```

## What it holds

- `Frames` reads frames fed in any chunks. Every split of the same bytes
  gives the same messages and the same refusal. `Frames.fromClient()`
  reads a client's masked frames, and the reader of a server's frames
  refuses a mask.
- Text is checked for UTF-8 as it arrives. A message longer than the
  bound, 16 MiB by default (`MESSAGE`), is refused with `too_long`.
- `frame` writes a client's masked frame and `unmasked` a server's. A
  control frame's payload is at most `MOST_CONTROL_BYTES`,
  125 bytes.
- `sendable` says which close codes may be sent, and `closing` writes a
  close's payload.
- `Handshake` holds the URL and the headers' values as `SecretText`.
  `unsendable()` says why it cannot be sent: a header that is no header,
  a sub-protocol that is no token, or a secret over cleartext.
- A secret bound to hosts is sent to no other: `misdirected()` names the
  secret and the host, and `unsendable()` refuses the handshake.
- `place()` reads where the URL leads, or throws `NotASocket`, and
  `web()` gives the `https:` URL beside it.
- `Dial` says where a connection goes and whether it opens with TLS, or
  throws `NotADial`. `writing()` tells it a secret its protocol writes
  once it is open, and `misdirects()` names the first that may not go
  there. `misdirected()` asks that of a secret learned of later.

## Secrets

Neither an inspector nor `JSON.stringify` shows a handshake's URL or a
header's value. A refusal holds no part of the text it refused. The
answers are those of `vectors/socket/`.

## What is the crate's alone

- The ports `Dialer`, `Stream`, `WebSockets` and `WebSocket`, and `Guarded`,
  which holds a connection to its dial: an adapter of a Rust host implements
  them. A client here opens the runtime's own `WebSocket` or socket at what a
  `Handshake` or a `Dial` says, once it says that it may.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
