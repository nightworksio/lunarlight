# Mail

[`lunarlight-mailer`](../../crates/lunarlight-mailer/README.md) sends an
application's mail: one `Mailer` built as it starts, over an SMTP server or
a provider's HTTP API, whichever its host can reach. It works without Moth.
[`lunarlight-signin-mailer`](../../crates/lunarlight-signin-mailer/README.md)
sends the notices of its sign-in through one, and works without Moth too.

| Part | What it is | Built on |
|---|---|---|
| `Mailer` | whom mail is from, the domain its ids are written at, and a transport | `mail`, `clock`, `rand` |
| `Mail` | a mail you composed: recipients, a subject, a text and an HTML part | `mail`'s addresses |
| `Smtp` | a server mail is submitted to, over the host's dialer | `mail`'s dialogue, `socket` |
| `Apis` | Postmark, Resend, Mailgun, Microsoft Graph and Gmail, in turn | `mail`'s `vendors`, `http` |
| `Ways` | a mailer set up by the environment | `Smtp`, `Apis` |
| `Template` | what a mail says, with `{link}` where a link goes | `xml`'s HTML escape |
| `Wording` | what each notice of a password's work says | `Template` |
| `Notifier` | `signin`'s `Notices`: each sent as mail, in `lunarlight-signin-mailer` | `signin` |

| Host | The transport it gives |
|---|---|
| one that opens connections, a native process among them | `Smtp` over its dialer, or `Apis` over its HTTP client |
| one that does not, Cloudflare Workers among them | `Apis` over its HTTP client |

Either port is handed over through `lunarlight-egress`, which holds every
connection and request to your policy.

## From the environment

`Ways` names what your program can send through, over what its host gives.
The environment names which of them it does, whom the mail is from and the
credential. On a native process:

<!-- not run: it takes a host that opened its database -->

```rust,ignore
let secrets = EnvSecrets::from_env();
let mut from = Reader::new(&secrets);
let mailer = Ways::smtp(host.sockets(), host.clock(), host.timer())
    .or_api(host.http())
    .mailer(&mut from, host.clock(), host.random())
    .await;
let mailer = from.finish(|| mailer)?;
```

The `Reader` is the one of [`lunarlight-settings`](../components/secrets.md#settings)
that reads your program's other settings, so `finish` tells every fault of
all of them in one error.

A host that opens no connection starts from `Ways::api(http)`.

| Variable | What it is |
|---|---|
| `MAIL_THROUGH` | `smtp`, `postmark`, `resend` or `mailgun` |
| `MAIL_FROM` | whom the mail is from: `Notes <hello@notes.example>` |
| `MAIL_REPLY_TO`, `MAIL_DOMAIN` | where replies go, and the domain of the messages' ids, where they are other than `MAIL_FROM`'s |
| `SMTP_HOST` | the server |
| `SMTP_SECURITY`, `SMTP_PORT` | `tls`, `starttls` or `none`, and 465, 587 or 25 by it, unless set |
| `SMTP_USERNAME`, `SMTP_PASSWORD` | both or neither, and never with `none` |
| `POSTMARK_TOKEN`, `RESEND_API_KEY` | the provider's key |
| `MAILGUN_API_KEY`, `MAILGUN_DOMAIN`, `MAILGUN_BASE` | Mailgun's key, the domain it sends as, and its region's address outside the United States |

Every variable that is missing or wrong is told at once, by its name and
what it has to be, and never by its value:

<!-- from: crates/lunarlight-mailer/src/settings.rs -->

```rust
let mut from = Reader::new(&secrets);
let workers = answered(from.needed::<u8>("WORKERS"))?;
let listen = answered(from.needed::<std::net::SocketAddr>("LISTEN"))?;
let mailer = answered(ways.mailer(&mut from, clock, FakeRandom::seeded(7)))?;
let refused = from.finish(|| Ok((workers?, listen?, mailer?)));
assert_eq!(
    refused.err().map(|error| error.to_string()).as_deref(),
    Some(
        "3 settings cannot be used: \
         LISTEN is missing; \
         SMTP_PORT is not a port, from 1 to 65535; \
         SMTP_HOST is missing"
    )
);
```

What needs more than these is built in code, as below.

## Through a provider

`Apis` asks each provider in turn. The next is asked where one refuses
for a reason of its own, its rate limit or its state, or does not answer.
A recipient one provider refused is offered to no other.

<!-- from: crates/lunarlight-mailer/src/lib.rs -->

```rust
use lunarlight_http::{Headers, Method, Response};
use lunarlight_mailer::{Api, Apis, Mail, Mailbox, Mailer};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered};

const POSTMARK: &str = "https://api.postmarkapp.com/email";
let json = Headers::received([("Content-Type", "application/json")]);
let taken = Response::new(200, json, r#"{"MessageID":"b7bc2f4a"}"#);
let http = ScriptedHttp::default().answering(Method::Post, POSTMARK, taken);

let api = Api::postmark(Secret::named("POSTMARK_TOKEN", "server-token".to_owned()))?;
let mailer = Mailer::new(
    Mailbox::parse("Notes <hello@notes.example>")?,
    "notes.example",
    Apis::new(vec![api], &http)?,
    StoppedClock::default(),
    FakeRandom::seeded(7),
)?;

let mail = Mail::new("ada@example.test", "Your export is ready", "It waits for you.")?;
let carried = answered(mailer.send(mail))??;
assert_eq!(carried.by(), "postmark");
assert_eq!(carried.id(), Some("b7bc2f4a"));
assert_eq!(http.finish(), Ok(()));
```

`Carried` names what took the mail and its id there, which the
provider's events and its support name the mail by.

A request left unanswered after its connection was made may have been
taken. The next provider is asked all the same, so a mail may arrive
twice. `at_most_once()` ends the turn there instead, so it may not
arrive at all.

Amazon SES's API is refused as the transport is built, `unsigned`: its
requests are signed with keys of their own. Send through its SMTP
interface, or write a `Transport` that signs.

## Through an SMTP server

`Smtp` names the server, how its connection is secured and the name your
machine greets it with. `over` hands it the host's dialer, clock and
timer.

<!-- from: crates/lunarlight-mailer/src/smtp.rs -->

```rust
use lunarlight_mailer::{Auth, Mailbox, Mailer, Opening, Smtp};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, ScriptedDialer, StoppedClock, StoppedTimer};

let password = Secret::named("SMTP_PASSWORD", "app-password".to_owned());
let server = Smtp::new("smtp.notes.example", Opening::StartTls, "app.notes.example")?
    .signing_in(Auth::plain("notes", password)?);
assert!(!format!("{server:?}").contains("app-password"));

// The host hands over its dialer, clock, timer and random bytes.
let (dialer, clock) = (ScriptedDialer::default(), StoppedClock::default());
let transport = server.over(&dialer, clock.clone(), StoppedTimer::new(&clock));
let mailer = Mailer::new(
    Mailbox::parse("Notes <hello@notes.example>")?,
    "notes.example",
    transport,
    clock,
    FakeRandom::seeded(7),
)?;
assert_eq!(mailer.most_bytes(), 1024 * 1024);
assert_eq!(dialer.finish(), Ok(()));
```

| `Opening` | Port | What it is |
|---|---|---|
| `Tls` | 465 | TLS from the first byte |
| `StartTls` | 587 | a plain greeting, then TLS before anything else |
| `Plain` | 25 | no TLS: a relay on your own network |

`port` names another port. `waits` lowers how long each stage is waited
for, for a host that ends work past a short limit.

No credential is written over a plain session: the mail is refused
first. A credential bound to hosts signs in to those hosts alone.

## A mail of your own

`Mail::new` takes one recipient, a subject and a text. `also` adds a
recipient, `html` the HTML part and `reply_to` where replies go.

Every address is read as one mailbox. A line break, a comma or a second
address in it is refused, so a person's address adds no field and no
recipient. The subject is written as one line.

A mail is refused where it names a recipient twice, names more than a
hundred, or is written longer than the mailer's bound: a megabyte unless
`most` says another.

Your HTML part is sent as you wrote it. What you put into it from
elsewhere, you escape.

## The notices of sign-in

A `Notifier` is the `Notices` that [`signin`](sign-in.md) hands each
notice to, over a mailer. You say once what each says, with `{link}`
where its link goes, and `{name}` where an access key's name does:

<!-- from: crates/lunarlight-mailer/src/wording.rs -->

```rust
use lunarlight_mailer::{Template, Wording};

let verify = Template::new("Verify your address", "Open {link} to verify it.")
    .html("<p><a href=\"{link}\">Verify your address</a></p>");
let reset = Template::new("Set a new password", "Open {link} to set one.");
let taken = Template::new("Somebody asked", "An account was asked for by your address.");
let changed = Template::new("Your password was changed", "Was it you?");
let key = Template::new("A new access key", "The key \"{name}\" was made. Was it you?");

let wording = Wording::new()
    .verify("https://notes.example/verify", verify)?
    .reset("https://notes.example/reset", reset)?
    .taken(taken)?
    .password_changed(changed)?
    .access_key(key)?
    .without_passkeys()
    .without_second_factor();
assert!(wording.whole().is_ok());
```

`Notifier::new(mailer, wording)?` is what you make your `Outbox` over. A
notice with no wording is refused there, as the application starts, as
`unworded` with the notice it leaves out. An application that has none of a
kind says so: `without_passwords`, `without_passkeys`,
`without_second_factor` and `without_access_keys`.

| Notice | Its mail |
|---|---|
| `Verify`, `Reset` | your wording, its link your callback with the token as `token` |
| `Taken`, `PasswordChanged`, `Passkey` | your wording, which carries no link |
| `FactorOn`, `FactorOff`, `RecoveryCodes`, `RecoveryUsed` | your wording, which carries no link |
| `AppOff` | your wording: say that the password should be changed, as whoever tried a hundred codes had it |
| `AccessKey` | your wording, the key's name where `{name}` stands, escaped in the HTML part |
| `SignIn` | the mail `MagicLinks` wrote from its `LinkMail`, as it is |

A link is written into your text as it is and into your HTML part
escaped, so it goes between the quotes of an `href`. A wording with a
part that has no place for the link is refused, and so is any other wording
that has one.

A callback is an address of `https`, or of `http` at this machine. The
token is added as its `token` parameter, after a query it already has.

`notifier.also(&tag, wording)?` words every notice in one more language. A
notice in `nl-BE` is worded as `nl` is, and one in a language you have no words
for as the notifier was made with. [Sign-in](sign-in.md#in-whose-language) says
whose language a notice is in.

An application that signs in by links alone takes
`Notifier::lettering(mailer)`, which sends `SignIn` and refuses every other notice.

### Sent once the answer is

A notice goes out only where its address has an account. Sent before the
answer, a mail would say by its time what the answer does not. So
`Passwords` and `MagicLinks` take the `Outbox` of `lunarlight-signin` and
nothing else: it holds the notice in memory and answers at once.

Make one over your `Notifier`, and hand it to the application:

<!-- from: crates/lunarlight-signin-mailer/src/lib.rs -->

```rust
let notifier = Notifier::lettering(mailer)
    .telling(|kind, error| eprintln!("the notice `{kind}` was not sent: {error}"));
let outbox = Outbox::new(notifier, |lost| eprintln!("{lost}"));
```

`app.outbox(outbox)`, of `lunarlight-moth-auth`, gives it to each handler
that takes an `Outbox` and has the host send what is in it after the
answer. [Sign-in](sign-in.md#what-a-person-is-sent) says the rest.

## When a mail is not sent

`send` and `notify` answer a `MailError`. The port's `send` answers
`NoticesError`, which holds nothing; `telling` names what is told the notice's
kind and the error.

| Kind | What happened |
|---|---|
| `bad_mail` | an address is none, a recipient is named twice, or the mail is too long |
| `unrandom` | the host gave no random bytes for the message's id |
| `undelivered` | the server or every provider refused the mail, or did not answer |
| `unworded` | a notice has no wording |
| `bad_domain`, `bad_server`, `no_provider`, `unsigned`, `bad_callback`, `unmarked`, `marked` | the mailer is not set up as it is to be |

| Asked | What it says |
|---|---|
| `transient()` | the same mail may pass later |
| `retry_after()` | the shortest wait a provider asked for |
| `perhaps_sent()` | the mail may have arrived all the same |
| `engine()`, `providers()` | the stage and codes of the SMTP dialogue, or each provider's refusal |

An error names a stage, a code, a provider and a size. It never repeats
an address, a link or what a server said, so it is logged as it is. The
`Debug` of a `Mail` shows lengths and counts alone.

## A transport of your own

`Transport` is a port of one method, `carry(outgoing)`. `Outgoing` holds
the message as its parts and as it is written, with its envelope. Answer
`Carried::new("your-name")`, or `MailError::undelivered(again)`.
