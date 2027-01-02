# @nightworksio/lunarlight-session

A cookie session's core, with no store and no cookie, as the Rust crate
`lunarlight-session` keeps one: the same ids, the same keys, the same
standings and the same decisions of the cross-site check, by the same
names. It hashes with the shared package's SHA-256 and draws from the
platform's random bytes, and needs nothing of Node's: it runs in a
Worker as it does in Node.

```ts
import {
    CrossSite,
    FormToken,
    Limits,
    SessionId,
    SessionKey,
} from '@nightworksio/lunarlight-session';

// At sign-in: a new id for the cookie, the key the store keeps it by, and
// the token its forms carry, kept beside it.
const id = SessionId.draw();
const formToken = FormToken.draw().expose();
const kept = id.key().toString(); // 'sha256:…'; never the id

// On each request: the cookie's id is looked up by its key alone.
const key = SessionKey.of(cookie);
const limits = Limits.of().idle(3_600);
const standing = limits.standing(record.created, record.seen, new Date());
// 'live', 'touch' (write `seen` again), 'idle' or 'expired' (end it)

// And before anything is changed: the browser says where it was sent from.
const site = CrossSite.of(['https://notes.example']);
site.check(
    request.method,
    headers.get('sec-fetch-site'),
    headers.get('origin'),
    FormToken.kept(record.formToken).form(form.get('_csrf')),
);
```

- A `SessionId` is 32 random bytes in base64url. It is a `Secret`:
  printing, inspecting and encoding it write its redaction, and it leaves
  only through `expose()`. One is drawn at every sign-in and every change
  of the session's rights; nothing a browser presents is taken as one.
- A `SessionKey` is the SHA-256 of an id, `sha256:` and 64 lowercase hex
  digits, compared in constant time: a copy of the store names no
  session a browser could present.
- `Limits` takes each time as a `Date`, read to its whole second, and each
  lifetime in seconds: two hours unused and a day at all unless the caller
  says. A store that keeps a session's times in seconds hands each as
  `new Date(seconds * 1000)`, and a bare number is refused. A session is
  `expired` from its absolute lifetime on, which is asked first, `idle` from
  its idle time on, and else `touch` once a minute, or at half a shorter
  idle time, and `live` between.
- `CrossSite.sent` lets a safe method, a `Sec-Fetch-Site` of
  `same-origin` or `none`, and an `Origin` of the application's through
  as `own`; another `Origin`, and a `Sec-Fetch-Site` with none, are
  `elsewhere`; a request that says neither is `unsaid`. `check` refuses
  `elsewhere` as `cross_origin`, and an `unsaid` request that carries a
  session and not its form token as `form_token`; an empty form token is
  none, and is carried back by no request. A header the platform
  gives as one text is passed as it is; where it may have been sent
  twice, its values are passed as a list.
- A `FormToken` is 32 random bytes in base64url, drawn as an id is and
  apart from it, and a `Secret` that names no session; `FormToken.kept`
  takes one back from the store, and `form(presented)` pairs it with what
  a request carried back as a `Form`.
- A `Form` holds the session's token and the one a request carried back
  as secrets: printing, inspecting and encoding one write their
  redaction, so a form logged by mistake shows neither.
- Each refusal is a `SessionError` whose `kind` is the same in every
  language, and which explains itself as a `Problem`.

The Rust crate, built as `@nightworksio/lunarlight-wasm` with `session`, is
the engine wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-session';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

- From then on `SessionId.draw`, `SessionKey.of` and `read`, `Limits`'
  `standing` and `left`, and `CrossSite.check` answer through the module,
  with the same arguments, answers and refusals. An id and the form
  tokens cross beside the request as secrets, named in its JSON by their
  place; an id's random bytes are drawn here, from the caller's random or
  the host's, and handed beside it. `CrossSite.of` reads its origins, and
  `CrossSite.sent` and `Form.holds` answer, with the package's own code.
- A module that is missing, not started, built without `session`, or of
  another version than this package is refused, and the package's own code
  answers: `whyNot()` says which of those it was, in words for a log.
- A module that breaks off where it panicked is asked nothing more: that call
  and every later one throws an error of the kind `fault`, until a module
  started anew is handed over, and `whyNot()` says so.
- `requireWasm(module)`, or `useWasm(module, { required: true })`, requires
  the module for as long as the package is loaded: a module that is refused
  rejects with a `ModuleRequired`, and so does every call that finds no
  module in use. Its `kind` is `module_required`, and its message says why
  no module is in use.
