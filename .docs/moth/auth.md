# Auth

[`lunarlight-signin`](../../crates/lunarlight-signin/README.md) says who a
request is from: sessions in a cookie, a CSRF check, bearer tokens,
access keys, sign-in by a password or by a link sent to an address, OAuth
and OpenID Connect sign-in, passkeys, and a second factor. It works without
Moth.

[`lunarlight-moth-auth`](../../crates/lunarlight-moth-auth/README.md)
joins it to an application: `AppAuth`, the arguments a handler takes and
`AuthRefusal`.

The parts below are `lunarlight-signin`'s. Name both crates, and leave out
its `password`, `oauth`, `passkey` or `access-key` feature by turning its
defaults off.

| Part | What it is | Built on |
|---|---|---|
| `Sessions` | a session in a `__Host-session` cookie, kept in the store under the SHA-256 of its id | `session`, `store`, `http` |
| `IrrevocableSessions` | a session its own cookie holds, sealed, for an application with no store that is `Current`; it cannot be ended | `crypto`'s sealing, `session` |
| `Csrf` | a request that changes something comes from your own pages | `session`, `http` |
| `Bearers` | bearer tokens made for a purpose under your keys, each held to its subject's sessions | `token`, `store` |
| `Passwords` | sign-in by an address and a password, a reset and a verification by a link | `crypto`'s password hashes, `token`, `store`'s limits |
| `MagicLinks` | sign-in by a link sent to an address, with no password | `token`, `store`'s limits |
| `SecondFactor` | a sign-in confirmed by an authenticator app's code or a recovery code | `token`'s TOTP, `crypto`'s sealing, `store`'s limits |
| `AccessKeys` | keys people make, with scopes and an expiry, listed and revoked | `store`, `oauth`'s challenge |
| `Policy`, `Allowed` | who may do what to which thing, asked in a handler | |
| `Provider` | sign-in by OAuth and OpenID Connect, and a device's sign-in (RFC 8628) | `oauth`, `webhook`'s ID tokens |
| `ReplayableProvider` | the same with nothing in a store, a sign-in sealed in the browser's cookie | `oauth`, `crypto`'s sealing |
| `Passkeys` | registration and sign-in by passkey | `webauthn` |

## Mounted in an application

`AppAuth` admits a request's bearer token and session before its handler
runs, as both wait for a verifier or the store. A handler takes them by
extractors:

| Extractor | What it gives |
|---|---|
| `Bearer` | the token's subject and claims; refused `401` with a challenge where there is none |
| `AccessToken<S>` | what an access token of your sign-in server says, with the scopes `S` names |
| `AccessKey<S>` | the key a person made, with the scopes `S` names; `401` where there is none, `403` where it lacks one |
| `Session` | the signed-in session; refused where there is none |
| `MaybeSession` | a session where there is one, for a page anyone may see |
| `SameOrigin` | a request that changes something and passed the CSRF check |
| `SameOriginHeader` | the same by its head alone, beside a `BodyStream` |
| `Unchecked` | a route that changes something and goes without the check on purpose |
| `Allowed<P>` | the policy `P`, asked for who the request is from |
| `Callback` | the browser back from a provider |
| `Followed` | the browser that followed a sign-in link |

Each holds the type of its name in `lunarlight-signin` and reads as it, so
a handler passes `&session` where the engine asks for one. A
`SignInRefusal` becomes an `AuthRefusal` by `?`.

An application admits bearer tokens one way and sessions one way. A second
`bearers` or `sessions` call is an `AdmitError`, so no later line swaps your
tokens for ones that outlive a password reset.

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let key = SharedKey::new(Secret::named("API_KEY", vec![7; 32]))?;
let (kv, clock) = (Arc::new(FakeKv::default()), StoppedClock::default());
let sessions = Sessions::new().idle(Duration::from_mins(10));
let app = App::new(())
    .bearers(
        Bearers::new(Keys::new().hmac("api-1", key)?, "api"),
        RustCrypto::new(Undrawn),
        clock.clone(),
        sessions.clone(),
        Arc::clone(&kv),
    )?
    .sessions(sessions, kv, clock)?
    .get("/me", |bearer: Bearer| async move {
        bearer.subject().unwrap_or_default().to_owned()
    })?;
```

## Access tokens of a sign-in server

Where a company's sign-in server issues the tokens your API takes, `Bearers`
is not for them. `AppAuth::access_tokens` admits them, and a route names the
scopes it needs in the type it takes:

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
struct Reads;

impl Scopes for Reads {
    const SCOPES: &[&str] = &["notes:read"];
}

async fn notes(token: AccessToken<Reads>) -> String {
    format!("the notes of {}", token.subject().unwrap_or("nobody"))
}
```

An `ApiAccess` says what your API is and how a token is checked: `signed`
for JWTs, under the keys your issuer publishes, or `introspected` for tokens
it is asked after:

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let api = ProtectedResource::new("https://api.example")?
    .authorization_server("https://id.example")
    .scope("notes:read");
let client = Client::basic("notes-api", Secret::named("CLIENT_SECRET", "s3cr3t"));
let issuer = Introspector::new(endpoint, client)?.audience("https://api.example");
let access = ApiAccess::introspected(api, issuer, http, StoppedClock::default())?;
let app = App::new(()).access_tokens(access)?.get("/notes", notes)?;
```

Which one a route takes is said by who makes the token:

- A `Bearer` is your application's own, or of a service that shares its key,
  made for a purpose. Where that service makes tokens for others too, name
  yourself with `Bearers::audience` and it with `issuer`: a token for another
  application is refused, and one with an `aud` is refused until you do.
- An `AccessToken` is of an authorization server, which publishes its keys
  and grants scopes. Its audience is your API's address.
- An `AccessKey` is one a person made for a script of theirs.

A request without a good token is answered `401`, and one that lacks a scope
`403`. Each names the scopes and the URL of your API's metadata, which the
application answers itself, so a client learns where to ask for a token.

An issuer is asked only for a route that takes an `AccessToken`, and after a
token it knows nothing of once in ten seconds. Where a token has to work the
moment it is given, turn off what is remembered of a refusal with
`Introspector::keep_refused` and no time at all.

Where the issuer writes its tokens alike, name how with
`Introspector::prefix`, and any other is refused with nobody asked. A stranger
who makes up another each time still has it asked, so hold such routes to a
rate limit.

## On a real host

The Worker example reads the key from a secret binding, keeps sessions in
D1, and lays out their table as the application starts:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
fn signing(env: &Env, db: &Arc<D1>) -> Result<(Bearers, Sessions, SessionKv), Box<dyn Error>> {
    let key = SharedKey::from_text(&env.secret("TOKEN_KEY")?)?;
    let bearers = Bearers::new(Keys::new().hmac("ops-1", key)?, "operator");
    let lasting = Duration::from_secs(env.var("SESSION_SECONDS")?.parse()?);
    let kv = Arc::new(SqlKv::new(Arc::clone(db), "sessions"));
    Ok((bearers, Sessions::new().absolute(lasting), kv))
}
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let laid = Arc::clone(kv);
let (verifier, held) = (RustCrypto::new(Undrawn), sessions.clone());
let app = app
    .bearers(bearers, verifier, SystemClock, held, Arc::clone(kv))?
    .sessions(sessions, Arc::clone(kv), SystemClock)?
    .starting("sessions", async move { laid.lay_out().await })
    .post("/sign-in/{subject}", sign_in)?
    .get("/me", me)?
    .get("/whoami", whoami)?;
Ok(app)
```

A sign-in names the person with `proving` before it judges them, begins a
session under a new id once they have proven who they are, and sets its cookie
on the answer:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
async fn sign_in(
    notes: Arc<Notes>,
    Param(subject): Param<Subject>,
) -> Result<Response, Refusal> {
    let (kv, headers) = (&*notes.kv, http::HeaderMap::new());
    let proving = notes.sessions.proving(kv, &subject).await;
    // Whatever proves who they are is asked for here.
    let proven = proving.map_err(AuthRefusal::from)?.held();
    let random = SystemRandom;
    let started = notes
        .sessions
        .start(kv, &random, &SystemClock, &headers, &proven)
        .await
        .map_err(AuthRefusal::from)?;
    let mut response = Response::new(subject.into_bytes());
    started.set(&mut response).map_err(AuthRefusal::from)?;
    Ok(response)
}

/// Whose session the request carries.
async fn me(session: Session) -> String {
    session.subject().to_owned()
}

/// Whose bearer token the request carries.
async fn whoami(bearer: Bearer) -> String {
    bearer.subject().unwrap_or_default().to_owned()
}
```

## With no store

A store has to answer what was last written, or whoever signed out is let in
for a while. A Fastly KV store and a branch of a repository do not promise it,
so `sessions` does not compile over them.

`irrevocable_sessions` asks no store anything. The session is sealed in its
cookie under your key, and a handler takes the same `Session`, `MaybeSession`
and `SameOrigin`:

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let key = SharedKey::new(Secret::named("COOKIE_KEY", vec![7; 32]))?;
let sessions = IrrevocableSessions::new(CookieKeys::new(key)?);
let app = App::new(())
    .irrevocable_sessions(sessions, RustCrypto::new(Undrawn), StoppedClock::default())?
    .get("/me", |session: Session| async move {
        session.subject().to_owned()
    })?;
```

**Nobody can end one of these sessions.** It is what the name says, and it is
the price of having no store:

- A sign-out takes the cookie out of the browser. A copy of it signs in until
  its time is up.
- An account that is closed keeps the sessions it has.
- Replacing the key ends every session of everybody at once, and there is no
  smaller step.

So a session of these lasts an hour unless you say, and a day at most. Take
`sessions` where your host has a store it takes.

What you have to know of a person at each request goes into the cookie too, as
[sign-in with no store](sign-in.md#with-no-store) shows.

## Signing a person in

A password, a link sent to an address, a provider, a passkey and a second
factor each have their part on the [sign-in](sign-in.md) page, and so has
what a person is sent.

## Access keys people make

`AccessKeys` keeps keys a person makes for a script: each with a name,
scopes, an expiry and a last use, shown once, listed and revoked. A
`Maker` is the person of a session with the scopes they have, and no key is
made with another. They sign in again first where that was ten minutes ago or
more, or are refused `not_fresh`:

<!-- from: crates/lunarlight-moth-auth/src/access_key/tests.rs -->

```rust
let started = ports.started(&Sessions::new(), "account-7");
let maker = Maker::signed_in(started.session(), [scope]);
let asked = NewKey::new("a script", Duration::from_hours(1)).scope(scope);
let outbox = Outbox::new(FakeNotices::default(), |_| {});
let with = KeyPorts {
    contacts: &FakeContacts::default(),
    outbox: &outbox,
    kv: &*ports.kv,
    random: &ports.random,
    clock: &ports.clock,
};
let made = run(access_keys().make(&with, &maker, &asked)).unwrap();
```

A person holds fifty keys that open something, or what `most` says. The limit is a soft one: a few
asked for in the same moment may pass it.

`secret()` is the key, for its maker to see once; what is kept is its
SHA-256. `list` answers a person's keys, and `revoke` ends one by its id.

One whose time is up, or that a reset ended, is listed with its `fault()`. Show
it as ended: whoever wrote the script that stopped finds out why there.

A key begins with your own mark, as `acme_` does, and ends with a check of
itself. Hand `pattern()` to your secret scanner and to what cleans your
logs. A key that was mistyped is refused without asking the store.

Admit them with `access_keys`, beside `bearers` where you take both:

<!-- from: crates/lunarlight-moth-auth/src/access_key/tests.rs -->

```rust
App::new(())
    .access_keys(access_keys(), Arc::clone(&ports.kv), ports.clock.clone())
    .get("/me", |key: AccessKey| async move {
        format!("{} by {}", key.subject(), key.name())
    })
    .unwrap()
```

The person is told of each key by its name. A key that makes another gives it
no scope and no day it does not have itself.

A key ends with its holder's sessions, so a password reset ends one that
somebody else made, or asked for before the reset and got after it.
`outliving_resets` leaves it be; show the person their keys as they reset the
password then.

### A scope a route asks for

A route names the scopes it needs in a type, and takes the key by it:

<!-- from: crates/lunarlight-moth-auth/src/access_key/tests.rs -->

```rust
/// What writing a note needs.
struct Writes;

impl Scopes for Writes {
    const SCOPES: &[&str] = &["notes:write"];
}

/// The notes a script writes, for whoever made its key.
async fn write(key: AccessKey<Writes>) -> String {
    format!("written for {}", key.subject())
}
```

No key, or a bad one, is `401`, and an `Authorization` that cannot be read
is `400`. A key without the scope is `403` `insufficient_scope`. The
challenge names the scope where there is no key or it lacks one (RFC 6750). An
application that names what is no scope does not start.

## Policies

A session says who a request is from. Whether that one may edit this
note is a rule of yours, and a `Policy` is that rule in one place: an
ability, who asks, and the thing it is asked of.

<!-- from: crates/lunarlight-moth-auth/src/policy/tests.rs -->

```rust
/// A note is read by its owner alone; from anyone else it is hidden.
struct ReadNote;

impl Policy for ReadNote {
    type Subject = Session;
    type Resource = Note;

    const ABILITY: &str = "note.read";

    fn rules(session: &Session, note: &Note) -> Ruling {
        Ruling::visible_if(note.owner == session.subject())
    }
}
```

A rule answers one of three `Ruling`s:

| Ruling | Answered |
|---|---|
| `Allowed` | the handler goes on |
| `Denied` | `403`, `forbidden`: they may know the thing is there |
| `Hidden` | `404`, `not_found`: answered as a thing that is not there is |

A handler names the policy it needs as an `Allowed` argument, which
reads who asks from the session, the token or the access key beside the
request. It asks the policy of the thing once it has found it:

<!-- from: crates/lunarlight-moth-auth/src/policy/tests.rs -->

```rust
.get("/read", |gate: Allowed<ReadNote>| async move {
    let note = gate.found(Some(ADAS))?;
    Ok::<_, AuthRefusal>(format!("read {}'s", note.owner))
})
```

`found` takes what a lookup answered. A thing that is not there and a
thing that is hidden are one refusal, the same to the byte, so the
answer does not say what exists.

`Policy::first` rules of the subject alone, before anything is looked
up: an administrator may, a suspended account may not.

<!-- from: crates/lunarlight-signin/src/policy/tests.rs -->

```rust
fn first(session: &Session) -> Option<Ruling> {
    match session.subject() {
        "admin" => Some(Ruling::Allowed),
        "suspended" => Some(Ruling::Denied),
        "ghost" => Some(Ruling::Hidden),
        _ => None,
    }
}
```

A policy is a plain function, so a test asks it with no application, no
request and no store:

<!-- from: crates/lunarlight-signin/src/policy/tests.rs -->

```rust
// The rule itself, of a subject of the application's own.
assert_eq!(Publish::rules(&3, "front"), Ruling::Allowed);
assert_eq!(Publish::rules(&2, "front"), Ruling::Denied);
assert_eq!(Publish::rules(&3, "back"), Ruling::Denied);
assert_eq!(Publish::first(&0), None);
// And as a handler asks it.
let editor = Allowed::<Publish>::of(3).unwrap();
assert_eq!(editor.on("front"), Ok(()));
assert_eq!(editor.on("back"), Err(forbidden("note.publish")));
```

A policy's subject is a `Session`, a `Bearer`, an `AccessKey<S>`, an
`AccessToken<S>`, a `MaybeSession` for a rule that takes a guest, or a type
of your own that a handler makes with `Allowed::of`.

## What it promises

- **A sign-in rotates the session.** It begins under a new id and ends
  the one the browser carried, so a planted or copied id is useless.
  `Sessions::rotate` does the same when a session's rights change.
- **A sign-out holds.** `Sessions::sign_out` ends the session a request's
  cookie names, and the one another tab's request is just beginning in its
  place. Take the request's `HeaderMap` and a `SameOrigin` in that route, and
  no `Session`, which refuses a sign-out that comes with the old id.
- **A change checks where it came from.** A route that changes something,
  a `POST` or a `DELETE`, and takes a `Session` takes `SameOrigin` or
  `SameOriginHeader` beside it, or the app does not start. A browser sends
  the cookie with a request another site's page makes. `Unchecked` says at
  the route that it goes without the check on purpose.
- **The store answers what was last written.** Each of these asks for a store
  that is `Current`, so one that lags, such as a Fastly KV store, does not
  compile. Whoever signed out would otherwise be let in for a while.
- **A session ends** once it is unused for its idle time, or older than
  its absolute lifetime.
- **Every session of an account ends at once.** `Sessions::end_all`
  ends them whichever browsers hold them, and `end_others` all but the
  caller's, which it rotates. A session begun while they are ended is
  ended too, and so is one begun after for whoever was judged before. It costs one more read of the store on each request that
  carries a session.
- **A bearer token ends with them.** `AppAuth::bearers` refuses one
  issued in the second its subject's sessions were last ended, or
  before it, for one read of the store on each request that carries a
  token.
- **A token that outlives a reset is asked for by name.**
  `AppAuth::bearers_outliving_resets` reads no store, and takes a token
  until it expires. It is for an operator's or another service's
  tokens, of no account with a password.
- **Keep the minter's clock in step.** The token's second is the
  minter's and the ending's is yours. A minter that is behind has its
  new tokens refused for that long after a reset. One that is ahead has
  a token minted that long before a reset taken. A token minted in the
  second of the reset is refused: mint one a second later.
- **A session without a store is asked for by name.**
  `AppAuth::irrevocable_sessions` reads none, and nothing ends one of its
  sessions but its time or a new key.
- **A half sign-in opens nothing.** It has a cookie of its own, ends in
  minutes, and is never the session that follows it. A password reset ends
  both, even one that comes while a code is judged.
- **A second factor's secret is sealed** for its account, so a copy of the
  store shows none and none opens for another account.
- **An access key is kept as its hash,** and gives nobody a scope its maker
  did not have.
- **What a flow needs is kept server-side.** A provider's state, PKCE
  verifier and nonce, and a passkey's challenge, are kept in the store
  under a random token, and answered once: a replayed answer finds
  nothing. A `ReplayableProvider` seals the first three in the browser's
  cookie instead, bound to the browser all the same, and leaves it to the
  provider to refuse a code that was redeemed.
- **A password's answer says no more than its asker may know.** Signing
  in, asking for an account and asking for a reset each answer alike
  whether the address has an account or not.
- **A sign-in link opens once.** It is spent by one write to the store
  as it is followed, lasts minutes, and ends with its subject's
  sessions, or once they leave the address it was sent to. Asking for one answers alike whoever the address is of.
- **Nothing prints a secret.** A cookie's value, a state, a code, a
  password, its hash and a token are each a `Secret`.
- **Refusals are problems.** Each `AuthRefusal` has its own kind and
  status, and carries a `WWW-Authenticate` challenge where a bearer token
  was asked for, and a `Retry-After` where a limit refused it.

The components underneath are on [tokens, passkeys and push](../components/crypto.md)
and [services](../components/services.md#oauth). The specification is
[l3-signin.md](../spec/l3-signin.md), and
[moth-auth.md](../spec/moth-auth.md) for what joins it to an application.
