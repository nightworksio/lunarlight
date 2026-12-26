# Lunarlight — specification, L2 engines that speak to services

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines
whose work is another service's requests and answers; the others are in
[L2 engines](l2.md), [L2 engines that read the web](l2-web.md) and
[L2 engines that read what people write](l2-text.md).

## L2 `lunarlight-aws` (+ `lunarlight-aws-lambda`) (Rust only)

- A key bound to hosts signs for those hosts alone: `Signer::sign` and
  `presign` refuse a request to another as `Error::Misdirected`, and
  `Signer::misdirected` names the secret and the host. The signature is
  bound to nothing, the id and the session token travel bound as they
  were, and a presigned URL is free to hand on.
- AWS Signature Version 4 over any `lunarlight_http::Request`, so a crate
  that reaches an AWS service through any `Http` needs no SDK. A `Signer`
  signs for one service in one region, under the `Rules` that service
  reads, and hands over the `Signature` with each step it is made from.
- The signature is a `Secret` named `SIGNATURE`, `X-Amz-Signature`, the
  name AWS gives it in a presigned URL's query, wherever it is written, in
  `Authorization` or in a URL, so a caller holds it by that name.
- `Signer::presign` makes a URL signed in its query, which holds for the
  time a `Presign` names, from a second to seven days (`MOST_EXPIRES`),
  for whoever sends it without the keys. S3 signs no body in one
  (`Presign::unsigned_payload`). The key's id, the token and the signature
  are the URL's secrets, and the request shows none of them. `X-Amz-`
  parameters a URL already holds are left as they are, so a URL is
  presigned once.
- `Unkeyed`, a signer with no keys, made for a service in a region or
  from a `Signer` (`Signer::unkeyed`), writes what `sign` and `presign`
  write as a `Preview` of the method, the URL and the headers with every
  credential left empty: the key's id, the session token where the
  credentials are temporary, and the signature, and any secret the
  request held. It is no `Request`, so no `Http` sends it, and is refused
  what the signer is refused; `Signer::new` still refuses an empty key's
  id.
- `Credentials`, every part a `Secret`, read by the names the AWS SDKs read
  them by.
- A region is written as AWS writes one, a label of a host name in lower
  case from a letter (`is_region`), since it stands in a host and is
  compared as written in a signature's scope; a signer, a preview and a
  region's endpoint refuse another name (`bad_name`), and a caller checks
  a setting with it when it reads one.
- `Endpoint`: a service's URL in its region's partition, or at a URL the
  caller names. `configured` reads the variables the SDKs read for one.
- `secrets`: Secrets Manager's `GetSecretValue` as a request value, a
  `POST` of its JSON API that may be sent again, signed as any other; and
  its answer read within `MOST_ANSWER_BYTES` into a `SecretValue`, whose
  text or bytes are each a `Secret` and whose body is wiped once read.
  `values()` reads the text as the console writes it, one JSON object of
  names and their values, into a `Secret` named by each name: a string as
  its text, a number, `true` and `false` as their JSON text, and `null`,
  an array or an object refused by the member's name, never its value. A
  member named twice is refused, as one reader takes the first and another
  the last. A refusal is told by its status and its error's type, and what
  Secrets Manager said is quoted withheld, cut to `MOST_SAID` characters.
- `s3`: an object of S3's, or of a service that speaks its API, as a
  request value: a `Bucket` reached by its path at an `Endpoint`, its
  name held to S3's rules, and a key of at most `MOST_KEY_BYTES` with no
  `.` or `..` segment, which a client would resolve, written a segment at
  a time, each byte that is not unreserved escaped. `get` reads at most
  its bound of the object, and at least `MOST_REFUSAL_BYTES`, so a
  refusal is read whatever the bound; `head` asks whether a key holds an
  object; `put` writes one whole, its body sealed, and `delete` takes it
  away, both sent again where they went unanswered. `object` reads the
  answer within the bound, a `404` that names no code but `NoSuchKey`
  being a key that is not there and `NoSuchBucket` a refusal; `found`
  and `done` read the others. A refusal is told by its status and the
  code its error document names, and what its `Message` says is quoted
  withheld, cut to `MOST_SAID` characters; nothing of a body that is no
  such document is, as a proxy's page may echo the key. Each is signed
  under `Rules::S3`.
- `Bucket::list` asks `ListObjectsV2` for the keys that begin with a
  prefix and sort after a key, at most `MOST_KEYS` an answer, each name
  URL-encoded, and below one `/` alone where it is not deep. `listed`
  reads the answer of at most `MOST_LISTING_BYTES`: its keys, its common
  prefixes and the key to ask on after. An answer that is no such
  document, read whole, is `S3Kind::Listing`.
- `lambda`: the HTTP payload 2.0 a function URL or an API Gateway HTTP API
  hands a function, read into a `RequestPayload` within `Limits` (6 MiB,
  the most Lambda hands a function it waits for, and 128 deep), its
  `cookies` joined by a `;` and a space into a `cookie` header again, its
  body read from base64 where it came in it, and written back as an event,
  each `cookie` pair in `cookies`. `lambda::response` writes an `http::Response` as the
  payload a function answers with, each `Set-Cookie` in `cookies`, every
  other header once in lower case with its values joined by `,`, and a
  body that is not UTF-8 in base64. What is written is a `SecretText`
  whose header values, cookies, path, query and body are its secrets. An
  event that is no HTTP request of payload 2.0, such as a scheduled one,
  is told apart by its kind, `not_http`.
- Nothing reads a clock, the environment or the network: the caller hands
  over the time, the variables and the client.
- Vectors: the test suite AWS publishes for the signature, the requests
  and answers Secrets Manager's and Lambda's documentation give, and cases
  written here for the rest. `store-dynamodb` signs with it, and
  `files-s3` reaches a bucket through `s3`.
- `aws-lambda`, an adapter of `aws`: a function run under Lambda's runtime
  API (`2018-06-01`), the conversation a custom runtime has with Lambda
  over HTTP on its own machine. Every request of it, and how each answer is
  read, is a value that does no I/O, sent through any `Http` the program
  hands over, so the loop is the same on any client and runs on no runtime
  of its own. `Runtime::from_vars` reads where the API is from
  `AWS_LAMBDA_RUNTIME_API`, refusing anything but a host and a port;
  `Runtime::invoked` reads the answer to the request for the next
  invocation into what comes `Next`: an `Invocation`, its event read
  within 6 MiB and its `Context` (the request's id, which a path carries
  only where it is made of unreserved characters and is no dot segment,
  its deadline, the function's ARN and the trace header); a failure to
  answer it with, where its deadline or its event cannot be read; a wait
  that timed out, asked again, as Lambda asks a runtime to set no timeout
  on it; or a reason to stop, where the API cannot be reached, answers
  with anything but a success, or hands over an invocation with no id.
  `Given::of` reads what the API said to an answer: taken, refused (`4xx`,
  after which the invocation is failed with `Runtime.RefusedAnswer`), lost,
  or a `5xx`, on which Lambda asks a runtime to exit. A `Failure` is
  written as `{"errorMessage", "errorType"}`, its type in
  `Lambda-Runtime-Function-Error-Type` too where a header can carry it,
  and an answer that holds a secret is sent sealed. `run` loops `step` until
  the runtime stops, and `unstarted` reports a function that could not
  start. `Function` is the port a function implements; `Served` serves each
  HTTP request of payload 2.0 with a `Serve`r, reading it with
  `aws::lambda` and writing its response back, and hands every other event
  to a function of its own, which by default fails it as
  `Runtime.UnhandledEvent`. Nothing streams a response, and the extensions
  API is not here.
- Vectors (`vectors/aws-lambda/`): where the API is, each answer to the
  request for an invocation, the requests that answer and fail one, what
  the API says to them, and what `Served` answers an event with.

## L2 `lunarlight-oauth` (Rust + TS)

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
  revoked without reading its body, `429` and `503` as busy, and any
  other status as a refusal named by its code. Neither the revocation by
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
  `WellKnown::url_allowing_http`, `Metadata::read_allowing_http`), for a
  service on a network it trusts that serves no TLS.
- It sends nothing, reads no clock of its own and names no service's
  address: the caller hands over the endpoint, the clock and the client.
- `vendors`, a feature that is off by default, names the addresses of the
  services most callers ask, apart from the engine, which takes them like
  any other: the Microsoft identity platform in each of Microsoft's clouds,
  for a tenant checked before it is written into a path, with the issuer a
  tenant named by its id is read for, under the cloud's own issuer host;
  and Google.
- The TypeScript package is pure, and writes and reads the same requests
  and answers; `vendors` is an entry of its own. It reads JSON, URLs and
  keys with the `json`, `http` and `crypto` packages. Vectors under
  `vectors/oauth/`.

## L2 `lunarlight-oci` (Rust only)

- A password bound to hosts is sent to those alone, and a token issued
  for it is bound as it is. A token service on another host than the
  registry is asked with the password, so its host is one the password
  is bound to.
- The OCI Distribution API as requests and answers. A `Flow` asks for
  each request it needs sent and reads each answer, so it runs over any
  `Http` (`run`), in any runtime and against a recording.
- An image reference read as Docker reads one, Docker Hub's defaults
  filled in, a repository's name held to the grammar by
  `repository_written`, upper case refused as every registry refuses it,
  and a tag to `version`'s `MOST_TAG_BYTES`; a registry at its origin
  (`Registry::at`) or under a path of it (`Registry::under`), its pages,
  uploads and redirects held to its origin; tags, and the repositories of the registry's catalog, each
  listed page by page, by `Link` or, where the registry is paged by
  `PageBy::Last`, by the last entry alone, a `Link` saying only that
  there is more, or the first page alone with a given `n` (`first_page`),
  as a `Listing` with its first page's `Date`; manifests, as `Fetched`
  with the answer's `Date`, and indexes of OCI and of Docker's second
  schema read by their body's media type first and resolved to a
  `Platform` by containerd's names; blobs fetched, asked
  after with a `HEAD` (`exists`), pushed, and mounted from another
  repository of the registry, or uploaded where the registry begins an
  upload instead, as `Pushed` says; an artifact's manifest pushed under a
  tag.
- What refers to a manifest (`Session::referrers`), as `Descriptor`s:
  the referrers API's index, paged by its `Link` alone; where the
  registry answers that API with `404`, the index the referrers tag
  schema keeps under `<algorithm>-<encoded>`, the encoded part cut to 64
  characters; and beside either, for a SHA-256 subject, the manifest
  cosign keeps under `sha256-<hex>.sig`, read as the referrer cosign
  writes where it keeps one, of the artifact type `COSIGN_SIGNATURE`, and
  found once where a listing names it too. A listing of no index, a
  referrer listed twice and more than `Limits::referrers` are refused. A
  caller that asks for one artifact type has the registry asked to
  filter, and filters what it answers again; cosign's tag is asked only
  for its own type. Nothing is fetched but those, and judging a
  signature stays with the caller.
- The `Content-Type` a manifest is answered with is read strictly by
  default, and leniently where the caller chooses that reading
  (`Registry::media`) for registries that write it otherwise. A
  manifest's own `mediaType` is always read strictly. An index's entries
  are read strictly by default, and leniently where the caller chooses
  (`Registry::entries`): a manifest without `schemaVersion` is read, and
  an entry without its media type or length, or with a digest of an
  algorithm that cannot be checked, is passed over, unless it is the
  entry the index is resolved to, which is refused as a strict reading
  refuses it.
- A registry's `Bearer` or `Basic` challenge is answered once per
  session, as `http` reads it. A token is asked for only at the
  registry's own origin or at one it was given, never at a realm with a
  login in it, with no `Accept`; again where the registry refuses it, and,
  where the registry has a `Clock`, `TOKEN_MARGIN` (10 s) before the end
  its token service gave it, a minute (`TOKEN_LASTS`) where the service
  names none. `Answering` chooses a token of the challenge's scope alone,
  and a `401` without a challenge this answers, or a `403` to a token,
  handed back as the registry's answer.
- A token is a secret named after the password it was issued for, or
  "the registry's token", and a URL the registry led to is named too, so
  a caller that refuses a secret with no name can send them. What a token
  service answered carries its origin, so an error says which party
  refused, and a `Basic` challenge where no credentials were given is
  `NoCredentials`, told apart from a refusal.
- A digest is computed over the bytes that arrived, never taken from the
  registry's word, and content asked for by its digest is refused where
  its bytes have another. A blob is followed to the registry's own
  origin with its credential and to the origins it was given without one
  (Docker Hub's are Cloudflare's and CloudFront's), by `egress`'s
  `Egress::following` or by the flow where the client hands the redirect
  back, at most five times, and is refused as `Redirected` anywhere else.
- Credentials HTTP Basic cannot carry (a username with a `:`, a control
  character in either) are refused when they are given, so no request of
  a registry given credentials goes out without them.
- A token, a password and a URL a registry signs are secrets. Reads are
  bounded by `Limits`, a page by `Limits::page_bytes`, and a manifest's
  4 MiB bound is raised past the specification's only where the caller
  lifts the cap (`Limits::manifest_cap_lifted`), to the number it sets.
  A manifest, a token service's answer and a page are read 128 deep at
  most, and one in which an object names a key twice, an annotation
  among them, is malformed: two readers of one digest would each be told
  another. Vectors under `vectors/oci/`, and its flows are
  replayed from cassettes in the order they were recorded.

## L2 `lunarlight-mail` (Rust + TS)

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
  by its caller with `aws` (`SES_SERVICE`). A Mailgun key HTTP Basic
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
  carry the message and takes its answer, or how far it got unanswered.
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

## L2 `lunarlight-gateway` (Rust + TS)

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
- `slack::Session` asks `apps.connections.open` for an address with the
  app-level token, as a request the caller sends through any `Http`, hands
  over each envelope for the caller to acknowledge, opens the next
  connection before Slack ends the one it holds and switches once Slack
  greets it, waits as Slack's rate limit says, and stops where Slack
  refuses the token or Socket Mode is off. Its request for a connection
  may name its sender in a `User-Agent`.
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
- The TypeScript package is pure, and drives the same sessions to the
  same effects, with JSON, URLs and the wait read and written by the
  `json`, `http` and `backoff` packages. Vectors under
  `vectors/gateway/`.

## L2 `lunarlight-forge` (Rust + TS)

- A hook's secret and the value of an Actions secret or a masked
  variable hold the request whose sealed body they are written into to
  the hosts they are bound to.
- GitHub's, GitLab's and Forgejo's REST APIs as requests and answers, for
  the issues, pull requests, commits, releases, tags, milestones,
  deployments, CI variables and security alerts of a repository, and the
  packages and the activity of its owner. Each is
  an `http::Flow`, sent through any `Http` by `run` or answered by hand, so
  it runs in any runtime and against a recording.
- `Api` is a forge's API at its public instance or at the base a
  self-hosted one answers at, with the token its requests carry, each
  forge's own way, and the `Limits` its answers are read within. The
  forge is `gitconfig`'s `Forge`, re-exported, so every component names a
  forge by the one value; `public_api(forge)` and `page_of(forge)` say
  where each forge's public API is and how many items its page asks for. A base is
  `https` unless the caller allows plain `http` with
  `Api::at_allowing_http`. A `Repository` is named by its path, and a
  GitLab project may be named by its number.
- A repository lists issues, pull requests, commits and releases page by
  page, gets one of them, opens an issue or a pull request, edits or
  closes a pull request, publishes a release and writes a comment.
  `keep_comment` keeps one comment up to date by a marker it carries, and
  takes it only where its author wrote it, the login given compared in any
  ASCII case: a marker in anyone else's comment is passed over, and a
  comment is made. `keep_pull` keeps the pull request of a branch alike,
  and makes none beside another open one of the branch: that is a
  conflict. Neither makes one where the listing stops at its limits. Forgejo labels an
  issue by id, and a GitLab release says whether it is upcoming. A forge
  that has no word for something says nothing of it, and a request it has
  no way to take is refused before it is sent.
- A repository lists its tags, GitHub's by name, GitLab's the last
  changed first and Forgejo's the newest first, and reads one, an
  annotated tag followed through each tag object to its commit, no
  further than a listing's most pages, with its message and the date its
  outermost object was tagged. It lists and reads its milestones, a GitLab
  milestone read by its `iid` through its listing, and a due date read as
  a day, GitHub's `due_on` as its day in UTC. It lists GitHub's and
  GitLab's deployments, the newest first, and a GitHub deployment's
  statuses, each state read into one `DeploymentState` with the forge's
  word kept; Forgejo has none. It lists, reads, makes, sets and removes
  its CI variables, GitHub's and Forgejo's Actions variables and GitLab's
  project variables, a value shown by its length alone and sent as a
  sealed body; one is made and set with the `VariableOptions` GitLab keeps
  it by (masked, raw, protected), which GitHub and Forgejo refuse as
  `unsupported`, and one made where its key is there is `conflict`:
  GitHub's and Forgejo's `409`, and GitLab's `400` that says the key has
  already been taken. It starts a run again (GitHub, Forgejo), its failed jobs
  (GitHub, and GitLab's retry of a pipeline) or one job (each; a Gitea
  names a job below its run and answers this as not there), each an
  `Acting` that reads only whether the forge did it.
  `vectors/forge/request/`, `answer/`, `pages/`.
- `enqueue` hands a pull request to the merge queue of its base on the
  condition that its head is the full sha given, and `dequeue` takes it
  out: GitHub's through its GraphQL API, the pull request read first for
  the `node_id` that API names it by; GitLab's by adding the merge request
  to its merge train once its pipeline passes, and by cancelling its
  automatic merge, which a GitLab before 19.5 answers at
  `cancel_merge_when_pipeline_succeeds`, asked where `cancel_auto_merge`
  is answered `404` or `405`. Forgejo has no queue. `vectors/forge/flow/`.
- `queue` lists what waits in a branch's merge queue, its first ahead,
  each a `QueueEntry` read into one `QueueState` with the forge's word
  kept: GitHub's entries through its GraphQL API, page by page by the
  cursor each ends at, an entry of a pull request the token may not see
  passed over, and nothing where the branch has no queue; GitLab's merge
  requests on the branch's active merge train, through its REST API, as
  its GraphQL field of merge trains is experimental. Forgejo has none.
  `vectors/forge/request/`, `pages/`.
- `alerts` lists a repository's security alerts as one `List`: GitHub's
  code scanning, Dependabot or secret scanning alerts, one tool at a time,
  and GitLab's vulnerabilities through its GraphQL API, page by page by
  the cursor each ends at, of a project named by its path, within the
  listing's limits as any listing is. Each is an `Alert` read into
  one `AlertTool`, `AlertState` and `Severity`, and a secret scanning
  alert's secret is never read. Forgejo raises none.
- `Api::organization` and `Api::user` name an `Owner`, a GitLab group by
  its full path written as one segment. An owner lists its packages,
  GitHub's one type at a time with each package's versions apart,
  Forgejo's and a GitLab group's each version as one, as a GitLab project
  lists its own; and its activity, GitHub's events, Forgejo's activity
  feed and a GitLab user's events, each an `Activity` with the forge's
  word for what happened. GitLab lists no user's packages and no group's
  events, and refuses them as `unsupported`. It lists the repositories it
  owns, each an `OwnedRepository` of one `Visibility`, a name this does not
  know read as `Private`: GitHub's by name, those it owns alone,
  and a GitLab group's or user's projects, each page in one GraphQL query
  with each repository's default branch and topics, a group's subgroups
  left out unless `List::with_subgroups` asks for them; Forgejo's through
  its REST API, which offers no GraphQL. `vectors/forge/request/`,
  `pages/`.
- GraphQL is asked beside the REST API, with the same headers and token,
  at `…/api/graphql` where the base ends in GitHub's `/api/v3` or GitLab's
  `/api/v4`, and at the base's `/graphql` otherwise. Errors it lists in a
  success are `declined`, saying their messages, as is GitLab's older
  cancel where it says it cancelled nothing; those that are the rate
  limit's are `RateLimited`, with when it resets where the answer says:
  an error of the type `RATE_LIMITED`, as GitHub lists its primary
  limit's with `200`, an error whose message says a rate limit was
  exceeded on GitHub, as its secondary limit's does, or an answer that
  asks to retry after a while or says no request is left. The type and
  where it stands are `GRAPHQL_RATE_LIMITED` and
  `GRAPHQL_RATE_LIMITED_AT`, in the form `pace`'s `Hint::rate_limited`
  takes, so a caller that paces its requests reads the same refusal.
  A connection's page that says there is a next and names no cursor is
  `Malformed`. `vectors/forge/pages/`, `flow/`.
- A listing of issues, pull requests, commits, releases, an owner's
  activity or a repository's alerts is read back by a poll with
  `List::read_back`, a `Flow` through `http`'s `ReadBack`, as
  every listing a service polls is read: its first page asked only for
  what changed since the `Cursor`'s validators (a `304` finds nothing and
  keeps the cursor, a `404` is `None`), then each next page while the
  last held no item read before, up to the most pages the caller reads.
  A poll of issues asks for those changed since the cursor's mark alone
  (`since`, or GitLab's `updated_after`) and reads that listing `whole`,
  as Forgejo lists issues by when each was made. There a first poll, with
  no mark to ask since, reads whole too, so the mark it leaves is the
  newest change in the repository and not on the first page, and every
  poll asks with no validators, as a first page that did not change says
  nothing of an issue changed since past it, while GitHub and GitLab,
  which list issues by when each last changed, are asked with them. A
  read of commits is cut where a commit found names a parent the read
  neither listed nor had read before, as a merge of older commits lists
  them past the head read. A release is found where the forge lists it
  ahead of one read before: GitHub and Forgejo list releases by when each
  was made, so one published long after it was made, past the page the
  read stops at, is not found. A poll asks GitHub for a tool's alerts by
  when each last changed (`sort=updated&direction=desc`), and reads
  GitLab's vulnerabilities, which it lists by when each was detected,
  `whole` with no validators at every poll, so one detected long ago and
  resolved since is found. An activity GitHub lists late, up to hours
  after it happened, is found where it is listed on a page the read
  reaches. A poll weighs a tag by its name: GitLab, asked by when each
  last changed, and Forgejo are read back to a name seen, and GitHub's
  listing, which says nothing of when a tag was made, is read whole, the
  cursor remembering as many names as its pages list. An owner's
  packages, a project's packages and a package's versions are weighed by
  their id and when each was published: GitHub says nothing of the order
  it lists them in, so a poll reads its listings whole every time and
  with no validators, and GitLab, asked so, and Forgejo list them newest
  first, so a poll reads back only to the one it read before. A run is
  weighed by its id and when it last changed, or was made: GitLab is
  asked by when each last changed, so a poll stops at a pipeline already
  read, and GitHub and Forgejo list runs newest made first, so a run made
  before a poll and changed since is found only on the pages the poll
  reads. GitHub's check suites are read whole at every poll; a commit's
  statuses are read by when each last changed on Forgejo, whole on
  GitLab, and as listed on GitHub.
  It finds http's `Polled`: the items the poll before had not read, each once,
  the next cursor, which remembers a page of ids, and whether the read was
  cut. An issue or a pull request is weighed by its number and when it
  last changed, a release by its tag and when it was published, an alert
  by its number and when it last changed, and a commit and an activity by
  its sha or its id alone, a commit's dates being its author's to write
  and an activity listed late with a time before what was read; a pull
  request GitHub lists among issues is weighed but not found. A later
  page refused is an error, and so is a later GraphQL page that names no
  project (`Missing`), and the cursor is the caller's as it was.
  `Poll::every` reads the same pages and leaves the same cursor, and
  hands back each item the pages listed, as often as they listed it,
  `Judged` fresh or not by the cursor alone, for a caller that sorts them
  by a record of its own; a read of commits is cut by the parents of the
  fresh ones alone. `vectors/forge/poll/`.
- `List::without_confidential` asks GitLab's issues with
  `confidential=false`, so the forge leaves out the ones it keeps
  confidential; on GitHub and Forgejo the listing is the same listing:
  neither keeps an issue confidential, so it holds none, and a caller
  that polls several forges asks the same of each. `vectors/forge/pages/`.
- A listing follows each page's `Link` only below the API it was asked of,
  where its token may go; a link anywhere else is refused as `Elsewhere`,
  or, where `Limits::stop_outside` asks, ends the listing there as one not
  whole, nothing asked of that page.
  A rate limit reached is told from a token refused, as `http`'s
  `Response::rate_limited` tells them, and says when it resets. A refusal
  keeps what the forge said with anything that reads as a credential
  withheld, and a token is a secret. Behind the `problem` feature an
  `Error` explains itself as a `Problem`.
- A webhook delivery is named by its headers: `Delivery::from_headers`
  reads `X-Forgejo-Event`, `X-Gitea-Event`, `X-Gitlab-Event` and
  `X-GitHub-Event` in that order, the first sent with a value, as Forgejo
  sends Gitea's header and both send GitHub's; Gitea is read as Forgejo,
  and `from_forge` reads one forge's alone. Its body is read within
  `EventLimits` into one model: a push, whose reference names a branch or
  a tag (GitLab's `Push Hook` and `Tag Push Hook` alike), with its
  commits, each path they changed once, and `cut_short` where the forge
  says more were pushed (`total_commits_count`, `total_commits`), where
  GitHub lists `GITHUB_PUSHED` (2048, the most its documentation of the
  `push` event says it lists) or more, or where more are listed than are
  read; and a release's, a pull request's, a workflow run's and an issue's
  event (GitLab's `Issue Hook` and `Confidential Issue Hook` alike), each
  action read into one with the forge's word kept. An event of no kind
  read is `Other`, its body unread; headers that name none are
  `not_an_event`. Verifying a delivery is `webhook`'s, by the scheme of
  the forge the headers name, before the body is read.
- A GitHub App's installation token: `App` signs the app's JWT through
  `crypto`'s `Signer` under RS256, its `iat` 60 seconds back for clocks
  that drift and its `exp` nine minutes on, or as long as the caller says
  up to the ten GitHub takes. With the JWT as the API's token,
  `Api::installation` looks the installation up by its id, a repository,
  an organization, a user, or an owner's login, asked of the organization
  and then of the user; `Api::installation_token` asks for a token,
  narrowed by `Narrowing` to repositories by name or id (500 at most) and
  permissions each at a level, and reads it as a `Secret` with its expiry,
  one that fails `http`'s `Credential` refused as `no_token`;
  `InstallationToken::within` says whether GitHub's answer holds no more
  than was asked, besides the `metadata: read` every token has, a
  repository's name compared as GitHub compares it, in either ASCII case;
  and
  `Api::revoke_installation_token` revokes a token with itself. GitLab and
  Forgejo refuse each as `unsupported`.
- A pull request is read in detail with its node id, head repository and
  fork, reviewers, milestone, merge state, auto-merge, GitLab's head
  pipeline and diverged commits. A pull request is merged by a named
  `MergeMethod`, its branch brought up to date, and approved, each only
  at the head the caller saw; a moved head is `conflict`, an unmergeable
  pull request `declined`. A pull request's reviews, label events,
  comments (GitLab's system notes kept and marked) and pushes are listed.
  GitLab's merge trains are listed whole and one car read; whether a pull
  request waits in GitHub's merge queue and whether a GraphQL API takes a
  mutation are asked; a queue's listing says how many wait. An owner's
  open pull requests are listed across its repositories, each with its
  repository, every item a search lists read as a pull request is.
- The pull requests from one head are those of the repository's own
  branch: asked of GitHub as `owner:branch` and of GitLab by its
  `source_branch`, every page of Forgejo's read, and on every forge a
  fork's pull request from a branch of the same name passed over.
  `vectors/forge/request/`, `pages/`.
- A repository's CI runs are listed (GitHub's workflow runs, GitLab's
  pipelines, Forgejo's runs and tasks), a run's jobs, GitHub's check suites
  and every forge's commit statuses, each read into one `CheckState`
  beside the forge's own word. A GitLab pipeline's own checks are asked
  apart from the other pipelines' checks on the same commit. A commit's
  checks are asked again by the validators of each of their two listings.
  Two references are compared by the commits each holds past the other;
  a pull request's changed files are read into one `FileStatus`. What a
  branch requires names its head, whether it is protected, and its merge
  queue and the queue's merge method; a `required_status_checks` rule with
  no parameters requires no check.
- A repository is read whole: who may see it, its topics and custom
  properties, its default branch, and how it may be merged (merge,
  squash, rebase, fast-forward; GitLab's squash option, merge trains and
  pipeline rule). A milestone is read by its instance id, and a GitLab
  group's own milestones are listed, read and relisted. GitLab counts a
  milestone's issues, of a project or a group. Issues are listed in one
  milestone and across a GitLab group, each naming its project. Security
  alerts are listed for a GitHub organization or a GitLab group, each
  naming its repository, and GitHub is asked to keep a secret's value out
  of its answer. A GitLab project's container images and their tags are
  listed and read. One directory is listed with each blob's size. A file
  is read at any reference with its ETag, or as its bytes alone, asked
  again only where they changed.
- `last_commit` reads the last commit of a reference that changed a
  path, a file or what lies below a directory, as one page of one commit
  of the forge's listing, or nothing where none did. Its committer's time
  is when the path last changed. `vectors/forge/request/`, `answer/`.
- `create_orphan_branch` makes a branch with no history, its first commit
  a `Change` of files each made where none is, so none of the
  repository's other files or workflows ride on it. GitHub makes it
  through its Git data API, the blobs, a tree of them alone, a commit with
  no parent and the reference at it, and refuses a reference that is
  there (`422`), which is `conflict`, so of two that make one branch one
  alone makes it; it makes no reference in a repository that holds no
  commit. GitLab and Forgejo make a new branch only from a commit, so they
  make one with no history only in a repository that holds none
  (GitLab's `empty_repo`, Forgejo's `empty`, read first), through
  GitLab's commits API and Forgejo's contents API; in any other it is
  `unsupported`. A change that replaces or removes a file is `conflict`
  before anything is sent. `vectors/forge/flow/`, `request/`.
- `ensure_orphan_branch` reads the branch and makes it so only where it
  is not there. A make refused as `conflict` or `unsupported`, as another
  flow's branch makes it, is the branch there where a second read finds
  it, and the refusal where it does not: GitHub may read a branch just
  made as not there. `vectors/forge/flow/`, `request/`.
- `commit_files_from` writes a change as `commit_files` does, on the
  commit the caller read the branch at. GitHub may answer a read of a
  branch with the head it had before a write it has just taken, and a
  commit of several files started from that answer is refused.
- So where the caller names the head, GitHub's commit of several files
  reads that commit for its tree (`GET /git/commits/{sha}`), compares
  each file at it, and moves the branch on only where it is still at it.
  A branch that moved on is `conflict`, a head that is not there
  `missing`. Every other write compares in the commit itself, and is
  written as `commit_files` writes it. `vectors/forge/flow/`, `request/`.
- `write_files` writes a set of files onto a branch. Each path is read with
  its revision, at most `MOST_WRITTEN` of them, one request a file, as the
  GraphQL read of many files answers text alone. A branch that is empty,
  `.` or `..` is `bad_name` before anything is asked.
- The caller's function is told each path and its bytes, or nothing where it
  is not there, and answers what is `Wanted`: left be, these bytes, or
  removed. What it fails with stops the set before anything is written.
- The files that change are committed `MOST_CHANGED` a commit, each at the
  revision it was read at or made only where none is, so one changed
  meanwhile is a conflict and never written over. Several commits carry the
  message with `(1/2)` after it.
- It finds each commit's sha, none where nothing changed. A `WriteError`
  names the commits made before it, which stay.
- `delete_branch` removes a branch on every forge; GitHub answers one
  that is not there `422`, which is `answered`. `move_branch` moves one
  to a commit's full sha on GitHub alone, only forward unless forced, and
  is `unsupported` on GitLab and Forgejo, which only remove a branch and
  make it again. A move that is not forward is `conflict`.
  `vectors/forge/request/`, `answer/`.
- Administration of repositories and owners: an app's installations and
  an app by slug, a GitLab namespace's kind, an account's access as one
  `AccessLevel`, a GitLab token's scopes, GitHub's workflow and Actions
  settings, teams and members (a GitLab group's subgroups as its teams),
  ordered owner repositories and custom properties, webhooks and
  integrations, and CI secrets; every hook URL, hook secret and secret
  value is a `Secret`, sent in a sealed body.
- A tag says when its commit was committed (GitLab's
  `commit.committed_date`, Forgejo's `commit.created`, GitHub's by a
  second read of a lightweight tag's commit) and names its first tag
  object. A caller's own GraphQL query is asked and read with its rate
  limit, a connection paged by its cursor, and `Api::batch` asks several
  repositories' newest releases and tags in one GraphQL query (GitHub by
  path under aliases, GitLab by project id, releases only), within
  `GRAPHQL_MOST_FIRST`, `GRAPHQL_MOST_NODES` and 100 GitLab members; a
  member the forge does not show is `None`, and a tag that points at no
  commit within one tag object is left out.
- `texts` reads up to `MOST_TEXTS` files in one GraphQL query: GitHub
  each by an expression of its own reference and path, GitLab all at one
  reference of a project named by its path; Forgejo has none, which is
  `unsupported`. A blob answered whole as text, its size a whole number
  or the decimal text of one as Rust's `u64` reads it, is read; any other
  is `None`, for the caller to read through REST. `vectors/forge/flow/`,
  `request/`.
- `commit_files_graphed` writes a change on a GitHub branch in two
  requests of its GraphQL API: one query of the head and each file at
  it, compared as `commit_files` compares them, and one
  `createCommitOnBranch` from that head alone. A `STALE_DATA` error is a
  `Conflict`; the message is a headline and a body. GitLab and Forgejo
  are `unsupported`. `vectors/forge/flow/`, `request/`.
- A refusal's error says what the forge said of it, where it said why,
  and an answer too long names the most bytes that were read of it; the
  vectors expect both, as `said` and `most_bytes`.
- Every answer and delivery is read through `json`'s strict reader, so a
  struct is read from an object alone, as the TypeScript package reads
  one, and an array where an object is read is `malformed`.
- The TypeScript package is pure, and asks and reads as the crate does,
  a GitHub App's token among it, on the `http` and `json` packages. Its
  families are packages of their own, each a set of free functions over
  the core's `Repository`, `Owner` or `Api`, built on the core's
  `./family/…` entries, each imported for what a family needs:
  `forge-pulls` (pull requests and the merge queue),
  `forge-ci` (runs, jobs, statuses, compares and checks asked again),
  `forge-contents` (a repository's contents and how it is kept),
  `forge-admin` (administration and owners), `forge-graphql` (a caller's
  own GraphQL queries and batches) and `forge-events` (webhook
  deliveries). Vectors under `vectors/forge/`, where a token or a JWT has
  a seam; each case is answered by the package its call is of.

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
  where none is known. What an error quotes is withheld and bounded, and the place of an answer off its schema is made
  only of the schema's property names and indexes, never a key the model
  wrote.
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

## L2 `lunarlight-webpush` (Rust + TS)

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
  origin. Which push services a caller trusts is the caller's: an
  `Endpoint` answers its `host` to check.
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

## L2 `lunarlight-registry` (Rust only)

- Package registries as requests and answers: the newest versions of a
  package on npm, crates.io, Packagist, a Python index and Docker Hub, and
  the packages of an npm scope, a Packagist vendor, a crates.io owner or a
  Docker Hub namespace. Each is an `http::Flow`, sent through any `Http`
  by `run` or answered by hand, so it runs in any runtime and against a
  recording.
- `Api` is a registry at its public instance or at a mirror's base, with
  the credential each registry takes its own way: npm's token as a bearer
  token, Private Packagist's as HTTP Basic with the user `token`, a
  private Python index's as HTTP Basic with its account, and a Docker Hub
  personal access token exchanged with its username, in a sealed body,
  for Docker Hub's own token before the first request. A token sent as
  HTTP Basic that holds a control character is refused when it is given
  (`bad_token`); Docker Hub's, sent in JSON for the exchange, is taken.
  crates.io takes
  none, and no request to it is written until the caller says who asks
  (`Api::identified`), as its crawler policy requires.
- A version is read into a `Release` with when it was published, where
  the registry says, and its version read in the registry's scheme by
  `version`: Semantic Versioning's for npm and crates.io, Composer's for
  Packagist, PEP 440's for a Python index and a tag's for Docker Hub.
  `Releases` lists them the most recently published first, and its
  `highest` is the highest by the scheme's order, a version the scheme
  gives no order passed over.
- Packagist's minified metadata (`composer/2.0`) is expanded as Composer
  expands it, a key left out taken from the entry before and one given as
  `__unset` gone, for the version and its time alone, so no answer is
  copied once for each version; its development branches are read apart,
  at `~dev`. A Python index's page is asked for as PEP 691's JSON first
  and PEP 503's HTML after, read as the media type it answers with, and
  refused at another major version of the Simple API (PEP 629).
- crates.io's and Docker Hub's versions are read a page at a time: the
  first page alone, or back to a moment (`Versions::since`) within
  `Limits::most_pages`. A next page is followed only below the API it was
  asked of, and one anywhere else is refused as `Elsewhere`. An answer is
  read within each registry's own bytes, 32 MiB of an npm packument or a
  Python project's page, 16 MiB of Packagist's metadata and 4 MiB of a
  page, and its versions and packages within `Limits`. Every JSON answer
  is read through `json`'s strict reader. A credential is a secret, and a
  refusal keeps what the registry said with anything that reads as a
  credential withheld. Vectors under `vectors/registry/`.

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
  LibreTranslate server's key in a sealed body. A base is `https`, or
  plain `http` to this machine for a LibreTranslate server, and plain
  `http` to any host only where the caller asks for it by name
  (`Api::libretranslate_allowing_http`, `Api::at_allowing_http`).
- A language is written as each service names it (`Service::target_code`,
  `Service::source_code`): English and Portuguese by region at DeepL,
  Chinese by script, a region read by CLDR's parent locales. Which
  languages a service translates is the service's to say.
- A `Text` is `Piece`s to translate and to keep. A kept part is sent in
  an element the service does not translate, numbered, and read back as
  the caller wrote it, whatever the service put in its place. A
  translation that drops one, repeats one or holds other markup is
  `Lost`, alone, and the others of its request are read. A translation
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
- An answer is read within `Limits`: its bytes (`Error::most` names the
  limit that held), the depth of its JSON, and a key written twice is
  refused. Errors explain themselves through `problem` behind a feature.
  Retries, caching, which parts to keep and Google's OAuth token stay
  the caller's. Vectors under `vectors/translate/`.
