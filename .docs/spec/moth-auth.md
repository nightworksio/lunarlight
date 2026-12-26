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
  nobody. The second never moves back.
- **Bearer tokens ended with them.** `AppAuth::bearers` holds a token
  that is taken to its subject's epoch: one issued in the second the
  sessions were last ended, or before it, is `bearer_ended` (401,
  challenged as an invalid token). An equal second is refused, since
  nothing says which came first. One that names no subject is asked
  nothing, and a store that does not answer admits no token it was to
  be asked of. The token's second is read by the minter's clock and
  the ending's by the application's: a minter behind by some seconds
  has its tokens refused that long after an ending, and one ahead has
  a token of that long before an ending taken.
  `AppAuth::bearers_outliving_resets` admits tokens without the store,
  each until it expires, for tokens of no account with a password.
- **Requests from another site.** A request of any method but `GET`,
  `HEAD`, `OPTIONS` and `TRACE` passes where its `Sec-Fetch-Site` is
  `same-origin` or `none`, and else where its `Origin` is one of the
  application's origins. An `Origin` of another, `null`, one sent twice,
  or a `Sec-Fetch-Site` with no `Origin` is `cross_origin`, `403`. A
  request that says neither passes where it carries no session's cookie;
  one that carries a session carries its form's token, in `x-csrf-token`
  or in a form's `_csrf` field unless the application names others, or
  is `csrf_token`, `403`.
- **Passwords.** An account is the application's, read and written
  through a port it implements: found by its address or its subject,
  added where no account has the address, in one step, and its
  password's hash and its address's verification kept. An address is
  named trimmed and in lower case, and is 1 to 254 bytes. A password
  chosen is held to the bounds `crypto`'s `password` names, 8
  characters to 1024 bytes, unless the application says, and is hashed
  by it, as Argon2id at the cost it names unless the application names
  another way.
- **Signing in by a password.** A password tried is counted against its
  address in `store`'s limiter before it is checked, right or wrong:
  five at once and one more a minute unless the application says, and
  past them `throttled`, `429` with a `Retry-After`. A count the store
  cannot keep lets nothing through. No account by the address, an
  account with no password and a wrong password are each `credentials`,
  `401`, and the first two hash the password all the same; a password
  longer than one is here is `credentials` and is not hashed. A
  password that holds begins a session as every sign-in does. One kept
  under another way of hashing is hashed again and kept, and a hash
  that could not be kept does not undo the sign-in. Where the
  application signs in verified accounts alone, another whose password
  holds is `unverified`, `403`. A password is changed by its holder's
  session and the current password, counted against the account alike.
  Once the new one is kept, every other session of the account is ended
  and this one begun again under a new id.
- **Links.** A reset and a verification are each opened by a token of
  256 random bits, kept in the store under its SHA-256 and the kind of
  link it is, with the account's subject and the second it ends at: an
  hour after a reset is asked for and a day after a verification is,
  unless the application says. Reading a token takes its record, so it
  is answered once; none kept is `no_token` and one past its time
  `token_expired`, each `400`. A reset keeps the SHA-256 of the kept
  hash it was asked for, and opens the account while it has that hash:
  a password changed or reset since ends it. A verification keeps the
  address, and opens nothing for an account that signs in by another.
  Neither signs anybody in.
- **A reset.** The token is taken before the account is read, so of
  requests that carry it one sets a password. Every session of the
  account is ended before the new password is kept and again once it
  is, so a session begun under the old one between the two is ended
  with the rest. A token that set no password for a reason that is not
  its own, accounts or a store that did not answer among them, is kept
  again as it was taken, with the second it ends at; one whose account
  is gone or whose password changed is not.
- **What an answer says.** An account asked for by an address that has
  one makes nothing, tells the address so, and answers as a new address
  is answered; a reset asked for answers alike whether the address has
  an account or not. What a person is sent, a link's token or that the
  address is taken, is handed to a port the application implements, and
  whether it went changes no answer. An address is held to three such
  mails at once and one more every ten minutes unless the application
  says.
- **Sign-in by a link.** A person asks by an address and is mailed a
  link to the application's own callback: an address of `https`, or of
  `http` at this machine, with no fragment. The link carries a `token`
  made for the purpose `magic-link` under the application's keys, as
  the parameter `token`, with the subject the application's port names
  for the address, 1 to 128 bytes and no secret. It lasts fifteen
  minutes unless the application says, within a minute to an hour, and
  is read with `token`'s leeway of a minute. Keys that hold none of the
  id the application signs under are a `setting`, as no link would
  open.
- **Asking for a link.** An address is named as a password's is, and
  one that is none is `address`. The address is counted first, three at
  once and one more every ten minutes, and then the client its host
  names, ten at once and one more a minute, each unless the application
  says. Past either is `throttled`, and a client past its limit is
  counted against no address. A request whose host names no client is
  held to its address alone. Then the application is asked whose the
  address is, a token is signed and the mail is written, whoever the
  address is of: for an address nobody signs in by, both are let go,
  nothing is sent, and the answer is the same. What the application's
  own ports take, to find somebody or nobody and to send, is not made
  equal. A subject no token carries is a `setting`, which is said of an
  address that signs somebody in alone.
- **A link's mail.** The application words a subject, a text and, where
  it has one, an HTML part, each part with `{link}` where the link
  goes; a part without it is a `setting`. The link is written into the
  text as it is, and into the HTML part with `&`, `<`, `>`, `"` and `'`
  escaped. The subject is sent as it is written. The mail is handed to
  the port a password's notices go through, and whether it went changes
  no answer.
- **Opening a link.** The token is read from the query, where it is
  named once, or handed over from a form's field. It is checked as a
  bearer token is. One that names no subject opens nothing, and neither
  does one issued in the second its subject's sessions were last all
  ended, or before it. Then it is spent: the SHA-256 of the token is
  written below `magic-link`, with the second its time and the leeway
  are up, where nothing is written yet, in one step, so of requests
  that carry one link one is signed in. A session is begun as every
  sign-in begins one, ending the one the browser carried. A link whose
  session could not be begun is unspent again. A link is looked at with
  nothing spent, which answers its subject, or what opening it would
  refuse it as.
- **A link refused.** A link that can no longer be used is `link`,
  `400`, with one sentence and one explanation, whether it is
  malformed, forged, made for another purpose, out of its time, spent,
  ended with its subject's sessions or names nobody. Which it was is
  the log's alone.
- **What binds a link.** Nothing binds a link to the browser that asked
  for it: it opens in whichever browser its mail is read in. So the
  request that opens one can be sent by another site, and signs its
  browser in to the account of whoever asked for the link. That is a
  sign-in the person did not ask for, which no cookie and no CSRF check
  holds off, as the request is a `GET` that carries neither. Nobody
  else's account is opened by it, since nobody else holds the token.
- **A link's callback.** An application's callback signs nobody in on
  `GET`. It looks at the link, shows a page that names the account, and
  opens the link on the page's `POST`, which the CSRF check holds to
  the application's own pages; a mail scanner that fetches the link
  then spends none. It asks before it ends a session of another
  subject, answers the page with `Referrer-Policy: no-referrer`, and
  sends the browser on to an address with no token in it.
- **Policies.** A policy is one ability of the application's, named
  for its log, and the rule of who has it: a function of who asks and
  of the thing, which waits for nothing. It rules a thing allowed,
  denied or hidden. A handler takes a policy as an argument, which
  reads who asks from the session or the bearer token admitted beside
  the request and is refused as that is where there is none, and asks
  it of the thing it found. A thing denied is `forbidden`, `403`, its
  ability named in the log alone. A thing hidden is `not_found`, `404`,
  as a thing a lookup did not find is: the two are one refusal, with
  one sentence and no cause, so neither the answer nor a problem's
  detail says which it was. What a policy rules of the subject alone is
  ruled as the argument is taken, before anything is looked up, and one
  it allows so is asked nothing of the thing.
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
- **A provider's keys.** An application hands over the keys an ID token is
  checked with, or `oauth`'s `ProviderKeys`, which fetches and keeps them:
  `Provider::finish_kept` and `poll_device_kept`. The token is then held to
  its form, its issuer, its audience and its times first, and its key looked
  for after, so the provider is asked for no key of a token that could not
  pass. A key the provider does not publish, or one that does not fit, is
  `id_token`, `401`; keys that could not be read are `provider_keys`, and a
  provider that did not answer `unreachable`, each `502`.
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
  refused is answered with the refusal in its place.
- **Not wired.** An application one of whose routes takes a `Bearer`, a
  `Session`, a `MaybeSession` or an `Allowed` policy of one of them, and
  that does not admit it, does not start, as no request could ever pass
  the route: the start is refused `unwired`, naming the route and the call
  of `AppAuth` it lacks. `SameOrigin` needs neither.
- **Past the router.** A connection a host holds past the router reads
  them from its request's extensions with `Bearer::admitted` and
  `Session::admitted`, which refuse `setting` (500) where the application
  admits none: no route names what such a connection takes.
