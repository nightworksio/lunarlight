# Lunarlight — specification, L2 engines of an app in the browser

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines of an app
that runs in a browser: how what a build made of it is served, and how it
asks the application behind it. None names a framework.

The others are in [L2 engines](l2.md) and the pages it names.

## L2 `lunarlight-spa` (Rust only)

- A built single-page app served from memory: a `Spa` is handed its `Page`,
  each `Asset` and the paths of the app's own, all as bytes and named one by
  one, and `Spa::site` checks it whole. `Site::answer` takes a method, a path
  and headers and answers a status, headers and bytes that are not copied, or
  nothing where the path is none of the app's. It reads no clock, no disk and
  no source of random bytes.
- **How long each is kept.** `Asset::hashed`, whose name holds its content's
  hash, is `public, max-age=31536000, immutable` (RFC 9111, RFC 8246).
  `Asset::named` and the page are `no-cache` with their `ETag`. A name that
  can hold no hash, fewer than 8 characters after its first `-`, `.` or `_`,
  is refused for a year.
- **Its paths.** Each is an `http` path template, answered with the page. Any
  other path is none of the app's, so it is the server's `404`. So is a path
  of a template with a parameter that ends as a file of the app does: a file
  of an earlier build is never answered with a page, whatever its case and
  whichever of its characters are escaped. A path is compared as it is
  written, so another spelling of a file's is no file.
- **Encodings.** Brotli and gzip are handed over made beforehand, and the one
  `Accept-Encoding` weighs most is answered, brotli before gzip where two
  weigh alike, with `Vary` on every answer of a file that has any. Each form
  has a strong `ETag` of its own, the SHA-256 of its bytes. A gzip whose
  length is not the file's is refused.
- **RFC 9110.** `HEAD` is a `GET` without its bytes, any other method `405`;
  conditions are weighed first (`304`, `412`) and then a `Range` (`206`,
  `416`), over the bytes as they are packed. The answer of a `304` tells the server
  what it stands for, `Answer::whole`: its coding, type and length, for whoever
  packs answers on their way out.

### The policy of its page

`Site` makes a Content-Security-Policy of the page itself and carries it on
every answer, with `nosniff`, a referrer policy and no framing:

- `script-src` is `'self'`, the SHA-256 of each inline script the page holds
  as it is handed over, and `'wasm-unsafe-eval'` where a file is a module of
  WebAssembly. `'unsafe-eval'` would let a text run as a script too, which is
  what an injected text needs; compiling a module does not.
- `style-src` is `'self'` and the SHA-256 of each inline style.
- A hash and not a nonce: the page is kept and asked after, and a nonce is of
  one answer. A page with a nonce would be kept by nobody.
- A script's answer carries it too, as a worker is held to the policy of its
  own script.
- `Spa::outside` names a source beside the app's own origin, by the directive
  it is for: another origin's script, or a `data:` icon. It is added to the
  policy.
- `Spa::security_headers` is handed that policy to change, for a page that
  asks another origin.

`Strict-Transport-Security` is left to the server, which knows whether the
client came over TLS.

### What refuses the app

A page that would be blank to its visitor is found before it is served. An
`Error` has a kind and what it is wrong with: a file the page loads from its
own origin and nobody gave (`missing`), a path given twice (`repeated`), an
address that is not from the root (`relative`), a `<base>` or a script or a
style in an attribute, which the policy would stop in silence (`base`,
`inline`), a type that is none (`media`), an app with no path (`pathless`).

A script, a style, an icon or an image of another origin, or of a `data:`
address, that the policy does not let in is refused as `outside`, with the
element and the address. The header as it is sent is what is read for that, so
the check and the policy say one thing however the source was named. An
address over plain HTTP is let in by none.

### The list of a build

`List` is what a build writes and `Spa::of` reads, one definition of both: the
page, and each file with its path, its media type, how long it is kept, and
the file, length and SHA-256 of each form. It is JSON of `version` 1. A list
of another version, or with a key this one does not know, is refused, and so
is a file of another length than it says.

The digests of a list are taken as they are, so a program that is started for
each request hashes nothing. Without a list, a form is hashed the first time
it is answered.

Rust only (ADR-0007): in TypeScript an app is served by the platform or by
what bundles it, and no application there asks for this. Vectors under
`vectors/spa/`: an app served and refused, and a list read.
