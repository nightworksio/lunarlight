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

### The build

`lunarlight-bundle`, a tool, makes a crate into those files and their list.
Its steps, each named where it fails with why and what to do:

1. `options`: the page, each file and the pins are read, before anything is
   compiled.
2. `tools`: `wasm-bindgen` and `wasm-opt`, each at one version. One on the
   PATH that says it is that version is taken, and is not held to the pin's
   digest; any other is downloaded, held to the SHA-256 of its pin before
   it is unpacked, and kept. With `--only-downloaded` each is taken only as
   downloaded and kept.
3. `compile`: cargo builds the crate for wasm32-unknown-unknown, small and as
   one, each path of the machine written from a neutral root. It is the
   library, a `cdylib`, or the binary that is named, and a crate without it is
   refused before anything is compiled.
4. `bind` and `shrink`: the tools run over the module.
5. `name`: each file is named by 16 hexadecimal digits of its SHA-256, and
   that name written into the glue, the stylesheets, the scripts and the page.
   In a stylesheet an address is read as CSS Syntax Level 3 has it, in quotes
   or in none, with its escapes, and against the stylesheet's path. Each is
   packed in brotli and gzip, and kept so where that is smaller. A path with a
   part that begins with a dot is refused, but below `/.well-known/`
   (RFC 8615).
6. `check`: `Spa::of` reads the list and the files as a server does, so what
   it would refuse is never written. A source of another origin is the
   application's to name, so that alone is left to its start.
7. `budget`: the smallest form of the module, which a visitor downloads, is
   held to the bytes the caller gives.
8. `write`: the files, the list and `files.rs`, which embeds them. Only what a
   build before wrote is taken out or written over. A directory or a file of
   somebody's is refused, and so is a link below the directory, all before
   anything is changed. A build stopped half way says what it may have
   written, and the next takes its place.

The app starts by a file of the build, `/<name>.js`, which awaits the glue and
hands on what it exports. The page names it by `src`, so `script-src` needs no
hash and no nonce, whoever sets the policy. An inline script that names a
script of the build is refused. The scripts and the module are beside the page
or below one path the caller names, and each names the one beside it.

A browser learns of the glue from the start, so the start costs one round trip
over an inline script that names the glue. Measured in Chrome over an app with
one snippet, from the page's answer to the app's first line, the median of 11:

| The page has | started inline | started by the file |
|---|---|---|
| neither fetched ahead, at 100 ms a request | 316 ms | 417 ms |
| the glue ahead, by `modulepreload` | | 314 ms |
| the glue and the module ahead | 212 ms | 212 ms |

At 50 and 200 ms it is one request's time as well, and with none it is not
seen. So a page that is to start soon names both.

The same crate and files are the same bytes: nothing of the time or the
machine is written, and what packs in brotli is a library the lock file pins.
`vectors/spa/list/a-build-of-a-crate.json` is a list this tool writes and a
server reads. CI builds a small crate with the real tools, in two directories,
to the same bytes, runs its module, serves it from a Moth application, and
holds each platform's archive to its pin.

`built.sh` opens such an app in Chrome under the policy it is served with: as a
library, with its scripts below a path, and as a binary. It starts and answers
a key, each file is fetched once, and the browser's console has nothing in it.

It is a tool and no component: it starts programs, which no core crate does.
Only it names a writer of brotli, and nothing names it.

## L2 `lunarlight-client` (Rust only)

- What an application's page asks its own API, over `http`'s `Http` port: a
  `Client` holds one address (`Base`), and an `Ask` is one question, its
  method, its path below the address, its query, its JSON body and what its
  answer is read as. A path that a client would resolve to another, or that
  leaves the address, is never asked.
- **What is read.** `reads::<T>()` reads any success as JSON of `T`, an empty
  body as `null`. `or::<D>(409)` reads one status more, as an answer: the
  types say so, and it comes back as `Either::Other`. Each further status is
  one more `or`. This is `declines` of
  [an operation](l2-contract.md), so a client written from a contract and a
  question written by hand agree.
- **A problem is a failure on any status**, told by its media type,
  `application/problem+json`, and read back as a `Problem` within 64 KiB: its
  type, title, detail, code, kind, what to do, and each place of the body it
  names. Its `Debug` shows the code and the kind alone.
- **Why there is no answer** is a `Kind`: `ended`, the session ended or there
  is none; `refused`; `offline`, never sent; `unanswered`, sent and lost or
  late; `unreadable`, not of its type; `unsendable`. `may_be_done` says
  whether a change may have been made all the same: after `unanswered` and
  `unreadable`, and after a refusal of a `3xx` or a `5xx`, which is a proxy's
  or a failure's and not a word on the change. What each says is a message of
  the crate's catalog, in which the service's code is private.
- **A session that ended** is a problem of the kind `no_session`,
  `session_idle` or `session_expired`, as `signin` names them, or of a code
  or a kind the caller adds with `ended_by`. A `401` of another kind, a wrong
  password's, is a refusal.
- **Moth's rule against cross-site requests** is kept: a browser says where a
  request was sent from, and `csrf` adds the session's token in
  `x-csrf-token` to each request that is no `GET` or `HEAD`, below the
  client's address and nowhere else: an address an answer named is held to the
  same, and a redirect takes no token along, as it is followed for a `GET` or
  a `HEAD` alone. `Client` is an `Http` itself, so a client written from a
  contract sends through it with the same token.

### Questions given up

`Newest` holds the questions of one kind, of which the last asked alone is
answered: an earlier one comes back as nothing, though its answer came first.
`Visit` holds every question of a page and gives them all up as it is dropped.
Each drops the question's future as its turn ends, and `egress-fetch` aborts
the request of one that is dropped. How long a question may take is the
client's under it.

When to ask, as a person types, is not this crate's: it sends what it is told
to.

Rust only (ADR-0007): an app in TypeScript has the client a contract writes
for it, and the browser's own `AbortSignal`. Vectors under `vectors/client/`:
what an answer of each status and media type is read as.
