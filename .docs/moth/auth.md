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
its `password`, `oauth`, `passkey` or `access-key` feature by turning its defaults off.

| Part | What it is | Built on |
|---|---|---|
| `Sessions` | a session in a `__Host-session` cookie, kept in the store under the SHA-256 of its id | `session`, `store`, `http` |
| `Csrf` | a request that changes something comes from your own pages | `session`, `http` |
| `Bearers` | bearer tokens made for a purpose under your keys, each held to its subject's sessions | `token`, `store` |
| `Passwords` | sign-in by an address and a password, a reset and a verification by a link | `crypto`'s password hashes, `token`, `store`'s limits |
| `MagicLinks` | sign-in by a link sent to an address, with no password | `token`, `store`'s limits |
| `SecondFactor` | a sign-in confirmed by an authenticator app's code or a recovery code | `token`'s TOTP, `crypto`'s sealing, `store`'s limits |
| `AccessKeys` | keys people make, with scopes and an expiry, listed and revoked | `store`, `oauth`'s challenge |
| `Policy`, `Allowed` | who may do what to which thing, asked in a handler | |
| `Provider` | sign-in by OAuth and OpenID Connect, and a device's sign-in (RFC 8628) | `oauth`, `webhook`'s ID tokens |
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
| `Allowed<P>` | the policy `P`, asked for who the request is from |
| `Callback` | the browser back from a provider |
| `Followed` | the browser that followed a sign-in link |

Each holds the type of its name in `lunarlight-signin` and reads as it, so
a handler passes `&session` where the engine asks for one. A
`SignInRefusal` becomes an `AuthRefusal` by `?`.

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let key = SharedKey::new(Secret::named("API_KEY", vec![7; 32]))?;
let (kv, clock) = (Arc::new(FakeKv::default()), FakeClock::default());
let sessions = Sessions::new().idle(Duration::from_mins(10));
let app = App::new(())
    .bearers(
        Bearers::new(Keys::new().hmac("api-1", key)?, "api"),
        RustCrypto::new(Undrawn),
        clock.clone(),
        sessions.clone(),
        Arc::clone(&kv),
    )
    .sessions(sessions, kv, clock)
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
let access = ApiAccess::introspected(api, issuer, http, FakeClock::default())?;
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
app.bearers(bearers, verifier, SystemClock, held, Arc::clone(kv))
    .sessions(sessions, Arc::clone(kv), SystemClock)
    .starting("sessions", async move { laid.lay_out().await })
    .post("/sign-in/{subject}", sign_in)?
    .get("/me", me)?
    .get("/whoami", whoami)
```

A sign-in begins a session under a new id once the person has proven who
they are, and sets its cookie on the answer:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
async fn sign_in(
    notes: Arc<Notes>,
    Param(subject): Param<Subject>,
) -> Result<Response, Refusal> {
    let (kv, headers) = (&*notes.kv, http::HeaderMap::new());
    let random = SystemRandom;
    let started = notes
        .sessions
        .start(kv, &random, &SystemClock, &headers, &subject)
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

## Sign-in by a password

`Passwords` wires an address and a password to your own accounts. It
hashes with `crypto`'s Argon2id, counts each guess in the store, begins
the session through `Sessions`, and keeps a link's token as its SHA-256.

It reaches your accounts and your mail through two ports you implement.

| Port | Method | What it does |
|---|---|---|
| `Accounts` | `find(address)` | the account that signs in by an address |
| | `of(subject)` | the account of your own id |
| | `add(address, hash)` | a new account, or none where the address is taken, in one step |
| | `keep(subject, hash)` | a password's hash in place of the one it had |
| | `verify(subject)` | the address kept as verified |
| `Notices` | `send(notice)` | a `Notice` sent to its address: `Verify`, `Reset` or `Taken` |

Over a `Notices` you make an `Outbox`, which is what `Passwords` and
`MagicLinks` take: see [what a person is sent](#what-a-person-is-sent).

Each port has a twin that is a trait object, `DynAccounts` and
`DynNotices`, for an application that chooses one as it starts. An
`Unkept` and an `Unsent` each explain themselves as a problem.

[`lunarlight-signin-mailer`](mail.md) is a `Notices` that mails each notice
in your words, for an application that writes none of its own.

Over a table of your own, `find` is a `SELECT` and `add` an `INSERT`
that a unique key refuses. Over a list in memory, as a test keeps them:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
fn find(&self, address: &str) -> impl Future<Output = Result<Option<Account>, Unkept>> + Send {
    ready(self.read(|accounts| {
        let found = accounts.iter().find(|account| account.address == address);
        found.cloned()
    }))
}
```

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
fn add(
    &self,
    address: &str,
    hash: &Secret<String>,
) -> impl Future<Output = Result<Option<String>, Unkept>> + Send {
    ready(self.write(|accounts| {
        if accounts.iter().any(|account| account.address == address) {
            return None;
        }
        let subject = format!("u{}", accounts.len());
        accounts.push(Account::new(subject.clone(), address).password(hash.clone()));
        Some(subject)
    }))
}
```

A handler hands the ports over as `PasswordPorts`:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
/// The ports of a password's work over `book` and what `held` holds.
fn ports<'p>(
    book: &'p Book,
    held: &'p Ports,
) -> PasswordPorts<'p, Book, FakeKv, FakeRandom, FakeClock> {
    PasswordPorts {
        accounts: book,
        kv: &held.kv,
        random: &held.random,
        clock: &held.clock,
    }
}
```

### An account

`register` makes the account, unverified, and sends the link that
verifies its address. The address is kept trimmed and in lower case.

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
assert_eq!(
    run(passwords().register(
        &ports(&book, &held),
        &sender,
        "  Ada@Example.TEST ",
        &secret(GOOD)
    )),
    Ok(())
);
```

The application writes the notice's token into a link, and the route
that link names hands it to `verify`:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
assert_eq!((address.as_str(), *lasts), (ADA, VERIFY_LASTS));
assert_eq!(
    run(passwords().verify(&ports(&book, &held), token.expose())),
    Ok("u0".to_owned())
);
assert!(book.account("u0").is_verified());
```

An address that has an account answers the same, and its holder is sent
`Notice::Taken`. So nobody learns from the answer, or from the time it
takes your store, who has an account, and nobody is signed in by asking
for one.

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
// Nothing was made, and the account's password is the one it had.
assert_eq!(book.len(), 1);
assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
assert_eq!(
    signed_in(&passwords(), &book, &held, ADA, "another password").unwrap_err(),
    SignInRefusal::Credentials
);
assert_eq!(
    sender.sent(),
    [Notice::Taken {
        address: ADA.to_owned()
    }]
);
```

### Signing in

`sign_in` answers the `Started` session, whose cookie the answer sets.
The session the browser carried is ended.

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
let sessions = Sessions::new();
let none = HeaderMap::new();
let ports = ports(book, held);
run(passwords.sign_in(&ports, &sessions, &none, address, &secret(password)))
```

No account, no password and a wrong password are one refusal,
`credentials`, and each costs the hashing of a password.

Each address is let five guesses at once and one more a minute, counted
before the password is checked. Past them the answer is `429` with a
`Retry-After`:

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
// The sixth is refused, right as it is, and begins no session.
let throttled = SignInRefusal::Throttled {
    wait: Some(Duration::from_mins(1)),
};
let answered = signed_in(&passwords(), &book, &held, ADA, GOOD);
assert_eq!(answered.unwrap_err(), throttled);
assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
```

`Passwords::guesses` and `Passwords::mails` name other rates. This limit
is by address. A limit by client, on the route, is
[`App::rate_limits`](routing.md).

A password kept under another way of hashing still checks, and is
hashed again as its holder signs in.

`verified_only` refuses an account whose address is not verified, and
says so only to who holds the password:

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
let strict = passwords().verified_only();
assert_eq!(
    signed_in(&strict, &book, &held, ADA, GOOD).unwrap_err(),
    SignInRefusal::Unverified
);
// Who does not hold the password is not told the address is unverified.
assert_eq!(
    signed_in(&strict, &book, &held, ADA, "a wrong one").unwrap_err(),
    SignInRefusal::Credentials
);
assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
run(strict.verify(&ports(&book, &held), &token)).unwrap();
assert!(signed_in(&strict, &book, &held, ADA, GOOD).is_ok());
```

### A password changed

`change` asks for the current password, and begins the session again
under a new id. Every other session of the account is ended:

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
let rotated = changed(
    &passwords(),
    &book,
    &held,
    &started,
    (GOOD, "a new password"),
);
let rotated = rotated.unwrap();
assert_eq!(rotated.session().subject(), "u0");
// A copy of the cookie taken before is of no use.
assert_eq!(loaded(&held, &before), Err(SignInRefusal::NoSession));
```

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
let kept = changed(&passwords(), &book, &held, &here, (GOOD, "a new password")).unwrap();
for ended in [&here, &there] {
    assert_eq!(
        loaded(&held, &carrying(ended.cookie())),
        Err(SignInRefusal::NoSession)
    );
}
let found = loaded(&held, &carrying(kept.cookie())).unwrap();
assert_eq!(found.as_ref(), Some(kept.session()));
```

The sessions are ended once the password is kept. A refusal of their
ending leaves the password the new one.

### A password reset

`forgot` answers the same whether the address has an account or not.
Where it has, the address is sent `Notice::Reset`:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
assert_eq!(
    run(passwords().forgot(&ports(&book, &held), &sender, " Ada@Example.test ")),
    Ok(())
);
```

`reset` sets the new password and signs nobody in:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
assert_eq!((address.as_str(), *lasts), (ADA, RESET_LASTS));
assert_eq!(
    reset(&book, &held, token.expose(), "a new password"),
    Ok(())
);
```

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
// The link opened it once.
assert_eq!(
    reset(&book, &held, token.expose(), "yet another one"),
    Err(SignInRefusal::NoToken)
);
```

| A link's token | |
|---|---|
| is 256 random bits | kept in the store as its SHA-256 alone |
| lasts | an hour for a reset, a day for a verification, unless you say |
| is taken as it is read | of requests that carry it at once, one is answered |
| opens one thing | a reset's verifies nothing, and a verification's resets nothing |
| ends with the password | a reset asked for before the password changed is `no_token` |
| is not spent on an outage | a reset's that set no password, because your accounts or the store did not answer, is put back until its time is up |

A reset ends every session of the account, in whichever browser:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
for ended in [&laptop, &phone] {
    assert_eq!(
        loaded(&held, &carrying(ended.cookie())),
        Err(SignInRefusal::NoSession)
    );
}
```

They are ended before the password is kept and again once it is, so a
session begun under the old password between the two is ended too.

A bearer token of the account, issued in the second of the reset or
before it, is refused `bearer_ended` from then on.

### What a person is sent

`Passwords`, `MagicLinks`, `Passkeys`, `SecondFactor` and `AccessKeys` put
each notice in an `Outbox`, and never send one while a request waits. A mail takes a whole dialogue with a
server, and an answer that waited for it would say by its time that the
address has an account.

Hand the application the outbox, and take it as an argument:

<!-- from: crates/lunarlight-moth-auth/src/outbox.rs -->

```rust
async fn forgot(outbox: Outbox) -> &'static str {
    outbox.put(Notice::Taken { address: "ada@example.test".to_owned() });
    "Look for our mail."
}

let outbox = lunarlight_signin::Outbox::new(Mailed, |lost| eprintln!("{lost}"));
let app = App::new(()).outbox(outbox).post("/forgot", forgot)?;
```

| | |
|---|---|
| sent | once the request is answered: within a second on a native process, and before the event is done elsewhere |
| at once | eight at a time |
| waiting | 256 at most, or what `Outbox::bounded` says |
| past the bound | the notice is let go of, and the answer is the same |
| as a process stops | within its grace, and five seconds more |
| not sent | told to the function you give, by its kind and why alone |

The list is in memory, as a notice holds a link that signs its reader in:
a process that is killed loses it, and whoever asked asks again. A route
that takes an `Outbox` in an application with none is refused as the
application starts.

This is sign-in's `Outbox`. The one of the queues,
[a message sent with its data](queues.md#a-message-sent-with-its-data), is a
table that a stop loses nothing of, and is for your application's own
messages.

| Refused as | Status | Where |
|---|---|---|
| `credentials` | 401 | the address and the password sign nobody in |
| `throttled` | 429 | past an address's guesses or mails |
| `unverified` | 403 | the password holds, and only verified accounts sign in |
| `password_short`, `password_long` | 422 | a password chosen is not 8 characters to 1024 bytes |
| `address` | 422 | the address is empty or longer than 254 bytes |
| `no_token`, `token_expired` | 400 | a link's token opens nothing, or its time is up |
| `accounts` | 503 | your accounts did not answer |

## Sign-in by a link

`MagicLinks` mails a person a link that signs them in. You give it the
key its tokens are signed with, the keys they are read under, your
callback's address and the words of the mail.

| You give | What it is |
|---|---|
| `Addresses` | a port: the subject that signs in by an address, or none |
| `Outbox` | where a password's notices go too; it is handed `Notice::SignIn` |
| `LinkMail` | a subject, a text and an HTML part, with `{link}` where the link goes |

| Call | What it does |
|---|---|
| `ask(ports, outbox, address, client)` | counts the address and the client, and puts the link's mail in the outbox where the address signs somebody in |
| `check(ports, sessions, followed)` | the link's subject, with nothing spent |
| `open(ports, sessions, followed)` | spends the link and begins the session |

A link lasts fifteen minutes. `lasts` sets it, within a minute to an
hour. An address is let three links at once and one more every ten
minutes, and a client ten at once and one more a minute; `mails` and
`clients` set them. The client is a text that names it, as a `Peer`'s
`subject` does, or none.

The link is written into your text as it is, and into your HTML part
escaped, so it goes between the quotes of an `href`.

### What asking says

`ask` answers the same whether the address signs anybody in or not. It
does the same work for both: it counts, asks your `Addresses`, signs a
token and writes the mail. Nothing is sent to an address nobody signs in
by.

The mail is sent after the answer. One thing is yours to keep alike: your
`Addresses` takes as long to find nobody as to find somebody.

### The callback

A link opens in whichever browser its mail is read in. Nothing binds it
to the browser that asked, so another site can send the request that
opens one.

That opens nobody else's account. It signs a browser in to the account
of whoever asked for the link, which the person at that browser did not
ask for. No cookie and no CSRF check holds it off.

Write the callback so that its `GET` signs nobody in:

1. On `GET`, take a `Followed` and call `check`. Show a page that names
   the account and asks, with `Referrer-Policy: same-origin`.
2. The page's form posts the token back. Take `SameOrigin`, read the
   field, and call `open` with `Followed::carrying`, or `prove` where an
   account may have a second factor.
3. Set the session's cookie, and send the browser on to an address with
   no token in it.

A mail scanner that fetches the link then spends nothing. Ask before
you end a session of another subject: every sign-in ends the one the
browser carried.

### A link refused

Every link that can no longer be used is `SignInRefusal::Link`, `400`,
with one sentence. Its `Unusable` names why for your log: the token's
own kind, `ended` or `nobody`.

A link asked for before `Sessions::end_all` ended its subject's
sessions opens nothing. A link whose session could not be begun, as
where the store was down, is given back and opens later.

## Sign-in at a provider

A `Provider` is made from a client, two endpoints and the address the
browser comes back to. `begin` sends the browser there, and `finish` takes
its answer.

For GitHub, GitLab and Forgejo, `oauth`'s `vendors::forge` names the
endpoints and `forge`'s `identity_scopes` the scopes. GitHub issues no ID
token, so ask `forge`'s `Api::identity` whose the token is. GitLab and
Forgejo are OpenID providers too: read their discovery document at
`Instance::issuer`.

An OpenID provider's ID token is checked with its published keys. Make one
`ProviderKeys` from the provider's `Metadata` as the application starts, keep
it in your context, and hand it to `finish_kept`. It fetches the keys, keeps
them, and asks again for a key it does not hold, no oftener than every thirty
seconds. `finish` takes a `JwkSet` you fetched yourself.

## A second factor

`SecondFactor` asks for a code of an authenticator app (TOTP, RFC 6238),
or for a recovery code, between the first factor and the session. It is
made with the name an app lists it by and a key of 32 bytes or more its
secrets are sealed under.

`Passwords::prove` and `MagicLinks::prove` say whose a first factor is
and begin no session. Hand the subject to `begin`: an account with no
second factor is signed in, and one that has it is in a half sign-in.

No other way in passes it by. `Sessions::start`, `sign_in` and `open` refuse
an account that has a second factor, so a route that forgets to ask signs
nobody in. `waive` signs one in with no code: write it where another server
asked for two factors, and say why.

<!-- from: crates/lunarlight-moth-auth/src/app/tests/second_factor.rs -->

```rust
/// The password held: a session, or a half sign-in where the account has a
/// second factor.
async fn password(
    desk: Arc<Desk>,
    outbox: Outbox,
    headers: HeaderMap,
) -> Result<Response, AuthRefusal> {
    let step = desk
        .factor
        .begin(&desk.ports(&outbox), &headers, ADA)
        .await?;
    let mut response = Response::new(Vec::new());
    step.set(&mut response)?;
    Ok(response)
}
```

A half sign-in is no session. It opens no route that takes a `Session`,
lasts five minutes, and is ended by whatever ends its account's sessions.
`answer` takes a code, and `recover` a recovery code; the session is begun
under an id of its own:

<!-- from: crates/lunarlight-moth-auth/src/app/tests/second_factor.rs -->

```rust
/// The code of the person's app.
async fn code(
    desk: Arc<Desk>,
    outbox: Outbox,
    headers: HeaderMap,
    Text(typed): Text,
) -> Result<Response, AuthRefusal> {
    let typed = Secret::new(typed);
    let held = desk
        .factor
        .answer(&desk.ports(&outbox), &headers, &typed)
        .await?;
    let mut response = Response::new(Vec::new());
    held.set(&mut response)?;
    Ok(response)
}
```

A code is taken once, and so is each recovery code. An account is let five
tries at once and one more every five minutes, from wherever they come. A
hundred wrong codes in a row turn the app off until a recovery code holds.

### An app enrolled

`enrol` answers the secret, once: `secret()` to type, and `uri()` to draw
as a QR code. Draw it yourself or in the browser, since a service that
draws it for you holds the secret.

<!-- from: crates/lunarlight-moth-auth/src/app/tests/second_factor.rs -->

```rust
/// The secret an app reads, shown once.
async fn enrol(desk: Arc<Desk>, outbox: Outbox, session: Session) -> Result<String, AuthRefusal> {
    let enrolling = desk
        .factor
        .enrol(&desk.ports(&outbox), &session, "ada@example.test")
        .await?;
    Ok(enrolling.secret().expose().clone())
}
```

The account has a second factor once a first code of the app holds.
`confirm` then answers ten recovery codes, once, and begins the session
again under a new id:

<!-- from: crates/lunarlight-moth-auth/src/app/tests/second_factor.rs -->

```rust
/// The first code of the app, and the recovery codes, shown once.
async fn confirm(
    desk: Arc<Desk>,
    outbox: Outbox,
    session: Session,
    Text(typed): Text,
) -> Result<Response, AuthRefusal> {
    let typed = Secret::new(typed);
    let enrolled = desk
        .factor
        .confirm(&desk.ports(&outbox), &session, &typed)
        .await?;
    let codes = enrolled.codes().codes().iter();
    let page: Vec<&str> = codes.map(|code| code.expose().as_str()).collect();
    let mut response = Response::new(page.join("\n").into_bytes());
    enrolled.started().set(&mut response)?;
    Ok(response)
}
```

Enrolling, `turn_off` and `renew`, which makes new recovery codes, ask for
a sign-in within ten minutes, or are refused `not_fresh`. Then:

- Offer to end the person's other sessions, with `Sessions::end_others`,
  which ends their bearer tokens and access keys too.
- The person is told of the change, and of a recovery code that was used,
  at the address your `Contacts` name.

Each of these routes changes something, so take `SameOrigin` before the
rest, as any form's route does.

To replace the key secrets are sealed under, make `SecondFactor` with the
new one and name the old with `sealed_before`.

### Beside a passkey

A passkey whose authenticator checked the person, by a fingerprint or a
PIN, is two factors in one. It answers your origin alone, so it is not
phished, as a code typed into the wrong page is. `begin_with_passkey` begins
its session at once, and asks for a code after one that did not check them.
Offer a passkey first, and a code to whoever has none.

Adding a passkey is a change to the account: ask for a sign-in of just now,
with `session.signed_in_within(&clock, FRESH)`, or whoever took a session
keeps the account by a passkey of theirs.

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

`secret()` is the key, for its maker to see once; what is kept is its
SHA-256. `list` answers a person's keys, and `revoke` ends one by its id.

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
somebody else made. `outliving_resets` leaves it be; show the person their
keys as they reset the password then.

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
reads who asks from the session or the bearer token beside the request.
It asks the policy of the thing once it has found it:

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

A policy's subject is a `Session`, a `Bearer`, a `MaybeSession` for a
rule that takes a guest, or a type of your own that a handler makes
with `Allowed::of`.

## What it promises

- **A sign-in rotates the session.** It begins under a new id and ends
  the one the browser carried, so a planted or copied id is useless.
  `Sessions::rotate` does the same when a session's rights change.
- **A session ends** once it is unused for its idle time, or older than
  its absolute lifetime.
- **Every session of an account ends at once.** `Sessions::end_all`
  ends them whichever browsers hold them, and `end_others` all but the
  caller's, which it rotates. A session begun while they are ended is
  ended too. It costs one more read of the store on each request that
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
- **A half sign-in opens nothing.** It has a cookie of its own, ends in
  minutes, and is never the session that follows it.
- **A second factor's secret is sealed** for its account, so a copy of the
  store shows none and none opens for another account.
- **An access key is kept as its hash,** and gives nobody a scope its maker
  did not have.
- **What a flow needs is kept server-side.** A provider's state, PKCE
  verifier and nonce, and a passkey's challenge, are kept in the store
  under a random token, and answered once: a replayed answer finds
  nothing.
- **A password's answer says no more than its asker may know.** Signing
  in, asking for an account and asking for a reset each answer alike
  whether the address has an account or not.
- **A sign-in link opens once.** It is spent by one write to the store
  as it is followed, lasts minutes, and ends with its subject's
  sessions. Asking for one answers alike whoever the address is of.
- **Nothing prints a secret.** A cookie's value, a state, a code, a
  password, its hash and a token are each a `Secret`.
- **Refusals are problems.** Each `AuthRefusal` has its own kind and
  status, and carries a `WWW-Authenticate` challenge where a bearer token
  was asked for, and a `Retry-After` where a limit refused it.

The components underneath are on [tokens, passkeys and push](../components/crypto.md)
and [services](../components/services.md#oauth). The specification is
[l3-signin.md](../spec/l3-signin.md), and
[moth-auth.md](../spec/moth-auth.md) for what joins it to an application.
