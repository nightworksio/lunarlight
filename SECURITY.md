# Security policy

## Reporting a vulnerability

Report it privately, through GitHub:
[Report a vulnerability](https://github.com/nightworksio/lunarlight/security/advisories/new)
on this repository's *Security* tab. Where you cannot use GitHub, email
<info@nightworks.io>.

Do not open a public issue or pull request for a vulnerability.

## What happens next

- You get a first answer within 14 days.
- A report that holds is fixed, and the fix is released as a patch of the
  supported version, in every language at once.
- It is published as a GitHub security advisory, and a CVE is requested for
  it from GitHub.

## Supported versions

While the version is 0.x, the newest minor release gets security fixes.
Every package of every language has that one version, so moving to it is one
step for all of them.

From 1.0 on, the newest minor release of the current major gets them. Once a
new major is released, the last minor of the one before gets them for six
months more.

## Scope

In scope is what this repository ships:

- every crate, the PHP extension and the Composer package, the npm, Python,
  Go, Swift and JVM packages, the C ABI and the WebAssembly builds;
- **a secret that gets out**: a value held in a `Secret` or a `SecretText`
  that reaches a `Debug` or `Display` output, a serialisation nobody asked to
  expose, a log line, an error or a recorded cassette;
- **a credential the redactor misses** that one of its documented rules
  should have caught, a secret split across two chunks of a stream included;
- **a forged webhook that verifies**, a replayed one that `once` accepts, or
  a comparison whose time says where two values differ;
- **a request that reaches the inside of the network** through `egress`: an
  internal address, a spelling of one, or a redirect to one that the outward
  check lets through, and a pinned client that trusts another certificate;
- **a statement file that harms its reader**: entity expansion, a size
  ceiling that does not hold, or input that makes a reader panic or hang;
- **two implementations that disagree** on a security decision, where two
  languages give different answers to the same input.

A vulnerability in a dependency belongs to that project. Where Lunarlight's
use of it is what makes it exploitable, report it here.

## What it does not do

These are how it works, and no vulnerability by themselves.

- **Verifying a webhook does not refuse a replay.** `once` does, over a store
  you hand it. A vendor that signs no time, such as GitHub, Shopify or
  Mollie, sends a delivery that verifies for as long as its key is used.
- **PHP's PSR-15 middleware, `VerifyWebhook`, verifies and no more.** It never
  calls `once`, and reads the whole body before it checks it. Bound the body
  in the web server, and call `once` on the `Verified` it hands your handler.
- **Some clients judge a host by its name alone.** Where the platform
  resolves names itself, as `fetch`, Cloudflare Workers, `wasi:http` and
  Fastly do, an address a name resolves to is never seen. A public name that
  points at an internal address passes there. The native clients judge every
  address before they connect.
- **A comparison in TypeScript reads every byte, whatever it finds.** What a
  JavaScript engine makes of that code is not ours to promise.
- **Nobody outside the project has audited it.** What its tests hold is in
  [Stability](.docs/stability.md#how-it-is-tested).
