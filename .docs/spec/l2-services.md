# Lunarlight — specification, L2 engines that speak to services

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines
whose work is another service's requests and answers; the others are in
[L2 engines](l2.md), which lists every page of the layer.

Those that speak to a cloud or a registry are in
[L2 engines that speak to clouds and registries](l2-cloud.md), and the
one that speaks to GitHub, GitLab and Forgejo in
[the L2 engine that speaks to a forge](l2-forge.md).

## L2 `lunarlight-oauth` (Rust + TS, ext)

- A client secret, a refresh token or an assertion bound to hosts holds
  the request it is written into to them, in Basic and in the body
  alike.
- OAuth 2.0 token requests as `http::Request` values, and their answers
  read: client credentials, a refresh token, a JWT presented as the grant
  (RFC 7523), a token `Exchange` (RFC 8693), the authorization code
  with its PKCE verifier (RFC 7636), and a device's code (RFC 8628). A
  `Client` proves itself by its secret in Basic or in the body, or by a
  JWT a federated credential trusts in place of a secret; a secret Basic
  cannot carry is refused as a setting, never sent without. An
  `Assertion` is written and signed through `crypto::jws`, by `crypto`'s
  `Signer`, its claims in the order RFC 7523 lists them or in one the
  caller names (`Assertion::order`).
- A request's body is written in the order RFC 6749 lists its parameters
  in and as the URL Standard writes a form, unless the caller names an
  order (`Grant::order`) or RFC 3986's unreserved characters
  (`Encoding::Unreserved`). The caller may narrow the bound its answer is
  read within (`Grant::within`) and name its `User-Agent`
  (`Grant::identified`).
- A device's grant (RFC 8628): `DeviceAuthorization` asks for the
  codes, its body the client's parameters and then the `scope`, as the
  RFC lists them, and `Device` reads them, the device code, the user code
  and the URI that carries it each a `Secret`, the verification URIs held
  as an endpoint is, and a `verification_url` read where there is no
  `verification_uri`, as some services name it. `Polling` reads each
  answer of the token endpoint as the token, or as none, and the device
  waits its interval, five seconds unless the service said and a second
  at least, since an interval of none would ask again at once: a pending
  answer keeps it, `slow_down` lengthens it and every one after by five
  seconds, or to the interval the answer states where that is longer, a
  request with no answer doubles it, and every other refusal ends the
  polling, named by its code. It reads no clock: the caller waits.
- A token revoked (RFC 7009): `Revocation` writes the `token`, its
  `token_type_hint` and the client's proof, and reads any success as
  revoked without reading its body, `429` as `rate_limited` and `503` as
  `busy`, and any other status as a refusal named by its code. Neither the revocation by
  `GET` nor its callback is written: it sends the token in a URL.
- `DeviceAuthorization` and `Revocation` are written as a `Grant` is, and
  take the same settings: an order, an encoding, a bound, an agent, plain
  `http` allowed, and a `preview`.
- `Grant::preview` writes a grant's request with every credential it
  carries left empty, whatever each holds: the refreshing request, the
  asserting one and every other, as a `Preview` of its method, URL,
  headers and body that is no `Request`, so no `Http` sends it. It is
  refused what the request is refused but an empty credential, which the
  request refuses. What an `Assertion` signs is its `signing_input`,
  written with no key, and the assertion it signs is a credential, left
  empty in the asserting request's preview.
- A `Token` is read with each token a `Secret` and the body wiped once
  read; a refusal is named by its code alone, and nothing else the
  service said is repeated. `Held` holds an access token until a margin
  before its end, by the `Clock` it is handed, or a token the caller read
  until the instant it names (`Held::keep_until`). Whether it holds one
  is answered at the clock's now, or at an instant the caller gives with
  no clock (`Held::current_at`), by the one rule.
- `Metadata` is a server's discovery document (OpenID Connect Discovery
  1.0, RFC 8414), read only for exactly the issuer asked. `WellKnown`
  asks for it at the issuer with every `/` at its end removed, as both
  specifications remove "any terminating `/`"; the issuer the document
  must name is still the one written. Every endpoint it names is held to
  the rule below, or only those the caller names
  (`Metadata::read_endpoints`), which are the only ones it then holds: an
  endpoint nothing is sent to is no danger. A refusal names the endpoint
  and what is wrong with its URL, as `http`'s `Base` names the fault of
  every URL refused here.
- Every URL a credential is sent to is held to `http`'s `Base`: `https`,
  or `http` to this machine alone, unless the caller allows plain
  `http` to any host (`Grant::allowing_http`,
  `DeviceAuthorization::allowing_http`, `Device::read_allowing_http`,
  `Revocation::allowing_http`, `Authorization::allowing_http`,
  `WellKnown::url_allowing_http`, `Metadata::read_allowing_http`,
  `Introspector::new_allowing_http`, `ProtectedResource::new_allowing_http`
  and its `read_allowing_http`), for a service on a network it trusts that
  serves no TLS.
- `ProviderKeys` fetches the keys an `OpenID` provider signs with (RFC
  7517) through the `Http` and the `Clock` it is handed, and keeps them. It
  is made from a `Metadata` alone, so its URL is the `jwks_uri` of a
  document read for the issuer asked, over `https` or on this machine. Its
  request carries that host as a bound secret's, so a client follows no
  redirect to another host or to plain `http`.
- A set is kept as long as its answer's `Cache-Control` says, its `max-age`
  less its `Age` (RFC 9111), within five minutes and a day. While none can
  be fetched it is used until it is two days old, and never after. One
  request is under way at a time; who comes meanwhile is given a key the
  kept set holds, and waits otherwise.
- A key that is not held is asked for once more, no sooner than thirty
  seconds after the last request, whoever asks. The same least time stands
  after a failure, which is answered again until it has passed. An answer is
  read within 256 KiB and 64 keys. The caller sets each of these.
- It gives a set of the one key a token names that is for the token's
  algorithm (`key`), or reads both from the token's header (`key_of`):
  `unknown_key` where the provider publishes none of that id, `unfit_key`
  where it is for another algorithm or use, and `unanswered` where nothing
  answered. A token that names no key has the only one. `vectors/oauth/keys/`.
- `AccessTokens` is the JWT access tokens an API takes, by RFC 9068 held to
  RFC 8725. The API names the issuers, by their `ProviderKeys`, its audiences
  and the algorithms; none of a shared secret is taken. What a token says of
  its issuer only picks among those named, and a key it carries or links to is
  never read.
- A token is asked its form, its algorithm, its issuer, its `typ` (`at+jwt`, or
  `application/at+jwt`), its claims, its audience and its times, a minute
  either side by default, and then its signature. The claims are one JSON
  object, each once, with every one RFC 9068 requires. So keys are asked for a
  token that could pass alone, and an ID token never passes for one.
- `TokenForm` is how one named issuer writes its tokens where it does not write
  them as RFC 9068 does, which stays the default for every other
  (`AccessTokens::with_form`, `of_form`). It says where the client, the id, the
  scopes and the roles are. It changes nothing of the audience, the times, the
  algorithm or the signature.
- A form whose `typ` is `JWT` or absent says what tells an access token from an
  ID token: a claim no ID token of the issuer makes, a claim's text, or an
  audience that is not the token's own client. One that says nothing, or names a
  claim an ID token may make, is refused as `bad_setting`. A token with a
  `nonce`, an `at_hash` or a `c_hash` is an ID token to any of them.
- An issuer with a `{` or a `}` beside a form is a template, the issuer of no
  token, and is refused. A form may be of one issuer alone, and may name an
  audience whose tokens others cannot check. `vectors/oauth/access/form/`.
- `Introspector` asks an issuer after an opaque token (RFC 7662), as a
  `Client`, its answer read within 64 KiB. Where the API names the issuer or an
  audience, `active` alone is refused. An answer that says another `token_type`
  than `Bearer` is refused, as a refresh token is active too.
- An answer that lets a token through is kept under the token's SHA-256 for
  thirty seconds by default and five minutes at most, never past its `exp`, and
  1024 of them at most, the oldest let go of first.
- An answer that refuses one is kept too, as RFC 7662 lets any answer be
  (sections 2.2 and 4), for ten seconds and no longer than the others, in a
  table of 1024 of its own. A token that is not valid yet, or that was not
  checked, is asked after again. `Introspector::keep_refused` keeps them for
  less, and none at zero, where a token has to work the moment it is given.
- `Introspector::prefix` names what the issuer's tokens start with. One that
  starts otherwise is `malformed`, and nobody is asked after it.
- Either answers an `AccessToken`: the issuer, the audiences, the subject, the
  client, the times, the scopes, and the roles, groups and entitlements, each a
  text or RFC 7643's object with a `value`. `granted` asks it for scopes. Its
  `Debug` shows no subject.
- A token with a `cnf`, or that its issuer calls a DPoP token (RFC 9449), is
  `bound`, and never taken as a bearer token. An `AccessTokenError` has a kind of its own
  for each check, and `unchecked` where the issuer could not be asked, which is
  no fault of the token's.
- What an `Error` or an `AccessTokenError` says is a message of the
  crate's catalog, and
  `said()` its id with its arguments. Each part after a reason, such as a status
  or a wait, is a message that begins with the one before; a service's error code
  and a signer's words are private.
- `ProtectedResource` is an API's metadata (RFC 9728): written as compact JSON
  by the API, whose URL it names, and read by a client for exactly the
  identifier it asked, each authorization server held to the rule above.
  `signed_metadata` is not read.
- `BearerChallenge` writes the `WWW-Authenticate` of RFC 6750: `realm`, `error`,
  `scope` and `resource_metadata`. It says `invalid_token` for every refusal
  but a missing scope, `insufficient_scope`, and never why. `vectors/oauth/access/`,
  `introspection/`, `resource/` and `challenge/`.
- It sends nothing but the requests for those keys and after a token, reads no
  clock of its own and names no service's address: the caller hands over the
  endpoint, the clock and the client.
- `vendors`, a feature that is off by default, names the addresses of the
  services most callers ask, apart from the engine, which takes them like
  any other: the Microsoft identity platform in each of Microsoft's clouds,
  for a tenant checked before it is written into a path, with the issuer a
  tenant named by its id is read for, under the cloud's own issuer host;
  Google; and the forges.
- `vendors` also has a `token_form` for Keycloak, Microsoft, Auth0 and Okta,
  each cited from the vendor's own documentation. Keycloak's access token is told
  by its claim `typ` of `Bearer`, Microsoft's by `azpacr` or `scp`, Auth0's by an
  audience that is not its client, and Okta's by `cid`.
- Microsoft's form is of one tenant, named by its id in a `Cloud`, and never
  takes a token for Microsoft Graph. Okta's is of a custom authorization server,
  and never of an organization's own. `vectors/oauth/vendors/access/`.
- `vendors::forge::Instance` is GitHub, GitLab or Forgejo on its public host
  or at a base of one's own, and names its authorization and token endpoints
  and its issuer. A base is held as `http`'s `Base` holds one, to `https`
  alone, with no login, query or fragment. It may have a path on GitLab and
  Forgejo, and none on GitHub. The scopes a sign-in asks for are `forge`'s
  `identity_scopes`. `vectors/oauth/vendors/forge/`.
- It names where a device asks for its codes, on GitHub and GitLab, and where
  a token is revoked and says what it is, on GitLab, and none where the forge
  has no such endpoint. `TokenInfo` asks the last with the token in a header
  and reads whose it is, its scopes, how long it lasts and its application.
- Each takes the client's secret in the body and a PKCE challenge of `S256`,
  which GitHub documents for no Enterprise Server, and answers JSON where
  `Accept` asks, as every `Grant` does. GitLab and Forgejo are `OpenID`
  providers with a discovery document at their issuer; GitHub issues no ID
  token, so its issuer is none.
- The TypeScript package is pure, and writes and reads the same requests
  and answers; `vendors` is an entry of its own. It reads JSON, URLs and
  keys with the `json`, `http` and `crypto` packages. Vectors under
  `vectors/oauth/`.
- PHP's extension carries all of it under `Lunarlight\OAuth\` and
  `Vendors\`: a request `http`'s `Request` and an answer its `Response`, a
  date a `DateTimeInterface`, a clock its `Clock` or PSR-20's, and every
  credential, a token presented to an API among them, `secret`'s `Secret`,
  taken as a `SensitiveParameter`. Where the engine asks a server itself,
  for a provider's keys or after an opaque token, it sends through a
  callable that takes a `Request` and answers its `Response`; what the
  callable throws is nothing answered, with the throw as the previous
  throwable, and an answer that is no `Response` a `TypeError`.

## L2 `lunarlight-mail` (Rust + TS, ext)

- A credential bound to hosts signs in to those alone: `deliver`
  refuses before it dials, and the error's connection keeps the
  `Misdirected`. A connection that stays plain is one only a binding
  that takes plain takes.
- A message written as RFC 5322 writes one: its date, sender, recipients
  and `Reply-To` as `Mailbox`es read from what a person types, a subject
  and names as RFC 2047 encoded-words where they are not plain ASCII,
  every field folded within 78 characters, a plain-text body and an HTML
  alternative in the quoted-printable encoding, its threading fields, and
  fields of the caller's own, none of them one the message writes itself.
- Attachments, each a part after the text in a `multipart/mixed` message:
  its media type checked and written in lower case, its name written as
  RFC 2231 writes it in `Content-Disposition` and as RFC 2047 does in
  `Content-Type`'s `name` for the readers that read it nowhere else, and
  its bytes in base64 in lines of 76. An inline part is one the HTML shows
  by its content id, written beside the HTML in a `multipart/related` part
  (RFC 2387), so a reader of the plain text lists none of them; a message
  with an inline part and no HTML is refused. A name, a media type or a
  content id that could end a line, close a parameter or name a boundary
  is refused, and so is a
  name that hides or reorders text. `MOST_FILENAME`, `MOST_MEDIA_TYPE` and
  `MOST_ATTACHMENTS` bound them, and `written(most)` refuses a message
  over its bound before its attachments are encoded.
- No text a message is handed adds a field, a recipient or a part.
- `is_host_name` is the check an address's domain, a message id's domain,
  the name a client greets with and Mailgun's domain are held to, public
  for a configuration's SMTP host. It is `lunarlight-idna`'s check of a
  host's name: labels of ASCII letters, digits and hyphens of at most
  `MOST_LABEL` bytes, `MOST_DOMAIN` (253) in all, the last no number, and
  no trailing dot, `_`, address or character beyond ASCII. Vectors under
  `vectors/mail/host/`.
- `Dialogue` is one SMTP session that does no I/O: `EHLO`, STARTTLS as a
  step the caller performs (refused where the server does not offer it, or
  sends more before TLS begins), `AUTH` by `PLAIN`, `LOGIN` or `XOAUTH2`
  over a secured connection, `MAIL FROM`, `RCPT TO` and `DATA` with the
  message dot-stuffed, sent to every recipient or to none. `Replies` reads
  a server's replies within bounds.
- `deliver` carries a `Dialogue` over a connection a `socket::Dialer`
  makes: TLS from the first byte or turned on in place, nothing read ahead
  of TLS, and no credential written before it unless the dialogue allows
  cleartext, which the connection is held to as well. Each stage is waited
  for as long as RFC 5321 §4.5.3.2 asks, by the caller's `Clock` and
  `Timer`, and `Waits` sets each wait or lowers them together. `QUIT` is
  said whatever the outcome. A connection that fails or a server that
  falls silent is `Kind::Unanswered`, which says how far the connection
  got and whether the message may have arrived. It is Rust's alone, and so
  are its vectors under `vectors/mail/conversation/`.
- A password, a token and every `AUTH` line are secrets. An error names
  its kind, the stage, the server's codes and a recipient's place, never
  the server's words. Vectors under `vectors/mail/`.
- The `vendors` feature writes the HTTP request for Postmark, Resend,
  Mailgun, Microsoft Graph, Gmail and Amazon SES from a message `mail`
  builds, and reads each answer into the provider's id or a typed refusal
  (a refused recipient, a rate limit with its wait, a refused key, a
  provider down, a message too large). Gmail takes the message whole as
  an upload, `message/rfc822`, for `me` or a user by address, and into a
  thread (`Extras::thread`, its `threadId`) as a multipart upload; its
  success names the thread (`Sent::thread`), and its refusal the reason
  of its first error. An address beyond ASCII goes through Mailgun alone,
  the one provider that says it takes one. Amazon SES is signed
  by its caller with `aws` (`SES_SERVICE`), and its refusal is named as
  `aws::protocol::error_name` names one, a throttled one a rate limit. A Mailgun key HTTP Basic
  cannot carry (a control character in it) is refused when it is given
  (`bad_credentials`), never sent without, and so is a message that holds
  the boundary of Mailgun's form or Gmail's multipart upload
  (`holds_boundary`). Every bound is a
  public `MOST_*`. The TypeScript package carries it as its `vendors`
  entry.
- Resend writes each message's `Message-ID` itself, so `vendors` asks
  for it after: `Api::message_id_request` writes Resend's
  `GET /emails/{id}` and `Api::read_message_id` reads its `message_id` as
  a `MessageId`, or none where it is `null`, for the next message's
  `In-Reply-To`. A success that names no readable id is `bad_answer`, an
  id Resend never gives `bad_id`, and every such error is `read_back`: the
  message went out all the same. Vectors under
  `vectors/mail/vendors/message-id/`.
- `vendors::InTurn` sends a message through a list of providers in turn,
  sans-IO: each step hands out the request for the next provider that can
  carry the message and takes its answer, or the client's `HttpError`
  where nothing answered, which the refusal keeps (`unanswered_by`).
  A provider is passed over where it refuses for a reason another may not
  share (`Error::elsewhere`): its bounds, its rules, its key, its rate or
  its state, and where it leaves the request unanswered, a broken or
  timed-out connection among them. A refused recipient and an inline part
  with no HTML end the turn, and so does a request unanswered after it
  connected where the caller sends at most once (`at_most_once`). The
  `Outcome` keeps each refusal in turn and names each provider that may
  have sent the message without saying so (`perhaps_sent`). Vectors under
  `vectors/mail/vendors/turn/`; the TypeScript package carries it as
  `inTurn`.
- The TypeScript package is pure, with no wasm: mail is string work and a
  session that waits on its network, which the module would not make
  faster, and the package stays within 9 kB gzipped where a wasm module
  would add its encoders to the shared budget.
- What each refusal says is a message of the crate's catalog, and where in
  the dialogue it was, the codes and the sizes are messages around it.
- PHP's extension carries the values, the dialogue and `vendors` under
  `Lunarlight\Mail\` and `Vendors\`: a date a `DateTimeInterface`, a
  credential `secret`'s `Secret`, a provider's request `http`'s `Request`
  and its answer a `Response`. A dialogue's `Step` names what comes next
  as `Step::NEXTS` does. A credential, a line that signs in, what a
  message says and an attachment's bytes are secrets no dump prints;
  `deliver` is Rust's alone, as its vectors are.

## L2 `lunarlight-gateway` (Rust + TS, ext)

- Discord's Gateway and Slack's Socket Mode as sessions that do no I/O.
  A session is told the time with each call and answers with the effects
  to carry out, in their order: a WebSocket to open, a frame to send, a
  connection to close, an event for the caller, or a stop. The caller
  opens and closes the WebSocket, hands over each text frame and the close
  code a connection ended with, and calls `tick` at the time `deadline`
  names. Nothing waits inside a session, so one thread holds many.
- `discord::Session` identifies with the bot's token, beats at the interval
  Discord's greeting names, the first beat at a drawn share of it, tracks
  the sequence number, reconnects where a beat goes unacknowledged or
  Discord asks, resumes where Discord allows it and at the address it
  named, identifies afresh where it does not, and stops on the close codes
  reconnecting cannot help. What the caller sends is held to Discord's
  rate limit, with room kept for the beats, and what a session needs to be
  resumed is handed over, so a process that restarts takes it up again.
- A caller that keeps the time itself asks a Discord session how often it
  beats and whether Discord took it up, and may keep the wait before each
  reconnection: the session then tells a loss with no wait, counts none
  and connects when next ticked, keeping only the wait Discord asks for
  before a session starts afresh.
- `slack::Session` asks `apps.connections.open` for an address with the
  app-level token, as a request the caller sends through any `Http`, hands
  over each envelope for the caller to acknowledge, opens the next
  connection before Slack ends the one it holds and switches once Slack
  greets it, waits as Slack's rate limit says, and stops where Slack
  refuses the token or Socket Mode is off. Its request for a connection
  may name its sender in a `User-Agent`.
- A connection to Slack is taken to last an hour at most, `MOST_LIFETIME`,
  or what `Settings::lasts_at_most` says from ten minutes on: where Slack
  says longer, nothing, or less than those ten. So one that died without a
  word is replaced on a host that cannot ping. Slack's documentation shows an
  hour in its greeting, and a refresh "once every few hours".
- A `disconnect` of Slack's is a warning of the same: the session asks for
  the next connection after its shortest wait, and hands over and
  acknowledges over the one held until Slack greets the next or ends it.
- `discord::Driven` and `slack::Driven` carry a session over the sockets
  a `socket::WebSockets` opens, and Slack's requests through an `Http`,
  waiting by the caller's `Clock` and `Timer`: they carry out each effect,
  hand over every frame and every end of a connection, tick at the
  deadline, and answer with the next event. A socket that cannot be
  opened or breaks off is a lost connection; one silent for `SILENCE`
  (thirty seconds unless told otherwise) is pinged and given up after as
  long again, and a silence of zero pings none, as on a host whose sockets
  cannot ping. They are Rust's alone, and so are their vectors under
  `vectors/gateway/driven/`.
- `serve(handler)` of each driver hands every event to a `Handler`
  until it answers `Flow::Stop`, and leaves the session as it stands for
  its caller to suspend, stop or serve again. Discord's handler is told
  each `Resumable` a handled dispatch moves the session on to, after the
  dispatch, so a session taken up from the last one kept misses nothing.
  Slack's answers each envelope with an `Acknowledged`, which `serve`
  sends at once, its payload where it has one. Each handler's methods but
  the one for dispatches and envelopes serve on unless told; the
  handlers are Rust's alone, as the drivers are.
- PHP's extension carries the sessions under `Lunarlight\Gateway\`, with
  `Discord\` and `Slack\` beneath: the time a `DateTimeInterface`, a wait
  in milliseconds, Slack's request `http`'s `Request` and its answer a
  `Response` or an `HttpError`. A wait is spread by the randomizer a
  session is given, or PHP's own; a token, a frame sent, a dispatch's
  data and an envelope's payload are secrets no dump prints.
- A wait before connecting again is a `backoff::Backoff`: a second,
  doubled each time the platform did not take the session up, to a
  minute, spread between half of it and all of it by a draw. A wait the
  platform names is waited in full. A connection not greeted within the
  session's bound, twenty seconds for Discord and ten for Slack, is closed
  and made again after a wait. Each wait comes with what led to it, a
  `Lost`, and how long it is; a driver adds the socket's own failure.
- Every token is a `Secret`, and a frame or a request that carries one,
  or Slack's ticket, is a `SecretText`. An event's `Debug` shows its
  length alone. A frame is one JSON object read within `Limits`, with a
  member written twice refused, and an `Error` names the byte, never the
  frame; behind the `problem` feature it explains itself as a `Problem`.
- What an `Error` and a `Lost` say is a message of the crate's catalog,
  the platform's word for a refusal private, and `said()` its id with its
  arguments.
- The TypeScript package is pure, and drives the same sessions to the
  same effects, with JSON, URLs and the wait read and written by the
  `json`, `http` and `backoff` packages. Vectors under
  `vectors/gateway/`.

## L2 `lunarlight-llm` (+ `lunarlight-llm-workers`, `lunarlight-llm-spin`) (Rust only)

- Requests to language models that must answer within a JSON Schema:
  Anthropic's Messages API, OpenAI's Responses API, chat-completions
  servers (vLLM, Ollama, LM Studio, llama.cpp, OpenRouter), Gemini's
  `generateContent` and Bedrock's Converse API. An `Ask` is the model's
  id, never a default, instructions, messages of texts and images, a
  `Schema`, the most tokens and a temperature. `Api::call` writes the
  provider's request with the key as a `Secret`, and `Call::read` reads
  the answer. A `Call` is a `Flow`, so it runs over any `Http` (`run`)
  and against a recording. A base is `https`, or plain `http` to this
  machine for a chat server, and plain `http` to any host only where the
  caller asks for it by name (`Api::chat_allowing_http`,
  `Api::bedrock_allowing_http`, `Api::at_allowing_http`).
- A model a host runs beside its caller is reached through the host's
  binding, with no URL, header or status: Workers AI's `env.AI.run`, its
  inputs a chat server's body but the model and its schema held by
  `response_format` (alone by default, as its JSON Mode page writes it,
  or under a name, in OpenAI's shape, where the caller asks for it), and
  Spin's `llm` interface, one prompt of the instructions, the schema told
  and one message of text. `Api::infer` writes an `Inference`; the caller hands
  what the binding gave back to `read` (`read_counted` with the tokens
  Spin counts apart) and what it threw to `failed`, which tells its kind
  by Workers AI's error number or Spin's error case. `Infer` is the port a
  host is asked through, `infer(&Inference)` answering the `Answer` so
  read, with its twin `DynInfer`. `llm-workers` carries it out over the
  binding a Worker has to Workers AI, on `wasm32-unknown-unknown` alone:
  `WorkersAi` hands `env.AI.run` the model and the inputs, and reads what
  it resolves to and what it throws as the `Inference` does. `llm-spin`
  carries it out over Spin's `llm` interface, on `wasm32-wasip2` alone:
  `SpinLlm` hands `infer` the model, the prompt, the most tokens and the
  ask's temperature, the rest of what it takes a `Sampling`, Spin's own
  unless the caller sets another, and reads the text with the tokens Spin
  counts apart.
- TypeSafe's decision models are asked `Questions`: a state of any JSON,
  sent apart from the questions, and named yes-or-no questions, choices,
  scores and boxes to find in an image, with images by reference.
  `Api::decide` checks them against what TypeSafe takes (`bad_questions`)
  and writes a `Decide`, a `Flow` whose `Decision` holds a `Judgement` of
  every question with its probabilities, each checked against the
  question it answers: its kind, the options offered, and numbers from 0
  to 1.
- A schema is held to the subset every provider's strict mode takes and
  refused by its place and keyword otherwise, each `$ref` read as
  `schema` resolves it. Every answer is checked against it here, by
  `schema`'s checker, whatever the provider promised.
- An answer is its JSON value, its usage, the provider's word for why the
  model stopped, and the model. A refusal's `Kind` tells apart a refused
  key, a rate limit with its wait, a spent budget, an overloaded
  provider, a prompt too long, a rejected request, a failure on the
  provider's side, a refusal by the model or its safety layer, an answer
  cut off, not JSON or off the schema (with its pointer and keyword), and
  an answer too long (with the limit that held, `Error::most`), too deep
  or malformed. A provider's own words tell the kind first, and its
  status and headers, read as `lunarlight-http`'s `Refusal` reads them,
  where none is known. Bedrock's word is its error, named as
  `aws::protocol::error_name` names one, and any of `aws`'s throttled
  names is a rate limit. What an error quotes is withheld and bounded, and the place of an answer off its schema is made
  only of the schema's property names and indexes, never a key the model
  wrote.
- What a refusal says is a message of the crate's catalog: the client's
  account of the answer around it, then the place and the keyword, the
  provider's word for why the model stopped, the wait and its words, each
  private but the wait, around those. `said()` is its id with its arguments.
- A schema is refused where one value could be tried against more than
  `MOST_TRIALS` schemas through its unions, and a check takes at most
  `Limits::steps` steps, `schema`'s work, past which the answer is
  `too_costly`: a check cannot cost more than its bound however the
  schema is drawn.
- Nothing streams: every provider holds a structured answer without a
  stream, and neither binding streams one. A Bedrock request without a
  key is signed by its caller with `aws` (`BEDROCK_SERVICE`). Reads are
  bounded by `Limits`, and errors explain themselves through `problem`
  behind a feature. Vectors under `vectors/llm/`.

## L2 `lunarlight-webpush` (Rust + TS, ext)

- A Web Push message as the whole request a push service takes. A
  `Subscription` is the browser's `endpoint` with its keys `p256dh` and
  `auth`, read from the three values or from the JSON
  `PushSubscription.toJSON()` writes. `Sender::request` writes the `POST`
  for a `Message`: the payload sealed in RFC 8291's `aes128gcm` through
  `crypto`'s `PushSealer`, with its `Content-Encoding`; the `TTL` RFC
  8030 requires (2^31 seconds at most); the `Urgency`, always written; a
  `Topic` of 1 to 32 base64url characters; and the VAPID `Authorization`
  of RFC 8292, signed through `crypto`'s `Signer` for the endpoint's
  origin, lasting 12 hours by default and a day at most from the time
  the caller's `Clock` gives. A message with no payload wakes the service
  worker and carries no body. No I/O is done.
- An endpoint is a URL from a stranger that the server posts to on its
  own, so it is read within `MOST_ENDPOINT_BYTES`, over `https` only,
  with a host and no login or fragment, and its `Debug` shows only its
  origin. `PUSH_SERVICES` names the push services browsers subscribe
  through (FCM, Mozilla's autopush, the Windows Push Notification
  Services and Apple's) with their hosts, in `tables.json` for the twin;
  `Endpoint::service` says which one an endpoint is at, by its host at
  the port of `https`, and `Subscription::known` refuses one at none of
  them (`service`), so a stranger cannot have the server post to a host
  of their choosing.
- `Answer::read` reads the push service's answer: created (any 2xx), gone
  (404 or 410: the subscription is to be dropped), too large (413), rate
  limited (429, with its `Retry-After`), unauthorized (401 or 403: the
  VAPID authorization was refused), or another status with its
  `Retry-After`. Errors explain themselves through `problem` behind a
  feature. Vectors under `vectors/webpush/`.
- The TS package writes the same request and reads the same answer. The
  token is signed with `crypto-rustcrypto`'s ECDSA, through WebCrypto,
  and the payload sealed with its push sealer, unless the caller hands in
  its own. It answers the `http` package's request, the sealed body as
  bytes, as the crate answers `Request`.
- PHP's extension carries it under `Lunarlight\WebPush\`: the token
  signed with aws-lc, the payload sealed with RustCrypto under a key pair
  drawn from the caller's `Random\Randomizer` or `random_bytes()`, at the
  time the caller's clock tells. It answers `http`'s `Request`.
- What each refusal says is a message of the crate's catalog, with the key's
  or the port's own as an argument, and `said()` its id with its arguments.

## L2 `lunarlight-translate` (Rust only)

- Requests to machine translation services, and their answers read:
  DeepL's `v2/translate`, Google's Cloud Translation Advanced (`v3`) and
  Basic (`v2`), Azure's Translator (`v3.0`) and a LibreTranslate server.
  A `Translate` is the texts, the language to translate them to and the
  one they are in, each a `locale` `Tag`, a `Formality`, a glossary's id
  and a context. `Api::call` writes the service's request and
  `Call::read` reads its answer. A `Call` is a `Flow`, so it runs over
  any `Http` (`run`) and against a recording.
- An `Api` is a service at its base with its credential, a `Secret`
  carried each service's own way: DeepL's key in `Authorization`, a key
  of its free plan sent to `DEEPL_FREE_API`; an OAuth token for Google's
  Advanced API and a key in `x-goog-api-key` for its Basic one; Azure's
  key and region in its two headers, or an Entra token; and a
  LibreTranslate server's key in a sealed body, held to the hosts it is
  bound to as the others are. A base is `https`, or
  plain `http` to this machine for a LibreTranslate server, and plain
  `http` to any host only where the caller asks for it by name
  (`Api::libretranslate_allowing_http`, `Api::at_allowing_http`).
- A language is written as each service names it (`Service::target_code`,
  `Service::source_code`), from the tag's canonical form: English and
  Portuguese by region at DeepL, Chinese by the script it has or the
  likely one of its region, a region read by CLDR's parent locales. Which
  languages a service translates is the service's to say.
- A `Text` is `Piece`s to translate and to keep. A kept part is sent in
  an element the service does not translate, numbered, and read back as
  the caller wrote it, whatever the service put in its place. A
  translation that drops one, repeats one or holds other markup is
  `MarkupError`, alone, and the others of its request are read. A translation
  is read in time linear in its length: a tag within `MOST_TAG` bytes,
  each end tag looked for once.
- One request is held to the service's `Bounds`, its texts, their code
  points and its body's bytes, refused as `too_many` or `too_large` with
  the text that passes them, and `Api::batches` splits texts into as few
  requests as hold them. A LibreTranslate server's bounds are its
  caller's to set.
- DeepL's glossaries of `v3` are created, listed and deleted, each a
  `Manage`, a `Flow` of one request: a `Glossary` of `Dictionary`s, its
  terms sent as TSV and refused first where DeepL would refuse them
  (`MOST_TERM`, `MOST_GLOSSARY`).
- A refusal's `Kind` tells apart a refused key, a rate limit, a spent
  quota, a service that cannot answer now, a language it does not
  translate, more or longer texts than it takes, what is not there, a
  rejected request and a failure on its side. A service's own words tell
  the kind first: DeepL's `456`, Google's gRPC status and reasons, Azure's
  six-digit code and the sentences DeepL and LibreTranslate write of a
  language; then its status and headers, as `lunarlight-http`'s `Refusal`
  reads them. `Error::retry_after` is the wait it asked for and
  `Error::said` what it said, withheld and bounded.
- What a refusal says, and why a translation lost the parts it keeps, is
  a message of the crate's catalog: the client's account of the answer
  around it, then the text it is about, the wait and the service's words,
  private, around those. `said()` is its id with its arguments.
- An answer is read within `Limits`: its bytes (`Error::most` names the
  limit that held), the depth of its JSON, and a key written twice is
  refused. Errors explain themselves through `problem` behind a feature.
  Retries, caching, which parts to keep and Google's OAuth token stay
  the caller's. Vectors under `vectors/translate/`.
