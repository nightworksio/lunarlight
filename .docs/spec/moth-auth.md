# Lunarlight — specification, Moth's auth

Part of [Moth's specification](moth.md), which says what an application
is made of and what every request passes through; this part says how
`moth-auth` joins sign-in to an application.

How a client or a person is signed in, what is kept of them and what is
refused are [`signin`](l3-signin.md)'s, a component of the kit. An
application names it for its `Sessions`, its `Passwords` and the rest,
and `moth-auth` for the call that admits a request and for the arguments
of a handler.

- **Refusals.** Each refusal of `signin` converts into an `AuthRefusal`,
  handed to the core as a feature crate's refusal and answered through the
  pipeline: a problem document, of `about:blank` or under a code of the
  application's, with a line in the log.
- **Arguments.** `Session`, `MaybeSession`, `Bearer`, `AccessKey`,
  `SameOrigin`, `Allowed`, `Callback`, `Followed` and `Outbox` each hold
  the engine's type of that name, and read as it. They are types of
  `moth-auth`'s, since a trait of the core's is implemented by the crate of
  the trait or of the type.
- **Tokens that outlive a reset.** `AppAuth::bearers` asks the store
  whether a token's subject was signed out since it was issued.
  `AppAuth::bearers_outliving_resets` admits tokens without the store,
  each until it expires, for tokens of no account with a password.
- **Sessions with no store.** `AppAuth::irrevocable_sessions` admits the
  sessions of `signin`'s `IrrevocableSessions`, opened through a `Sealer`, for
  the same `Session`, `MaybeSession` and `SameOrigin`. It is the same admission
  as `AppAuth::sessions`: of the two the later call holds.
- **Whom a bearer token is for.** `Bearers::issuer` and
  `Bearers::audience` hold a token's `iss` and `aud` to what the
  application names (RFC 8725, sections 3.8 and 3.9). With no audience
  named a token that has one is refused. A `Bearer` is of the application or
  of a service that shares its key; an `AccessToken` is of an authorization
  server, whose keys are published.
- **Access tokens.** `AppAuth::access_tokens` admits the tokens of an
  authorization server, by [`oauth`](l2.md)'s `AccessTokens` or
  `Introspector`, and answers the API's metadata (RFC 9728) at its
  well-known path. A handler takes an `AccessToken<S>`, whose `S` names the
  scopes the route needs; one that is no scope is refused `unwired` as the
  application starts.
- **A challenge.** A request with no token, a refused one or one that lacks
  a scope is answered `401`, `401` or `403`, with the route's scopes and the
  URL of the metadata (RFC 6750). Which claim was wrong is the log's alone.
  An issuer that does not answer is a `503` with no challenge, and a token
  bound to a key (RFC 9449) is refused.
- **Access keys.** `AppAuth::access_keys` admits the keys people make,
  beside bearer tokens where an application takes both: a request carries
  one credential, and each route says which it takes.
- **Scopes.** A route names the scopes it needs one way, whichever
  credential carries them: a type of the application's that is `Scopes`,
  by which it takes an `AccessToken<S>` or an `AccessKey<S>`. No key, or
  one not taken, is `401`, and one that lacks a scope `403`
  `insufficient_scope` (RFC 6750, section 3.1). With no credential the
  challenge names the route's scopes; a `Bearer` has none to name.
- **Credentials that cannot be read.** Whichever of the three a route
  takes, they are `unread_authorization`, `400` with `invalid_request`.
- **A second factor.** A half sign-in is no session, so a route that takes
  a `Session` refuses it with `no_session`. Its step is a handler's, which
  awaits `SecondFactor` with the ports of the context.
- **A sweep.** `AppAuth::sweep_sign_ins` adds the job `sign-in-sweep`, which
  asks `Sessions::sweep` for page after page each time its schedule fires.
- **Policies.** A handler takes an `Allowed` as an argument, which reads
  who asks from the session, the bearer token, the access key or the access
  token admitted beside the request, and is refused as that is where there
  is none, an access token by its own challenge. Each is an `Asker`, which
  names its refusal.
- **In an application.** An extractor does not wait, so the session and
  the bearer token a request carries are found by the admissions of
  `AppAuth::bearers` and `AppAuth::sessions` before its handler runs and
  put beside it, each application admitting each one way: a request with
  no token or no cookie carries `no_bearer` or `no_session` beside it.
  A handler takes a `Bearer`, a `Session`, a `MaybeSession` or
  `SameOrigin` as an argument, and a request whose session or token was
  refused is answered with the refusal in its place.
- **Beside a body in pieces.** `SameOrigin` looks for the token in a form's
  field, so it needs the body whole. `SameOriginHeader` makes the same check
  by the request's head alone, and an application that takes the first beside
  a `BodyStream` is refused its start with the name of the second.
- **What a sign-in sends.** `AppAuth::outbox` takes an `Outbox` of
  `signin`'s, gives it to each handler that takes `moth-auth`'s, and hands
  its work to the host as an `After` of the core's. A native process asks
  for it each second, and as it stops within what is left of its grace and
  five seconds more; Workers through `waitUntil`; Spin, Fastly and Lambda
  once the answer is sent, before the event is done. A route that takes an
  outbox no one gave is refused `unwired` as the application starts, and an
  application with one on a host that does no such work, `unrun`. It is a
  list in memory, and no table as [`queue`](l3-work.md)'s `Outbox` is.
- **Not wired.** An application one of whose routes takes a `Bearer`, a
  `Session`, a `MaybeSession` or an `Allowed` policy of one of them, and
  that does not admit it, does not start, as no request could ever pass
  the route: the start is refused `unwired`, naming the route and the call
  of `AppAuth` it lacks. `SameOrigin` needs neither, and refuses each change
  with `csrf_token` (403) where the application admits sessions and nothing
  named the session of the request.
- **Not checked.** A route whose method is not safe (`POST`, `PUT`, `PATCH`,
  `DELETE`), and the fallback, which answers every method, that takes a
  `Session`, a `MaybeSession` or an `Allowed` policy of one, and none of
  `SameOrigin`, `SameOriginHeader` and `Unchecked`, does not start: the start
  is refused `unwired`, naming the route and the three. A browser sends the
  session's cookie with a request another site's page makes wherever its
  `SameSite` does not hold it back. `Unchecked` checks nothing, and writes
  at the route that it goes without the check on purpose. The core holds
  it as a need of a changing route, `Wiring::changing`, which an extractor
  of the same route meets with `Wiring::meeting`. A route that holds a
  connection, and a connection a host holds past the router, that takes a
  `Session` is met by the `Origin` check of `App::listening` alone, as its
  `GET` is a safe request no token is asked of.
- **Past the router.** A connection a host holds past the router reads
  them from its request's extensions with `Bearer::admitted` and
  `Session::admitted`, which refuse `setting` (500) where the application
  admits none: no route names what such a connection takes.
