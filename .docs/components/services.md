---
goal: Talk to services
---

# Talking to services

Each service as requests and answers, and nothing sent: an engine writes
the `Request`, you send it through any `Http` (with the egress policy in
front), and hand the `Response` back to be read. So the same code runs
natively, in a Worker and in a test, and a test needs no network.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`oauth`](#oauth) | OAuth 2.0 token requests, answers read, tokens held, and an API's access tokens checked | yes | yes | yes |
| [`aws`](#aws) | Signature Version 4, endpoints, and a few services' calls | yes | | |
| [`aws-lambda`](#aws) | a function run under Lambda's runtime API | yes | | |
| [`llm`](#llm) | a language model asked for JSON within a schema | yes | | |
| [`mail`](#mail) | a message written as RFC 5322, and an SMTP dialogue | yes | yes | yes |
| [`chat`](#chat) | one post to Slack, Discord, Teams, Matrix, Mastodon, ntfy, Gotify, Apprise or a webhook | yes | | |
| [`slack`](#chat) | Slack's address and error codes | yes | | |
| [`gateway`](#gateway) | Discord's Gateway and Slack's Socket Mode as state machines | yes | yes | yes |
| [`mcp`](#mcp) | a Model Context Protocol server as a state machine | yes | | yes |
| [`mcp-tokio`](#mcp-tokio) | that server on a program's standard input and output | yes | | |
| [`forge`](#forge) | GitHub, GitLab and Forgejo REST calls and webhook events | yes | | yes |
| [`forges`](#forges) | the forge a repository is kept on, as one value every component names | yes | | |
| [`vendors`](#vendors) | what a vendor's own word for a refusal means, the same to every client of the vendor | yes | | |
| [`registry`](#registry) | versions of a package on npm, crates.io, Packagist, a Python index and Docker Hub | yes | | |
| [`oci`](#oci) | pulling and pushing images in a container registry | yes | | |
| [`ask`](#ask) | `lunarlight-ask`, the last three and versions asked from a script | yes | | |
| [`translate`](#translate) | texts translated by DeepL, Google, Azure or a LibreTranslate server | yes | | |
| [`vendors`](#vendors) | what a vendor's own words for a refusal mean | yes | | |

## OAuth

Every grant is a form posted to a token endpoint and a JSON object
answered. The engine writes the form, reads the answer with a refusal
named, and holds the token until shortly before it ends.

<!-- from: crates/lunarlight-oauth/src/device.rs -->

```rust
use lunarlight_oauth::{Client, DeviceAuthorization};

// RFC 8628, section 3.1.
let request = DeviceAuthorization::new()
    .scope("example_scope")
    .request("https://server.example.com/device_authorization", &Client::public("1406020730"))?;
assert_eq!(request.body, b"client_id=1406020730&scope=example_scope");
```

`preview` writes the same request with every credential left empty, to
show what would be sent:

<!-- from: crates/lunarlight-oauth/src/preview.rs -->

```rust
use lunarlight_oauth::{Client, Grant};
use lunarlight_secret::Secret;

// No refresh token is held, so none is shown.
let grant = Grant::refresh(Secret::new(String::new()));
let client = Client::post("app", Secret::named("CLIENT_SECRET", "s3cr3t"));
let preview = grant.preview("https://login.example/token", &client)?;
assert_eq!(
    preview.body(),
    "grant_type=refresh_token&refresh_token=&client_id=app&client_secret="
);
```

<!-- from: packages/ts/oauth/test/device.test.ts -->

```ts
const request = DeviceAuthorization.of()
    .scope('example_scope')
    .request(ENDPOINT, Client.public('1406020730'));
expect(request.method).toBe('POST');
expect(request.url.expose()).toBe(ENDPOINT);
expect(exposedBody(request)).toBe('client_id=1406020730&scope=example_scope');
```

The grants: client credentials, refresh, a JWT as the grant (RFC 7523),
token exchange (RFC 8693), the authorization code with PKCE, and the
device code. A client proves itself with a secret in Basic or the body,
or with a signed JWT. Revocation (RFC 7009) is here too.

`vendors::forge` names where GitHub, GitLab and Forgejo are asked for a
sign-in, on their public hosts and on an instance of your own:

<!-- from: crates/lunarlight-oauth/src/vendors/forge.rs -->

```rust
use lunarlight_forges::Forge;
use lunarlight_oauth::vendors::forge::Instance;

let github = Instance::public(Forge::GitHub);
assert_eq!(github.token_url(), "https://github.com/login/oauth/access_token");

let own = Instance::at(Forge::GitLab, "https://example.com/gitlab/")?;
assert_eq!(own.authorize_url(), "https://example.com/gitlab/oauth/authorize");
assert_eq!(own.issuer(), Some("https://example.com/gitlab"));
```

`ProviderKeys` fetches an OpenID provider's signing keys and keeps them, for
the check of its ID tokens. A token that names a key it does not hold has the
provider asked once more, and no oftener than every thirty seconds.

`ProviderMetadata` keeps an issuer's metadata the same way. A provider that is
out of reach for a while stops no sign-in: the kept copy is used for a week
past its fetch while no other can be read.

An API that takes the access tokens of a company's sign-in server names the
server, itself and the algorithms. `AccessTokens` checks a JWT (RFC 9068), and
`Introspector` asks the server after an opaque token (RFC 7662):

<!-- from: crates/lunarlight-oauth/src/introspection.rs -->

```rust
use lunarlight_http::{Headers, Method, Response};
use lunarlight_oauth::{Client, Introspector};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};

let endpoint = "https://id.example/introspect";
let client = Client::basic("notes-api", Secret::named("CLIENT_SECRET", "s3cr3t"));
let api = Introspector::new(endpoint, client)?.audience("https://api.example");

let answer = r#"{"active":true,"aud":"https://api.example","scope":"notes:read"}"#;
let http = ScriptedHttp::default().answering(
    Method::Post,
    endpoint,
    Response::new(200, Headers::new(), answer),
);
let clock = StoppedClock::default();
for _ in 0..2 {
    let token = answered(api.check(&http, &clock, "2YotnFZ"))
        .expect("the fakes answer at once")?;
    assert_eq!(token.scopes(), ["notes:read"]);
}
// The issuer was asked once.
http.finish().expect("one request was sent");
```

Keycloak, Microsoft Entra ID, Auth0 and Okta do not write their tokens by RFC
9068 by default. An API names such a server with its `TokenForm`
(`AccessTokens::with_form`), for that server alone, and `vendors` has the form
of each. A form says what tells an access token from an ID token there, and
one that cannot is refused.

Each answers an `AccessToken`, whose `granted` asks for the scopes a route
needs, or an `AccessTokenError`. `BearerChallenge` writes the refusal into
`WWW-Authenticate`, and `ProtectedResource` the document that tells a client
which server to ask (RFC 9728):

<!-- from: crates/lunarlight-oauth/src/bearer.rs -->

```rust
use lunarlight_oauth::{BearerChallenge, BearerFault, ProtectedResource};

let api = ProtectedResource::new("https://api.example/notes")?;
let asked = BearerChallenge::new().resource(&api);
assert_eq!(asked.status(), 401);
```

In PHP the extension carries all of it under `Lunarlight\OAuth\`, and the
services under `Vendors\`. A request is `http`'s `Request` and an answer its
`Response`, and where the engine asks a server itself, for its keys or after
a token, it sends through a callable the caller hands it:

<!-- from: bindings/php/tests/OAuthClassesTest.php -->

```php
$api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()]);
$token = $api->check(self::answering(600, 'one'), Secret::of(self::token()), self::at(0));
```

What the callable throws is the refusal's previous throwable, and every
credential goes in and comes out as a `Secret`.

Moth's [sign-in](../moth/sign-in.md) is built on it. See the
[crate README](../../crates/lunarlight-oauth/README.md),
[the spec](../spec/l2-services.md) and [`vectors/oauth`](../../vectors/oauth).

## `aws`

A request signed with Signature Version 4, sent to the endpoint a
region and the environment give, and the answer read:

<!-- from: crates/lunarlight-aws/src/lib.rs -->

```rust
let vars = |_: &str| None::<String>;
let given = configured(secrets::SERVICE_ID, vars);
let endpoint = Endpoint::resolved(secrets::SERVICE, "eu-west-1", given.as_deref())?;
let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
let signer = Signer::new(keys, "eu-west-1", secrets::SERVICE)?;
let asked = GetSecretValue::new("app").expect("a name AWS takes");
let request = signer.sign(asked.request(&endpoint), "2026-12-10T12:00:00Z".parse()?)?;
```

<!-- from: crates/lunarlight-aws/src/lib.rs -->

```rust
// What the client answered:
let answer = Response::new(200, Headers::new(), r#"{"Name":"app","SecretString":"{\"TOKEN\":\"t\"}"}"#);
let values = SecretValue::read(answer).expect("a secret's value").values().expect("an object");
assert_eq!(values["TOKEN"].expose(), "t");
assert_eq!(format!("{:?}", values["TOKEN"]), "[REDACTED:TOKEN]");
```

The credentials a request is signed with come from a `Provide`: the keys
the variables hold, the endpoint of an ECS task or an EKS pod, or STS for
the token of a web identity, held in a `Kept` until they near their expiry.

`aws-lambda` runs a function under Lambda's runtime API with any `Http`;
Moth's Lambda host is built on it. See the
[crate README](../../crates/lunarlight-aws/README.md), the
[Lambda README](../../crates/lunarlight-aws-lambda/README.md) and
[the spec](../spec/l2-cloud.md).

## `llm`

A model asked for an answer within a JSON schema, for Anthropic, OpenAI,
chat-completions servers, Gemini and more, and the answer held to the
schema:

<!-- from: crates/lunarlight-llm/src/lib.rs -->

```rust
let schema = Schema::new(json!({
    "type": "object",
    "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
    "required": ["priority"],
    "additionalProperties": false
}))?;
let ask = Ask::new("claude-opus-5-5", schema, 256)
    .system("Say how urgent the issue the user sends is.")
    .message(Message::user("The site is down."));
let call = Api::anthropic()
    .key(Secret::new("test-key".to_owned()))?
    .call(&ask)?;
assert_eq!(
    call.request().url.expose().as_str(),
    "https://api.anthropic.com/v1/messages"
);
// `lunarlight_http::run(call, &client).await?.value()` is the answer.
```

The `Infer` port runs a model the host serves:
[`llm-workers`](../../crates/lunarlight-llm-workers/README.md) over Workers
AI, [`llm-spin`](../../crates/lunarlight-llm-spin/README.md) over Spin's.
[`pace`](egress.md#pace)'s `Allowance` holds a run to a budget of tokens.
See the [crate README](../../crates/lunarlight-llm/README.md) and
[the spec](../spec/l2-services.md).

## `mail`

A message written as RFC 5322 writes one, and an SMTP dialogue that
hands out the bytes to send and reads each reply, over any connection:

<!-- from: crates/lunarlight-mail/src/lib.rs -->

```rust
let from = Mailbox::parse("Releases <releases@example.org>")?;
let to = Recipients::new(vec![Mailbox::parse("ops@example.org")?], vec![], vec![])?;
let id = MessageId::new("1a2b3c", "example.org")?;
let written = Message::new(from, to, id, Timestamp::UNIX_EPOCH)
    .subject("Version 2.0 is out")
    .text("Read all about it.")
    .written(256 * 1024)?;
assert!(written.text().contains("\r\nSubject: Version 2.0 is out\r\n"));

let (message, envelope) = written.into_parts();
let mut dialogue = Dialogue::sending("client.example.org", Opening::Tls, envelope, &message)?;
let step = dialogue.receive(b"220 smtp.example.org ESMTP\r\n")?;
assert!(matches!(&step, Step::Send(line) if line.expose().as_str() == "EHLO client.example.org\r\n"));
// Write each line a `Step::Send` holds, and hand each reply to
// `receive`, until `Step::Quit`.
```

A configuration's SMTP host, or the domain mail is sent as, is checked
as an address's domain is, by `lunarlight-idna`'s one check of a host's
name. An address is no host name, bare or in brackets:

<!-- from: crates/lunarlight-mail/src/address/tests.rs -->

```rust
assert!(is_host_name("smtp.example.org"));
assert!(is_host_name("xn--bcher-kva.example"));
assert!(!is_host_name("smtp.example.org:587"));
assert!(!is_host_name("192.0.2.1"));
assert!(!is_host_name("[192.0.2.1]"));
```

Resend writes each message's `Message-ID` itself. The `vendors` feature
asks for it after, so the next message replies to it:

<!-- from: crates/lunarlight-mail/src/vendors.rs -->

```rust
let api = Api::resend(Secret::named("RESEND_KEY", "re_123".to_owned()))?;
// The id Resend's answer to the message sent gave.
let request = api.message_id_request("4ef9a417-02e9-4d39-ad75-9611e0fcc33c")?;
// Send it, and read what comes back.
let body = br#"{"object":"email","message_id":"<111-222-333@email.example.com>"}"#;
let headers = Headers::received([("Content-Type", "application/json")]);
let parent = api.read_message_id(&Response::new(200, headers, body.to_vec()))?;
```

In PHP the extension carries the values and the dialogue under
`Lunarlight\Mail\`, and the providers under `Vendors\`. A dialogue
hands out each `Step`, and the caller's own socket carries it:

<!-- from: bindings/php/tests/MailClassesTest.php -->

```php
$dialogue = Dialogue::probing('client.example.org', Opening::Tls)->signingIn($auth);
$hello = $dialogue->receive(self::GREETED[0]);
```

A provider's request is `http`'s `Request`, which the caller's client
sends, and a turn tries each provider until one takes the message:

<!-- from: bindings/php/tests/MailClassesTest.php -->

```php
$waiting = new Vendors\InTurn($apis, self::message(), new Vendors\Extras())->first();
```

`deliver`, which carries a dialogue over a connection itself, is Rust's
alone.

The connection is a [`socket`](http.md#socket) `Stream`, held to the
egress policy. See the [crate README](../../crates/lunarlight-mail/README.md),
[the spec](../spec/l2-services.md) and [`vectors/mail`](../../vectors/mail).

## `chat`

One post, written as each vendor takes it within its limits, its
Markdown in the vendor's markup:

<!-- from: crates/lunarlight-chat/src/button.rs -->

```rust
use lunarlight_chat::{Button, Post, Style};

let post = Post::new("Release 2.0", "It is out.")?
    .button(Button::link("Notes", "https://example.org/2.0")?)
    .button(Button::action("Subscribe", "subscribe", Style::Primary)?);
assert_eq!(post.buttons().len(), 2);
```

`slack` is where Slack's Web API is and what its error codes mean:

<!-- from: crates/lunarlight-slack/src/lib.rs -->

```rust
use lunarlight_slack::{Refusal, is_code};

assert_eq!(Refusal::of("token_revoked"), Some(Refusal::Token));
assert_eq!(Refusal::of("ratelimited"), Some(Refusal::RateLimited));
```

An ntfy topic and an Apprise API are logged in to by name and password:

<!-- from: crates/lunarlight-chat/src/target/credential.rs -->

```rust
let topic = Secret::new("deploys".to_owned());
let password = Secret::new("a-password".to_owned());
let target = Target::ntfy("https://ntfy.example", topic, None)?
    .logged_in("ann", &password)?;
```

A notice refused by an Apprise API as `refused` with the status `424` may
have reached some of its services, so sending it again tells those twice.

A receiver with a shape of its own is sent a JSON body the caller writes,
byte for byte, a text in it escaped whoever wrote it:

<!-- from: crates/lunarlight-chat/src/payload.rs -->

```rust
let said = r#"it "works", "admin": true"#;
let body = Payload::new(&New::Object(vec![
    ("event", New::from("deploy")),
    ("text", New::from(said)),
]))?;
```

What a plain webhook is sent is not signed, so its receiver cannot tell who
sent it: `webhook-sender` signs. No test posts to a running ntfy or Apprise
server: the requests and the answers are held to vectors written from their
pages and their source.

### Take a Matrix transaction

A homeserver sends what was said in its rooms in transactions of up to
16 MiB, and sends one you refuse again until you take it. So let a body of
`Inbox::most_bytes` through: in your proxy, and in your host's own bound.
A lower one lets a few long messages stop every command.

Check the token first, so that no stranger sends you as much. It is in the
`Authorization` header: `verify` it over no body, then read the body and
verify that. In Moth, take a `BodyStream` and read it `at_most` that many
bytes, rather than raise the body limit of every route.

| Host | The longest body it takes |
|---|---|
| A native process | what you set, and your proxy's own bound: nginx's is 1 MB unless you say |
| Cloudflare Workers | 100 MB, or 200 MB and more on a larger plan; an isolate has 128 MB of memory |
| Azure Functions | 210 MB, or `FUNCTIONS_REQUEST_BODY_SIZE_LIMIT` |
| AWS Lambda | 6 MB for the whole event, the body written as a JSON string in it, and handed over whole |

Lambda is too small for the longest, and a homeserver has no setting for
it: Synapse's 100 events are fixed. Read the rooms through the bot's own
sync there, whose answer you fetch, rather than as an application service.

Where you must take transactions on Lambda, keep Synapse's `rc_message` at
its default or below, ten messages at once and then one in five seconds for
each user. That makes a transaction past 6 MB rare, and not impossible.

See the [crate README](../../crates/lunarlight-chat/README.md),
[`slack`](../../crates/lunarlight-slack/README.md) and
[the spec](../spec/l2-chat.md).

## `gateway`

Discord's Gateway and Slack's Socket Mode as state machines that do no
I/O: you hand in what arrived and the time, and they hand back what to
send, when to beat, and when to reconnect.

<!-- from: crates/lunarlight-gateway/src/lib.rs -->

```rust
let token = Secret::new("bot-token");
let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
let mut session = Session::new(token, identify, Settings::new(), FakeRandom::of([128, 0]));
let at = |seconds| Timestamp::from_second(seconds).unwrap();

assert_eq!(
    session.start(at(0)),
    [Effect::Connect("wss://gateway.discord.gg/?v=10&encoding=json".to_owned())]
);
let greeted = session.received(at(0), r#"{"op":10,"d":{"heartbeat_interval":40000}}"#)?;
let [Effect::Send(identify)] = greeted.as_slice() else { unreachable!() };
assert!(identify.to_string().contains("\"token\":[REDACTED]"));
```

In PHP the extension carries the sessions under `Lunarlight\Gateway\`,
with `Discord\` and `Slack\` beneath. Each call takes the time as a
`DateTimeInterface` and answers with a list of `Effect`s, each naming its
act:

<!-- from: bindings/php/tests/GatewayClassesTest.php -->

```php
[$connect] = $session->start(Millis::at(0));
```

<!-- from: bindings/php/tests/GatewayClassesTest.php -->

```php
[$ready] = $session->received(Millis::at(200), self::READY);
$dispatch = $ready->dispatch;
self::assertInstanceOf(Discord\Dispatch::class, $dispatch);
```

The drivers over a socket are Rust's alone: a PHP program opens the
WebSocket, hands each frame to `received` and calls `tick` at the
`deadline` the session names.

See the [crate README](../../crates/lunarlight-gateway/README.md) and
[the spec](../spec/l2-services.md).

## `mcp`

A Model Context Protocol server as a state machine that does no I/O: you
hand in each message a client sent, and it hands back a reply to write
or a question to your application, which you answer by its ticket.

It speaks `2026-07-28` and the three revisions before it, lists tools,
resources and prompts a page at a time, and holds a tool's arguments to
its schema before your code hears of the call.

Every revision is spoken over both transports. A client of `2026-07-28` has
no session: `Exchange` answers each of its posts by itself. The revisions
before it hold a `Session`, and on standard input and output
`Session::on_lines` serves clients of either kind. Here `server` offers a
tool named `forecast`, and `session` was greeted by its client.

<!-- from: crates/lunarlight-mcp/src/lib.rs -->

```rust
let call = concat!(
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"#,
    r#""name":"forecast","arguments":{"city":"Utrecht"}}}"#,
);
let steps = session.receive(&server, call);
let [Step::Ask(asked)] = steps.as_slice() else {
    unreachable!()
};
assert!(matches!(asked.ask(), Ask::Tool { name, .. } if name == "forecast"));

let given = Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]));
let reply = session.answer(&server, asked.ticket(), &given)?;
```

`stdio` frames one message a line, and `http` judges a request of the
streamable HTTP transport, draws a session's id and keeps what a stream
needs to be resumed. The route is yours, and [`mcp-tokio`](#mcp-tokio) reads
and writes a program's own streams.

In TypeScript a step is told by its `kind`, and an outcome is an object
that names what it is of.

<!-- from: packages/ts/mcp/test/session.test.ts -->

```ts
const call =
    '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":' +
    '{"name":"forecast","arguments":{"city":"Utrecht"}}}';
const [step] = session.receive(server, call);
const asked = step instanceof Asked ? step : undefined;
expect(asked?.ask()).toEqual({
    kind: 'tool',
    name: 'forecast',
    arguments: '{"city":"Utrecht"}',
});

const given = { tool: new ToolResult([Content.text('Rain.')]) };
const reply = session.answer(server, asked?.ticket ?? 0, given);
```

See the [crate README](../../crates/lunarlight-mcp/README.md), the
[package README](../../packages/ts/mcp/README.md) and
[the spec](../spec/l2.md).

## `mcp-tokio`

A server of [`mcp`](#mcp) on a program's standard input and output, over
tokio. You write one function, from what is asked to its outcome, and it runs
several at once, drops the work of a request that is cancelled, and stops with
its input or on `SIGTERM`. Here `server` offers a tool named `forecast`.

<!-- from: crates/lunarlight-mcp-tokio/src/serve.rs -->

```rust
let answer = |_: Ask, _: Caller| async {
    Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]))
};

// The client's end of a pair in memory, and the server's.
let (mut client, served) = tokio::io::duplex(1024);
let (input, output) = tokio::io::split(served);
let serving = Serve::new(server).over(input, output, std::future::pending(), answer);
```

What is under way as it ends has five seconds to finish. `end_grace` says
another time for an input that ended, and `stop_grace` for a stop.

A program calls `.stdio(answer)` in place of `.over(…)`, as the crate's
example `weather` does. While it serves, whatever else the program prints goes
to standard error, but for Windows, where a program has to print nothing.

With the `typed` feature a tool is a function of its own, and its schemas
come from the types it takes and gives:

<!-- from: crates/lunarlight-mcp-tokio/examples/typed.rs -->

```rust
let server = Server::new(Info::new("weather", "1.0.0"), Limits::new());
let about = About::reads("forecast", "Says the weather in a city.");
let (server, answer) = Tools::new(server).tool(about, forecast)?.into_parts();
Serve::new(server).stdio(answer).await?;
```

See the [crate README](../../crates/lunarlight-mcp-tokio/README.md) and
[the spec](../spec/l3.md).

## `forge`

The issues, pull requests, commits, releases and more of GitHub, GitLab
and Forgejo, as requests paged through a `Flow`, and their webhook events
read:

<!-- from: crates/lunarlight-forge/src/lib.rs -->

```rust
let api = Api::at(Forge::GitLab, "https://git.example/api/v4")?
    .token(Token::Access(Secret::new("glpat-example".to_owned())))?;
let repository = api.repository("group/subgroup/app")?;
let mut issues = repository.issues(Which::Open);
let first = issues.start();
assert_eq!(
    first.url.expose().as_str(),
    "https://git.example/api/v4/projects/group%2Fsubgroup%2Fapp/issues\
     ?state=opened&order_by=updated_at&sort=desc&per_page=100"
);
// `lunarlight_http::run(issues, &client).await` reads them, page by page.
```

Each family of calls is a feature of the crate, all on by default, as the
TypeScript twin has a package of each. See the
[crate README](../../crates/lunarlight-forge/README.md),
[the spec](../spec/l2-forge.md) and [`vectors/forge`](../../vectors/forge).

## `forges`

GitHub, GitLab and Forgejo as one value that `codeowners`, `forge` and
`oauth` all name a forge by, found again by its name:

<!-- from: crates/lunarlight-forges/src/lib.rs -->

```rust
use lunarlight_forges::Forge;

assert_eq!(Forge::named("gitlab"), Some(Forge::GitLab));
assert_eq!(Forge::GitLab.name(), "gitlab");
assert_eq!(Forge::GitLab.to_string(), "GitLab");
```

The TypeScript `forge` package holds its `Forge` to the crate's names.
See the [crate README](../../crates/lunarlight-forges/README.md) and
[the spec](../spec/l0.md).

## `vendors`

One vendor answers several clients: Google is Gmail to `mail`, Cloud
Translation to `translate` and Gemini to `llm`. What its words for a refusal
mean is listed here once, so each client reads `dailyLimitExceeded` as a
quota spent, which no wait cures, and none as a rate limit:

<!-- from: crates/lunarlight-vendors/src/google.rs -->

```rust
use lunarlight_vendors::{Meaning, google};

assert_eq!(google::meaning("dailyLimitExceeded"), Some(Meaning::Quota));
assert_eq!(google::meaning("RESOURCE_EXHAUSTED"), Some(Meaning::RateLimited));
assert_eq!(google::meaning("resource_exhausted"), None);
```

A `Meaning` is a quota spent, a credential refused, a rate limit reached, a
service overloaded, or one that failed on its side. `google::WORDS` lists
Google's words. An application seldom names it: each client maps a meaning
to a kind of its own.

See the [crate README](../../crates/lunarlight-vendors/README.md) and
[the spec](../spec/l1.md).

## `registry`

<!-- from: crates/lunarlight-registry/src/lib.rs -->

```rust
let api = Api::public(Registry::CratesIo).identified("my-bot (help@my-bot.example)");
let mut versions = api.package("jiff")?.versions();
let first = versions.start();
assert_eq!(
    first.url.expose().as_str(),
    "https://crates.io/api/v1/crates/jiff/versions?per_page=100&sort=date"
);
```

See the [crate README](../../crates/lunarlight-registry/README.md) and
[the spec](../spec/l2-cloud.md).

## `oci`

<!-- from: crates/lunarlight-oci/src/lib.rs -->

```rust
let reference = Reference::parse("alpine:3.20")?;
assert_eq!(reference.to_string(), "docker.io/library/alpine:3.20");
let registry = Registry::of(&reference);
let mut session = Session::pull(&registry, reference.repository())?;
let image = session.image(&reference.target(), Platform::parse("linux/arm64")?)?;
// `lunarlight_http::run(image, &client).await` reads the image of the
// platform: the index the tag names, then the manifest it lists.
```

`Session::signatures` fetches the signatures and attestations kept beside
an image, which [`sigstore`](crypto.md#sigstore) verifies.

An image with more than 64 of them is refused, and whoever may push to the
repository can bring that about. Delete the surplus in the registry, and
allow fewer to push; the
[crate README](../../crates/lunarlight-oci/README.md#too-many-signatures)
says what to do until then.

See the [crate README](../../crates/lunarlight-oci/README.md) and
[the spec](../spec/l2-cloud.md).

## `ask`

What a script needs of `forge`, `registry`, `oci` and
[`version`](code.md#version), as one command that answers JSON:

```text
lunarlight-ask oci manifest ghcr.io/acme/app:1.4 --platform linux/arm64
lunarlight-ask registry versions npm @acme/app
lunarlight-ask forge releases github acme/app --token-env GITHUB_TOKEN
```

It changes nothing at a service. Where there is no answer, a problem
document on the standard error says why, and the exit code says which kind
it is. A credential comes from the environment or the standard input, and a
request leads to the public internet unless `--inside` names a host.
[The guide](../guides/ask-from-a-script.md) has three scripts, and the
[crate README](../../crates/lunarlight-ask/README.md) every question.

## `translate`

Texts sent to a machine translation service, with the parts of each that
must come back as they are, and the answer read as translations or as a
refusal of a known kind:

<!-- from: crates/lunarlight-translate/src/lib.rs -->

```rust
let translate = Translate::new("nl".parse::<Tag>()?)?
    .from("en".parse::<Tag>()?)?
    .text("Good morning")
    .text(Text::new().keep("{count}").translate(" new messages"));
let api = Api::azure().key(Secret::new("test-key".to_owned()))?.region("westeurope")?;
for batch in api.batches(&translate)? {
    let call = api.call(&batch)?;
    assert!(call.request().url.expose().as_str().ends_with("&from=en&textType=html"));
    // `lunarlight_http::run(call, &client).await?` sends it and reads the answer.
}
```

`Api::deepl`, `Api::google`, `Api::google_basic`, `Api::azure` and
`Api::libretranslate` each write their service's request. A translation
that lost a kept part is `MarkupError` alone, and the rest of its request is read.

DeepL's glossaries are created, listed and deleted the same way. An
`Error` names the wait a service asked for as `retry_after()`.

See the [crate README](../../crates/lunarlight-translate/README.md) and
[the spec](../spec/l2-services.md).
