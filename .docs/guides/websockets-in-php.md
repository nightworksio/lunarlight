# WebSockets in PHP

`ext-lunarlight` opens a WebSocket from PHP. It opens through the same
egress policy and adapter a Rust program uses, so a PHP script cannot
reach what the policy refuses ([ADR-0013](../adr/0013-a-blocking-websocket-in-the-extension.md)).

## Opening a socket

A `Lunarlight\Socket\Handshake` says where the socket opens and what it
asks for. A `Lunarlight\Egress\Policy` says where a connection may lead.
`Lunarlight\Egress\WebSocket::open()` takes both and answers an open
socket.

<!-- from: bindings/php/tests/EgressWebSocketTest.php -->

```php
$handshake = new Handshake($server->url('/live'));
$policy = new Policy()->outward(Outward::InternalAllowed)->idle(30_000);
$socket = WebSocket::open($handshake, $policy);
```

The example opens to a server of the test on loopback, so its policy
allows internal addresses. A service on the internet is opened under
`new Policy()`, or with no policy at all.

Without a policy, the standard one holds: the internet alone, directly,
on the word of the public authorities. A name is looked up once, and the
connection goes to the address that was judged.

## Sending and receiving

`send()` sends a text message, and `sendBinary()` a binary one. A text
may be a `Secret` or a `SecretText`, which is sent as its value.

`receive()` answers a `Lunarlight\Socket\Received`, or `null` where
nothing arrived in the time it waited. A time limit or a signal's
handler cuts a wait short within 100 ms, and the receive answers `null`.
Its `kind` is `Text`, `Binary`, `Heard` or `Closed`.

<!-- from: bindings/php/tests/EgressWebSocketTest.php -->

```php
$socket->send('{"op":"subscribe"}');
while (($received = $socket->receive(1_000)) !== null) {
    if ($received->kind === ReceivedKind::Closed) {
        break;
    }
    $messages[] = $received->data();
}
$socket->close();
```

A ping from the other side is answered by the socket itself. `ping()`
sends one, and its pong arrives as `Heard`.

## Blocking, and how long

Every call blocks until it is done, as PHP waits where it calls. Opening
is held to the policy's `connect`, once over the lookup of its name and
all that follows. A send, a ping and a close are held to its `idle`.

A receive waits as long as its caller says, or the policy's `idle`. A
receive that gives up loses nothing, and the socket stays open.

A send that passes the `idle` throws a `Lunarlight\Http\HttpError` whose
`unanswered` is `TimedOut`. The message may still arrive, as what was written
of it is finished first, so the same one sent again may come twice.

## What is refused

The policy refuses an internal address before anything is dialled:
loopback, a private range and a name that leads to one. The refusal is an
`HttpError` whose `unanswered` is `Refused`.

A policy that no socket can be opened under throws a
`Lunarlight\Egress\BuildError` with its `reason`. One example is a policy
that leaves names unchecked.

A server on the same machine is reached under a policy that allows it:
`new Policy()->outward(Outward::InternalAllowed)`. A URL anybody else may
choose must never be opened under that policy.

## Nothing prints a secret

A dump of a socket shows its URL with each secret in it redacted, and
what else reads as a credential withheld. A dump of a `Received` shows
its kind, its length and a close's code, never what it carried.

A policy's proxy URL and an identity's key are never shown either. A
refusal names what is wrong and where, never what the URL says.

## The values alone

`Lunarlight\Socket\Frames`, `Frame` and `Close` read and write the frames
of RFC 6455 with no connection at all. A server written in PHP can read
a client's masked frames with `Frames::fromClient()`.

The same values are in TypeScript as `@nightworksio/lunarlight-socket`,
and every language passes the vectors under `vectors/socket/`.
