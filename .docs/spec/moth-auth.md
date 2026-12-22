# Lunarlight — specification, Moth's auth

Part of [Moth's specification](moth.md), which says what an application
is made of and what every request passes through; this part says how an
application signs a client or a person in, what it keeps of them and
what it refuses.

`moth-auth` signs a client or a person in, keeps their session, and
refuses a request another site sent. Every credential is a `Secret`, and
nothing prints one.

Each refusal is its own kind with its own status, handed to the core as a
feature crate's refusal and answered through the pipeline: a problem
document, of `about:blank` or under a code of the application's, with a
line in the log. Its sentence names what was refused and never which
check of a component's failed, which the component's reason, kept beside
it, names for the log.

- **Bearer tokens.** A client carries a `token` made for one purpose
  under the application's keys in its `Authorization` (RFC 6750). None,
  or credentials of another scheme, is `no_bearer`, answered `401` with
  a `Bearer` challenge; a token malformed, forged, made for another
  purpose or out of its time is `bearer`, with a challenge that names it
  invalid.
- **Sessions.** A session's cookie is `__Host-session` unless the
  application names another: `Secure`, `HttpOnly`, `SameSite=Lax` unless
  the application asks for `Strict`, of the path `/` and with no
  `Domain`. It carries 256 random bits and nothing else, and the session,
  its subject, its form's token and when it was begun and last used, is
  kept in the store's `Kv` under the SHA-256 of that id. An id the store
  does not hold is refused, never begun, and so is a cookie sent twice.
  Every sign-in begins a session under a new id and ends the one the
  browser carried, whoever's it was; a session whose rights change is
  rotated alike, keeping its subject and its sign-in's time. A session
  ends once it is unused for its idle time, two hours unless the
  application says, or older than its absolute lifetime, a day unless
  the application says, and the browser keeps its cookie for what is left
  of that lifetime. Its use is written at most once a minute, or at half
  its idle time where that is shorter.
- **Sessions ended at once.** The store keeps an epoch for each subject
  under the subject's SHA-256: a number, 0 where none is kept, and the
  second its sessions were last all ended. A session is begun under the
  number read before it is written, keeps it when it is rotated, and is
  found only where it equals the subject's, so every request that
  carries a session reads the epoch beside it. `end_all` moves the
  number on by one, written only over what it read and read again up to
  eight times where another request wrote first, so a session begun
  while it runs is ended with the rest; `end_others` moves it on only
  from the caller's own number, refuses `no_session` otherwise, and
  begins the caller's session again under the new one. An epoch kept as
  nothing that is one, or at the last number, is a `setting`, and admits
  nobody. The second never moves back. A bearer token is held to it only
  by `bearers_with`: one issued in that second or before is
  `bearer_ended` (401, challenged as an invalid token), and one that
  names no subject is asked nothing.
- **Requests from another site.** A request of any method but `GET`,
  `HEAD`, `OPTIONS` and `TRACE` passes where its `Sec-Fetch-Site` is
  `same-origin` or `none`, and else where its `Origin` is one of the
  application's origins. An `Origin` of another, `null`, one sent twice,
  or a `Sec-Fetch-Site` with no `Origin` is `cross_origin`, `403`. A
  request that says neither passes where it carries no session's cookie;
  one that carries a session carries its form's token, in `x-csrf-token`
  or in a form's `_csrf` field unless the application names others, or
  is `csrf_token`, `403`.
- **Sign-in at a provider.** A sign-in draws a state, a PKCE verifier,
  whose `S256` challenge is sent, and, for `OpenID` Connect, a nonce, and
  keeps them in the store, never in the browser, under a random token
  that the cookie `__Host-sign-in` names, for ten minutes unless the
  application says. The browser's answer takes them, so a sign-in is
  answered once and in the browser that began it alone: a replayed
  answer, or one taken to another browser, is `no_flow`. Its state is
  held to the one kept, and its issuer to the provider's where the
  application names it (RFC 9207); its code is exchanged with the
  verifier; and an `OpenID` provider's ID token is checked by `webhook`'s
  rules, held to the nonce kept and to the access token and the code its
  hashes name. A sign-in at an `OpenID` provider asks for the scope
  `openid` beside the application's.
- **A device's sign-in.** On a device with no browser of its own (RFC
  8628) the device code is kept in the store under a token the cookie
  `__Host-device` names for as long as the provider's codes last, and its
  page is shown the user code alone. The page asks whether the person
  has answered as often as it likes, and the provider is asked no more
  often than its interval allows, longer after it asks the device to
  slow down or is busy; its answer, a token or a refusal, takes the flow.
  A page claims its turn in the store before it asks, so that of two
  that ask at once only one asks the provider.
- **Revocation.** A token the application keeps, such as a refresh token,
  is revoked at the provider as the person signs out (RFC 7009).
- **Passkeys.** Each ceremony of `webauthn`'s, a registration or a
  sign-in, is kept in the store under a token the cookie
  `__Host-passkey` names, and the browser's answer takes it, whether the
  answer holds or not.
- **What is kept.** Every record is kept below `auth` unless the
  application names another prefix, under the SHA-256 of the token that
  names it. The store's `Kv` keeps a record until it is removed, so a
  session or a flow whose time is up is removed when it is next
  presented.
- **In an application.** An extractor does not wait, so the session and
  the bearer token a request carries are found by the admissions of
  `AppAuth::bearers` and `AppAuth::sessions` before its handler runs and
  put beside it, each application admitting each one way: a request with
  no token or no cookie carries `no_bearer` or `no_session` beside it.
  A handler takes a `Bearer`, a `Session`, a `MaybeSession` or
  `SameOrigin` as an argument, and a request whose session or token was
  refused is answered with the refusal in its place. A `Bearer` or a
  `Session` of an application that admits none finds nothing beside its
  request, and is answered `setting` (500), with a line in the log that
  names the admission the application does not make: it is the
  application's fault, and no request could ever pass it. A connection
  a host holds past the router reads them from its request's extensions
  with `Bearer::admitted` and `Session::admitted`.
