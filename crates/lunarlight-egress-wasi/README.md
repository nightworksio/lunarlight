# lunarlight-egress-wasi

Layer 3, edges, runtime adapter: the egress policy carried out with the
outgoing handler of `wasi:http`.

`client` is an `Http` that checks
every request against a `Policy` before it is
sent. It exists on `wasm32-wasip2`, and sends through the host's `wasi:http`,
so it runs on any host of components that has one. Anywhere else this crate
is empty.

It is a `StreamedHttp` too: a body is read as it arrives under the same
policy, the component waiting in the host for each piece as it is asked for,
and a whole body is a streamed one read to its end.

## What cannot be kept here

The host looks names up, trusts certificates and connects by its own rules.
So:

- **A name that leads inward is not caught.** Only the host a URL spells is
  judged, and a policy has to say that this is enough, with
  `Outward::NamesUnchecked`. Beneath
  it stands the host's own rule, where it keeps one, of the hosts a
  component may reach. A component that sends to URLs anybody else may
  choose needs one that leaves out what is internal, the host's own names
  for its components among it.
- A policy with pins, further roots or a proxy is refused, and so is a
  request held to addresses.
- The host may not time how long a connection takes to open. It is then part
  of the whole, which is kept to the end of the body.
- A request blocks the component until it is answered, so nothing gives up
  one that follows redirects as a whole: a policy with a
  `deadline` is refused.

## Waiting

A component's executors each wait in a way of their own, and a wait made for
one fails under another. This one is made under none: the component waits in
the host until there is an answer. It runs under every executor, and
requests that are awaited together are sent one after the other.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
