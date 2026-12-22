# Auth

[`lunarlight-moth-auth`](../../crates/lunarlight-moth-auth/README.md)
wires the kit's sign-in components into an application: sessions in a
cookie, a CSRF check, bearer tokens, OAuth and OpenID Connect sign-in,
and passkeys.

| Part | What it is | Built on |
|---|---|---|
| `Sessions` | a session in a `__Host-session` cookie, kept in the store under the SHA-256 of its id | `session`, `store`, `http` |
| `Csrf` | a request that changes something comes from your own pages | `session`, `http` |
| `Bearers` | bearer tokens made for a purpose under your keys, checked without the store | `token` |
| `Provider` | sign-in by OAuth and OpenID Connect, and a device's sign-in (RFC 8628) | `oauth`, `webhook`'s ID tokens |
| `Passkeys` | registration and sign-in by passkey | `webauthn` |

## Mounted in an application

`AppAuth` admits a request's bearer token and session before its handler
runs, as both wait for a verifier or the store. A handler takes them by
extractors:

| Extractor | What it gives |
|---|---|
| `Bearer` | the token's subject and claims; refused `401` with a challenge where there is none |
| `Session` | the signed-in session; refused where there is none |
| `MaybeSession` | a session where there is one, for a page anyone may see |
| `SameOrigin` | a request that changes something and passed the CSRF check |
| `Callback` | the browser back from a provider |

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let key = SharedKey::new(Secret::named("API_KEY", vec![7; 32]))?;
let clock = FakeClock::default();
let app = App::new(())
    .bearers(
        Bearers::new(Keys::new().hmac("api-1", key)?, "api"),
        RustCrypto::new(Undrawn),
        clock.clone(),
    )
    .sessions(Sessions::new().idle(Duration::from_secs(600)), FakeKv::default(), clock)
    .get("/me", |bearer: Bearer| async move {
        bearer.subject().unwrap_or_default().to_owned()
    })?;
```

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
app.bearers(bearers, RustCrypto::new(Undrawn), SystemClock)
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
async fn sign_in(notes: Arc<Notes>, path: Path) -> Result<Response, Refusal> {
    let subject: String = path.parse("subject")?;
    let (kv, headers) = (&*notes.kv, http::HeaderMap::new());
    let random = SystemRandom;
    let started = notes
        .sessions
        .start(kv, &random, &SystemClock, &headers, &subject)
        .await
        .map_err(Refusal::from)?;
    let mut response = Response::new(subject.into_bytes());
    started.set(&mut response).map_err(Refusal::from)?;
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
- **A bearer token outlives that** unless the application admits tokens
  with `AppAuth::bearers_with`, which refuses one issued no later than
  its subject's sessions were last ended, for one read of the store.
- **What a flow needs is kept server-side.** A provider's state, PKCE
  verifier and nonce, and a passkey's challenge, are kept in the store
  under a random token, and answered once: a replayed answer finds
  nothing.
- **Nothing prints a secret.** A cookie's value, a state, a code and a
  token are each a `Secret`.
- **Refusals are problems.** Each `AuthRefusal` has its own kind and
  status, and carries a `WWW-Authenticate` challenge where a bearer token
  was asked for.

The components underneath are on [tokens, passkeys and push](../components/crypto.md)
and [services](../components/services.md#oauth). The specification is
[moth-auth.md](../spec/moth-auth.md).
