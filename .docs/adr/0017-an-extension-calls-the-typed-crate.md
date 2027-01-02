# ADR-0017: An extension whose classes are the language's API calls each crate's typed API

**Status:** Accepted
**Date:** 2026-12-30

## Context

`lunarlight-bridge` is the surface of JSON, bytes and secret handles that a
host reaches the engines through when it cannot call Rust: the C ABI, the
wasm module, the WIT world, and the packages layered over them in Go,
Swift, the JVM and Python. Each of those hosts writes a request, the bridge
reads it into the crate's types, calls the crate and writes the answer back.

PHP's extension is different in kind. It is Rust, it runs in PHP's process,
and its classes are the API a PHP application names: no package of PHP's
own is layered over it. Most of its components are glue over their crates,
calling the typed API and turning the answer into PHP's values directly.

Eight of them, `redact`, `webhook`, `statement`, `locale`, `messageformat`,
`cassette`, `doctor` and `trace`, are written over the bridge instead: each
call turns PHP's values into JSON, the bridge parses it, calls the crate,
writes JSON, and the extension parses that into PHP's values.

So the extension has two glue styles, and for those eight it pays for both
surfaces:

- a redactor's text and every scalar of a value cross an in-process
  boundary twice as escaped JSON, on what is usually a logging path;
- a webhook's URL, an OpenId email and a `Jwks` that may hold private keys
  are written into a request's JSON as text, against the rule that no
  credential crosses the bridge as text;
- a port only PHP can answer, an application's functions, a recorder's
  client, the store a delivery is accepted once by, is asked through the
  bridge's question loop where the typed components call PHP as the crate
  calls its port.

## Decision

1. **A binding written in Rust whose classes are the host language's API
   calls each crate's typed API.** It turns the host's values into the
   crate's types, calls the crate, and turns the crate's answer into the
   host's values, with no JSON between them. A secret stays the crate's
   secret type from the host's value to the crate. PHP's extension is such
   a binding, and every one of its components is glue over its crate.

2. **The bridge is for hosts that cannot call Rust.** The C ABI, the wasm
   module and the WIT world are layers over it, and so is the Python
   extension: its native module is a layer under the packages of Python's
   own, which build their typed values from what the bridge answers, as
   Go's, Swift's and the JVM's do over the C ABI.

3. **A port only the host can answer is called as the crate calls it.** A
   PHP callable or object that answers a port is called inside the port's
   method, through the value the call set for it on PHP's thread, and the
   port's future is polled once with `lunarlight-port`: the extension runs
   no runtime of its own for it (ADR-0013 keeps the one exception, a
   WebSocket).

4. **The answers stay the same.** The extension is held to
   `vectors/<component>/` as it always is ([ADR-0003](0003-one-answer-in-three-languages.md)),
   so a typed call answers what the bridge answered for the same request.

## Alternatives

**Route the seven typed PHP components through the bridge too.** One glue
style, and the bridge's vectors would exercise PHP's path. It lost on cost
and on secrets: every call of every component would cross JSON in one
process, and each secret a PHP class holds would have to be lent as a
handle where the crate takes the secret itself.

**Keep both styles, and say which and why.** It lost because nothing about
the eight components asks for the bridge: their crates have typed APIs as
the others do, and two styles is two hand-off surfaces per component to
keep to one answer.

## Consequences

**No JSON on PHP's hot paths.** A redactor's text, a value's fields, a
statement's model and a message's parts reach PHP from the crate's own
types.

**The extension names eight more crates.** It depends on `lunarlight-bridge`
only for the words a fault is said in, as every binding says them. The
bridge's explanations of a failure and its `refused` of each component are
for the hosts that cannot call a crate.

**The bridge's vectors do not hold the extension.** The extension's own
runners of `vectors/<component>/` do, as they hold every other component
of it.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): what a twin is held to
- [ADR-0013](0013-a-blocking-websocket-in-the-extension.md): the one runtime
  the extension runs
- SPEC 2.2 and 2.3: where the bindings stand and what each is glue over
