# Sign-in

How a person proves who they are: by a password, by a link sent to their
address, at a provider or by a passkey, with a second factor where their
account has one. Each ends in a session of
[`lunarlight-signin`](../../crates/lunarlight-signin/README.md)'s, begun
under a new id.

A session is begun for a `Proven` and for nobody else. It holds the number the
account's sessions are begun under, read before anything was judged, which a
password reset moves on. So nothing judged under an old password begins a
session that outlives the reset.

| How they proved it | Who answers the `Proven` |
|---|---|
| a password | `Passwords::prove`, and `sign_in` begins the session as well |
| a link | `MagicLinks::prove`, and `open` begins the session as well |
| a passkey | `Passkeys::finish_authentication`, as its `proven()` |
| a provider, or an account just made | you: `sessions.proving(kv, subject)` first, and `held()` on what it answers once they proved it |

What a request is then let do, by its session or by a token, is on the
[auth](auth.md) page: how an application admits them, access keys, policies,
and what all of it promises.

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
| | `keep(subject, new)` | a password's hash in place of the one it `was`, in one step; not where the account has another by then |
| | `verify(subject)` | the address kept as verified |
| `Notices` | `send(notice)` | a `Notice` sent to its address: a link, or word of a change |

Over a `Notices` you make an `Outbox`, which is what `Passwords`,
`MagicLinks` and the others take: see [what a person is sent](#what-a-person-is-sent).

Each port has a twin that is a trait object, `DynAccounts` and
`DynNotices`, for an application that chooses one as it starts. An
`AccountsError` and a `NoticesError` each explain themselves as a problem.

[`lunarlight-signin-mailer`](mail.md) is a `Notices` that mails each notice
in your words, for an application that writes none of its own.

Over a table of your own, `find` is a `SELECT` and `add` an `INSERT`
that a unique key refuses. Over a list in memory, as a test keeps them:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
fn find(
    &self,
    address: &str,
) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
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
) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send {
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

`keep` is the one to write with care. Between the read of a password and the
write of a new one, a reset can keep another. So the `WHERE` names the hash
that was judged, and the count of rows says whether it was there still:

<!-- from: crates/lunarlight-moth-auth/tests/accounts.rs -->

```rust
const KEEP: &str = "UPDATE accounts SET hash = $1 \
    WHERE id = $2 AND hash IS NOT DISTINCT FROM $3";
```

<!-- from: crates/lunarlight-moth-auth/tests/accounts.rs -->

```rust
async fn keep(&self, subject: &str, new: NewHash<'_>) -> Result<bool, AccountsError> {
    let was = new.was().map(Secret::expose);
    let params = (new.hash().expose(), id(subject)?, was);
    let changed = self.0.change(KEEP, params).await.map_err(unkept)?;
    Ok(changed == 1)
}
```

An account with no password has a `NULL` there, which `=` never matches: hence
`IS NOT DISTINCT FROM`, in Postgres and in SQLite, or `<=>` in MySQL. A `SELECT`
that compares and an `UPDATE` after it are two steps, and a reset fits between.

Nothing tells you that a `keep` leaves this out, so hold your accounts to
`accounts_conformance` of `lunarlight-testkit`, over a database of the test's
own. Of two that write at once, the first has to win and the second be told:

<!-- from: crates/lunarlight-moth-auth/tests/accounts.rs -->

```rust
let accounts = table().await;
accounts_conformance().run(&accounts).await.unwrap();
```

Where you have accounts with no password, make one and hand its subject to
`first_password`, which asks that its first is kept, and kept once.

A handler hands the ports over as `PasswordPorts`:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
/// The ports of a password's work over `book` and what `held` holds.
fn ports<'p, A>(
    book: &'p A,
    held: &'p Ports,
) -> PasswordPorts<'p, A, FakeKv, FakeRandom, StoppedClock> {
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
        &secret(GOOD),
        None
    )),
    Ok(())
);
```

The application writes the notice's token into a link. The page it opens asks
for the password, and hands both to `verify`:

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
assert_eq!((to.address(), *lasts), (ADA, VERIFY_LASTS));
assert_eq!(
    run(passwords().verify(&ports(&book, &held), token.expose(), &secret(GOOD))),
    Ok("u0".to_owned())
);
assert!(book.account("u0").is_verified());
```

The password is asked for because anybody can ask for an account by somebody
else's address. The person whose address it is gets the link, and by opening it
alone would let a stranger in who chose the password. A wrong password leaves
the link as it was. Whoever forgot theirs resets it, and opens the link after.

Until an address is verified, let nobody add a passkey or a second factor:
neither goes when the password is reset. `verified_only` sees to it, as nobody
is signed in before.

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
    SignInError::Credentials
);
assert_eq!(sender.sent(), [Notice::Taken { to: ADA.into() }]);
```

### Signing in

`sign_in` answers the `Started` session, whose cookie the answer sets.
The session the browser carried is ended.

<!-- from: crates/lunarlight-signin/src/password/tests.rs -->

```rust
let sessions = Sessions::new();
let none = HeaderMap::new();
let ports = ports(book, held);
run(passwords.sign_in(&ports, &sessions, &none, address, &secret(password), None))
```

No account, no password and a wrong password are one refusal,
`credentials`, and each costs the hashing of a password.

Each address is let five guesses at once and one more a minute, counted
before the password is checked. Past them the answer is `429` with a
`Retry-After`:

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
// The sixth is refused, right as it is, and begins no session.
let throttled = SignInError::Throttled {
    wait: Some(Duration::from_mins(1)),
};
let answered = signed_in(&passwords(), &book, &held, ADA, GOOD);
assert_eq!(answered.unwrap_err(), throttled);
assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
```

`Passwords::guesses` and `Passwords::mails` name other rates.

Anybody can use up an address's guesses, and its holder waits as well. That is
the price of a password nobody can guess at: counting the failures alone would
cost a hash for every throttled try. The way round a lockout aimed at one
person is a passkey or a second factor, which no guess at the password holds
up.

What keeps one client from doing it to many addresses, or from trying one
password at each, is the client's own limit. `sign_in`, `prove`, `register`
and `forgot` each take the client last, its address or the network it is in,
as `Peer::subject_of` names it, or `None` where the host names none.

Each client is let ten tries at once and one more a minute, guesses and mails
together, and `Passwords::clients` names another rate. A client past its
limit uses up nothing of an address's.

`verify` counts by the account, and names no client. Put a limit on its route
as on any other:

<!-- from: crates/lunarlight-moth/src/limit.rs -->

```rust
/// The client a sign-in is sent from: the one route a guess is made at.
fn signing_in(request: &Parts) -> Option<String> {
    (request.uri.path() == "/sign-in").then(|| Peer::subject_of(request)).flatten()
}
```

[Rate limits](routing.md) shows how it is added.

A password kept under another way of hashing still checks, and is
hashed again as its holder signs in.

`verified_only` refuses an account whose address is not verified, and
says so only to who holds the password:

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
let strict = passwords().verified_only();
assert_eq!(
    signed_in(&strict, &book, &held, ADA, GOOD).unwrap_err(),
    SignInError::Unverified
);
// Who does not hold the password is not told the address is unverified.
assert_eq!(
    signed_in(&strict, &book, &held, ADA, "a wrong one").unwrap_err(),
    SignInError::Credentials
);
assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
run(strict.verify(&ports(&book, &held), &token, &secret(GOOD))).unwrap();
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
assert_eq!(loaded(&held, &before), Err(SignInError::NoSession));
```

<!-- from: crates/lunarlight-signin/src/password/tests/signing.rs -->

```rust
let kept = changed(&passwords(), &book, &held, &here, (GOOD, "a new password")).unwrap();
for ended in [&here, &there] {
    assert_eq!(
        loaded(&held, &carrying(ended.cookie())),
        Err(SignInError::NoSession)
    );
}
let found = loaded(&held, &carrying(kept.cookie())).unwrap();
assert_eq!(found.as_ref(), Some(kept.session()));
```

The sessions are ended once the password is kept. A refusal of their
ending leaves the password the new one. Whoever signed out in another tab
meanwhile stays signed out, and `change` answers `no_session`.

### A password reset

`forgot` answers the same whether the address has an account or not.
Where it has, the address is sent `Notice::Reset`:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
assert_eq!(
    run(passwords().forgot(&ports(&book, &held), &sender, " Ada@Example.test ", None)),
    Ok(())
);
```

`reset` sets the new password and signs nobody in:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
assert_eq!((to.address(), *lasts), (ADA, RESET_LASTS));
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
    Err(SignInError::NoToken)
);
```

| A link's token | |
|---|---|
| is 256 random bits | kept in the store as its SHA-256 alone |
| lasts | an hour for a reset, a day for a verification, unless you say |
| is taken as it is read | of requests that carry it at once, one is answered |
| opens one thing | a reset's verifies nothing, and a verification's resets nothing |
| ends with the password | a reset asked for before the password changed is `no_token` |
| ends with the address | one sent to an address the account left is `no_token` |
| is not spent on an outage | a reset's that set no password, because your accounts or the store did not answer, is put back until its time is up |

A reset ends every session of the account, in whichever browser:

<!-- from: crates/lunarlight-signin/src/password/tests/links.rs -->

```rust
let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
for ended in [&laptop, &phone] {
    assert_eq!(
        loaded(&held, &carrying(ended.cookie())),
        Err(SignInError::NoSession)
    );
}
```

They are ended before the password is kept and again once it is, so a
session begun under the old password between the two is ended too.

A bearer token of the account, issued in the second of the reset or
before it, is refused `bearer_ended` from then on.

### What a person is sent

`Passwords`, `MagicLinks`, `Passkeys`, `SecondFactor` and `AccessKeys` put
each notice in an `Outbox`, and never send one while a request waits. A
mail takes a whole dialogue with a server, and an answer that waited for it
would say by its time that the address has an account.

Hand the application the outbox, and take it as an argument:

<!-- from: crates/lunarlight-moth-auth/src/outbox.rs -->

```rust
async fn forgot(outbox: Outbox) -> &'static str {
    outbox.put(Notice::Taken { to: "ada@example.test".into() });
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

#### In whose language

A notice names a language, by which its sender words it: the one you keep of
whoever it is for. Where you keep none:

- A link, to verify an address, set a password or sign in, is in the language
  of the request that asked for it.
- A notice of something done names none, and is in your sender's first wording.
  Whoever did it may be an intruder, who is not to choose a language the holder
  does not read for the mail that warns of them.

A link that signs in is in the language of the request always, as it is asked
for on a page its reader is still at.

| You say | Where |
|---|---|
| the language an account's person chose | `Account::reads`, or `Contact::reads` in your `Contacts` |
| the language of a request | `outbox.read_in(language.tag())`, of the [`Language`](languages.md) your handler takes |
| the words of a notice in a language | `Notifier::also(&tag, wording)` |
| the words of a link's mail in a language | `MagicLinks::also(&tag, mail)` |

Keep a language of a person who is signed in and chose it. Whoever asks for an
account, a reset or a link may be anybody, so theirs is for that notice alone.
None is guessed from an address.

#### Kept in memory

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
token, keeps its hash and writes the mail. Nothing is sent to an address nobody signs in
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

Every link that can no longer be used is `SignInError::Link`, `400`,
with one sentence. Its `Unusable` names why for your log: the token's
own kind, `ended`, `left` or `nobody`.

A link asked for before `Sessions::end_all` ended its subject's
sessions opens nothing. Nor does one sent to an address its subject left:
your `Addresses` are asked again as a link is opened, and have to answer the
subject they did.

A link whose session could not be begun, as
where the store was down, is given back and opens later.

## Sign-in at a provider

A `Provider` is made from a client, two endpoints and the address the
browser comes back to. `begin` sends the browser there, and `finish` takes
its answer.

It holds settings alone, so you may make one for each request. To follow an
endpoint the provider moves, keep an `oauth` `ProviderMetadata` in your context
and make the `Provider` from what it answers. A sign-in begun at one is finished
at the next.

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

Whose account it is, is yours to find by the ID token's issuer and subject.
Call `Sessions::proving` for it, and begin the session, or the second factor,
for what its `held()` answers.

### With no store

`Provider` keeps a sign-in in a store that is `Current`. Where you have none,
wrap it in a `ReplayableProvider`, which seals the state, the PKCE verifier and
the nonce in the browser's cookie under your key:

<!-- from: crates/lunarlight-moth-auth/src/app/tests/irrevocable.rs -->

```rust
/// The browser sent to the provider.
async fn begin(door: Arc<Door>) -> Result<Redirect, AuthRefusal> {
    let begun = door
        .provider
        .begin(&door.sealer, &door.random, &door.clock)
        .await?;
    Ok(Redirect::from(begun))
}
```

The browser comes back, and its session is begun in a cookie of its own:

<!-- from: crates/lunarlight-moth-auth/src/app/tests/irrevocable.rs -->

```rust
/// The browser back from it, and signed in.
async fn signed_in(door: Arc<Door>, callback: Callback) -> Result<Response, AuthRefusal> {
    let (sealer, clock, keys) = (&door.sealer, &door.clock, JwkSet::default());
    let finished = door
        .provider
        .finish(sealer, &door.http, sealer, clock, &callback, &keys)
        .await?;
    // Whose the token is, and what they may see, is asked of the provider's
    // API here, once: the cookie holds the answer for as long as it lasts.
    let may_see = Secret::new("notes,tasks".to_owned());
    let started = door
        .sessions
        .start(sealer, &door.random, clock, "ada", Some(&may_see))
        .await?;
    let mut response = Response::new(b"signed in".to_vec());
    started.set(&mut response)?;
    set_cookie(&mut response, finished.cleared())?;
    Ok(response)
}
```

| | Over a store | Without one |
|---|---|---|
| another browser finishes it | refused | refused |
| the state, the verifier and the nonce | held to | held to |
| it lasts | ten minutes, or what you say | the same |
| the answer sent twice | refused at once | the provider is asked, and refuses the code |
| a device's page that asks too soon | told to wait | told by its cookie; an older cookie asks again |
| one session ended | yes | no: only its time or a new key |
| a second factor | asked for | not known of: ask before you `start` a session |

What the person may see is as it was at their sign-in, until the session's time
is up. So keep that short where rights change. What you add counts for the
cookie, which holds some 2,700 bytes of yours. One too long for a browser is
refused `overfull`, as a browser drops it in silence.

`begin_device` and `poll_device` are there too. While the person has not
answered, `poll_device` hands you a cookie: set it with `set_cookie`, as it says
when the provider may be asked next.

To replace the key, name the old one with `CookieKeys::sealed_before` for as
long as a session lasts, and then take it out. If the old key leaked, do not
name it: whoever has it writes a session of anybody.

## A second factor

`SecondFactor` asks for a code of an authenticator app (TOTP, RFC 6238),
or for a recovery code, between the first factor and the session. It is
made with the name an app lists it by and a key of 32 bytes or more its
secrets are sealed under.

`Passwords::prove` and `MagicLinks::prove` say whose a first factor is
and begin no session. Hand what they answer to `begin`: an account with no
second factor is signed in, and one that has it is in a half sign-in.

No other way in passes it by. `Sessions::start`, `sign_in` and `open` refuse
an account that has a second factor, so a route that forgets to ask signs
nobody in. `waive` signs one in with no code: write it where another server
asked for two factors, and say why.

<!-- from: crates/lunarlight-moth-auth/src/app/tests/second_factor.rs -->

```rust
/// The password is [`ADA`]'s, as `Passwords::prove` says of one: a session,
/// or a half sign-in where the account has a second factor.
async fn password(
    desk: Arc<Desk>,
    outbox: Outbox,
    headers: HeaderMap,
) -> Result<Response, AuthRefusal> {
    let proving = Sessions::new().proving(&*desk.ports.kv, ADA).await?;
    let step = desk
        .factor
        .begin(&desk.ports(&outbox), &headers, &proving.held())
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
The person is then sent `Notice::AppOff`: whoever tried them had the password,
so your mail says that it should be changed.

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

A secret your store holds in the earlier sealed form, which has no salt, opens
as well, and is sealed anew at its owner's next code. You do nothing for it. A
build that reads only the earlier form locks out whoever gave a code since.

### Beside a passkey

A passkey whose authenticator checked the person, by a fingerprint or a
PIN, is two factors in one. It answers your origin alone, so it is not
phished, as a code typed into the wrong page is. `begin_with_passkey` begins
its session at once, and asks for a code after one that did not check them.
Offer a passkey first, and a code to whoever has none.

Register the passkey a sign-up makes its account with by `begin_sign_up` and
`finish_sign_up`. For an account that has a way in, call `begin_adding` and
`finish_adding`: they take the session, and refuse a sign-in of ten minutes
ago or more as `not_fresh`, so whoever took a session adds no passkey.
`finish_adding` takes your `Sessions` as well.

A session that was signed out of, or ended by a reset, while a request of it
was under way adds no passkey and changes no second factor: it is refused
`no_session`. Keep the record as soon as `finish_adding` answers.

A ceremony is finished in a session of the account it was begun for. Read the
`User` you hand `begin_adding` from that account and never from the request.
Its handle has to be the one of the passkeys the account has, which you hand
over too. An account's first has none to be held to: keep the handle you make
for it, and find whose a passkey is by the account you kept its record with.

As a passkey signs in, find its record by the answer's `id`, call
`Sessions::proving` for the account you kept it with, and hand both to
`finish_authentication`. Where a reset takes passkeys away too, read the
record again after `proving`.

## What is kept, swept

Whoever asks for a reset, or begins a sign-in at a provider and walks away,
has a record kept that nobody comes back for. Your store keeps it until it is
removed. So sweep each hour, or each day at the least:

<!-- from: crates/lunarlight-moth-auth/src/app.rs -->

```rust
let (hourly, size) = (utc("7 * * * *")?, PageSize::new(200)?);
let app = App::new(()).sweep_sign_ins(Sessions::new(), kv, clock, (hourly, size))?;
```

The schedule here is a test's: `Schedule::new(Cron::parse("7 * * * *")?,
TimeZone::UTC)` is yours. Hand it the `Sessions` you admit requests by, as their lifetimes say when one
is over. What a sweep removes is past its time by an hour, and an access key
by thirty days.

Never clear the `auth` prefix by hand. A second factor is kept there, and
without it a password alone signs in. So is the number that ends an account's
sessions, and without it those a reset ended are sessions again.

The components underneath are on [tokens, passkeys and push](../components/crypto.md)
and [services](../components/services.md#oauth). The specification is
[l3-signin.md](../spec/l3-signin.md).
