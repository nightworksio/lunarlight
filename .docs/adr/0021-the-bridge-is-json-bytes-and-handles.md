# ADR-0021: Hosts that cannot call Rust share one surface of JSON, bytes and handles

**Status:** Accepted
**Date:** 2027-01-01

## Context

The engines are reached from C, a JavaScript module, a WIT component, Python,
Go, Swift and the JVM. What each can be handed differs: pointers and lengths,
strings, lists, a garbage collector or none. What an engine takes does not
differ.

Two things do not cross easily. An engine may ask a port that only the host
can answer, and a C caller or a module with no imports cannot be called back.
And a credential that crosses as text is a string of the host, which nothing
can keep from being printed.

[ADR-0017](0017-an-extension-calls-the-typed-crate.md) says which bindings are
over the bridge. This says what the bridge is.

## Decision

1. **`lunarlight-bridge` is one surface, and a binding is glue over it.** An
   operation takes its request as JSON, with bytes beside it where the engine
   reads bytes, and answers JSON, bytes, a number or an object.

2. **What is worth keeping is a handle:** a redactor made once from its rules,
   a message read once. The host's package frees it, by its collector where
   the host has one.

3. **A credential crosses as a secret handle, both ways.** The request's JSON
   names it by its place in the call's list of secrets, and one an engine makes
   is answered beside the JSON.

4. **A port only the host can answer is asked in a loop.** The operation
   answers a question, the host asks its port and hands the answer back, until
   the operation is done. A host that can be called back runs the same loop.

5. **A host's value is never read in the bridge.** Each language's package
   builds its typed values from what it is answered, in one place.

6. **A failure is its kind, its message and its detail,** of which the kind is
   the vectors' ([ADR-0003](0003-one-answer-in-three-languages.md)).

## Alternatives

**A typed binding for each language, by a generator for each.** wasm-bindgen,
PyO3, UniFFI and cgo each make one. It lost because every component would be
written once for each, and an answer could differ in each of them.

**A binary format in place of JSON.** It would be smaller and faster to read.
It lost because every host reads JSON already, because a request can be read by
whoever looks for a fault, and because what is large crosses as bytes.

**A callback for a port.** It is the natural form in C and in Python. It lost
because the module and the WIT world have hosts that cannot be called into, so
there would be two forms, and the loop serves both.

**A credential as text, and a promise not to log it.** It lost to AGENTS.md's
rule 3: nothing holds a promise.

## Consequences

**A component is carried to seven kinds of host by one piece of glue** and a
package's types for each.

**A call costs a JSON text written and read on each side.** For an engine whose
calls are small and many, a twin in the language is the better carrier, and
[ADR-0007](0007-rust-only-components-and-twins.md) says when there is one.

**An operation that asks may run more than once.** One that undoes nothing is
run again with the answers so far, so its engine reads and changes nothing
outside the call.

## Related

- [ADR-0016](0016-the-jvm-runs-the-engines-as-bytecode.md): how the JVM runs it
- [ADR-0017](0017-an-extension-calls-the-typed-crate.md): which bindings do not
  use it
- `bindings/bridge/README.md`, which describes the surface
