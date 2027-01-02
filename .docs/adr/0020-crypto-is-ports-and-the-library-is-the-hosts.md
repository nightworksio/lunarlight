# ADR-0020: What needs a cryptographic library is a port, and what has one answer is computed in the core

**Status:** Accepted
**Date:** 2027-01-01

## Context

Signing, sealing and agreeing on a key need a library, and no one library fits
every host. AWS-LC builds C and for no wasm target. A Worker has WebCrypto in
its runtime, and a second implementation would be weight for nothing. A
company may be held to a validated module.

A hash needs a library too, but it has one answer wherever it is computed, it
takes no key and it waits for nothing. Behind a port it would make every
function that names a value by its digest wait.

## Decision

1. **`crypto` holds the values and the ports:** the algorithms, the keys read
   from each form and checked, JWS, certificates, and the ports `Signer`,
   `Verifier`, `Sealer`, `BoxSealer`, `KeyAgreement` and `PushSealer`.

2. **Three adapters carry the ports out.** `crypto-rustcrypto` is Rust alone
   and builds everywhere. `crypto-native` is ring or aws-lc-rs, each behind a
   feature. `crypto-webcrypto` is the JavaScript host's own.

3. **What has one answer for its input is computed in the core:** a hash, an
   HMAC, and a password's hash for its salt and its cost. Nothing else is.

4. **A key is checked before a library is asked,** in the core or by the
   adapter, so that libraries that differ in what they let pass do not differ
   here.

5. **No core crate names an adapter** but as a dev-dependency (ADR-0001). Whoever builds
   the application chooses.

6. **Every adapter answers the same vectors,** `vectors/crypto/`, and passes
   testkit's suites of the ports.

## Alternatives

**RustCrypto everywhere, with no port.** One library, one answer, no generic
parameter. It lost because a host that is held to a validated module could not
use the kit, and because a Worker would carry a library its runtime has.

**aws-lc-rs everywhere.** It is what the TLS of a native process brings
already. It lost because it builds for no wasm target.

**The hash behind a port as well.** It would leave the core without an
algorithm. It lost because every caller would then wait, and take an
implementation, for an answer that cannot differ.

**A feature of `crypto` for each library.** It lost because features add up
across a build, so one crate that turns a library on turns it on for all.

## Consequences

**Code that signs is generic over a port,** or holds its `Dyn…` twin, and
[ADR-0002](0002-ports-return-send-futures.md) says what that is.

**What one library lacks, its adapter hands to `crypto-rustcrypto`** or answers
as `unsupported`. No adapter leaves an algorithm out in silence.

**The TLS of `egress` is not chosen here.** It is rustls over aws-lc, in the
adapters that open a connection, and ring was passed over there for the older
`getrandom` and `windows-sys` it brings.

## Related

- [ADR-0002](0002-ports-return-send-futures.md): ports and their futures
- The spec of [keys, signatures and sealed values](../spec/l1-crypto.md)
