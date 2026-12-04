# Security policy

## Reporting a vulnerability

Report it privately, through GitHub:
[Report a vulnerability](https://github.com/nightworksio/lunarlight/security/advisories/new)
on this repository's *Security* tab. Where you cannot use GitHub, email
<info@nightworks.io>.

Do not open a public issue or pull request for a vulnerability.

## What happens next

- Your report is acknowledged within three working days.
- A fix is published as a GitHub security advisory, with a CVE.

## Supported versions

The latest minor release of the current major version gets security fixes.
Once a new major version is released, the previous major's last minor gets
security fixes for six months.

No version is tagged yet; the first release is 0.1.0. Until it is tagged, a
fix lands on `main`, and a project that pins Lunarlight by commit takes it by
moving its pin.

## Scope

In scope is what this repository ships:

- every crate in this workspace;
- the PHP extension and the Composer packages, once they exist;
- the WebAssembly build and the npm packages, once they exist;
- **a secret that gets out**: a value held in a `Secret` or a `SecretText`
  that reaches a `Debug` or `Display` output, a serialisation nobody asked to
  expose, a log line, an error or a recorded cassette;
- **a credential the redactor misses** that one of its documented rules
  should have caught, a secret split across two chunks of a stream included;
- **a forged webhook that verifies**, a replayed one that is accepted, or a
  comparison that is not constant-time;
- **a request that reaches the inside of the network** through `egress`: an
  internal address, a spelling of one, or a redirect to one that the outward
  check lets through, and a pinned client that trusts another certificate;
- **a statement file that harms its reader**: entity expansion, a size
  ceiling that does not hold, or input that makes a reader panic or hang;
- **two implementations that disagree** on a security decision, where the
  Rust, PHP and TypeScript engines give different answers to the same input.

A vulnerability in a dependency belongs to that project. Where Lunarlight's
use of it is what makes it exploitable, report it here.
