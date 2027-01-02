# Lunarlight — specification, L3's edge of sign-in

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. The engines a sign-in is made
of are in [L2 engines of sign-in](l2-signin.md), and how Moth joins this
edge to an application is in [Moth's auth](moth-auth.md).

## L3 `lunarlight-signin` (Rust only)

`signin` signs a client or a person in, keeps their session, and refuses a
request another site sent. It reads a request's `HeaderMap` and answers
with cookies, both the `http` crate's, and asks for the store, a clock,
random bytes and a cipher as ports. Every credential is a `Secret`, and
nothing prints one.

- **Taken in parts.** Four features, on by default, each bring what the
  rest needs none of: `password` the hashing of `crypto`'s `password`,
  `oauth` the sign-in at a provider and on a device, `passkey` the
  ceremonies of `webauthn`, `access-key` the keys people make. Sessions,
  bearer tokens, links, a second factor, the check of a request's origin
  and policies are there without them.
- **Refusals.** Each refusal is its own kind with its own status. Its
  sentence names what was refused and never which check of a component's
  failed, which the component's reason, kept beside it, names for the log.
  Its sentence and its explanation are messages of the crate's catalog. A
  `setting` has no sentence as one, as it names a part of the application.
- **Bearer tokens.** A client carries a `token` made for one purpose
  under the application's keys in its `Authorization` (RFC 6750). None,
  or credentials of another scheme, is `no_bearer`, answered `401` with
  a `Bearer` challenge; an `Authorization` that cannot be read, is there
  twice or has no token is `unread_authorization`, `400` with a challenge of
  `invalid_request` (section 3.1); a token malformed, forged, made for another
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
  number read before its subject was judged, keeps it when it is rotated, and is
  found only where it equals the subject's, so every request that
  carries a session reads the epoch beside it. `end_all` moves the
  number on by one, written only over what it read and read again up to
  eight times where another request wrote first, so a session begun
  while it runs is ended with the rest; `end_others` moves it on only
  from the caller's own number, refuses `no_session` otherwise, and
  begins the caller's session again under the new one. An epoch kept as
  nothing that is one, or at the last number, is a `setting`, and admits
  nobody. The second never moves back.
- **Bearer tokens ended with them.** `Sessions::still` holds a token
  that is taken to its subject's epoch: one issued in the second the
  sessions were last ended, or before it, is `bearer_ended` (401,
  challenged as an invalid token). An equal second is refused, since
  nothing says which came first. One that names no subject is asked
  nothing, and a store that does not answer admits no token it was to
  be asked of. The token's second is read by the minter's clock and
  the ending's by the application's: a minter behind by some seconds
  has its tokens refused that long after an ending, and one ahead has
  a token of that long before an ending taken.
- **Kinds that say more.** `bearer_ended` and a link's `token_expired` are
  told apart from other refusals: only whoever holds a real token meets
  them, and has to know to ask for a new one.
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
- **Whom a session is begun for.** `Sessions::proving` reads a subject's
  epoch and answers a `Proving`, before anything of them is judged; what is
  judged is read after it. Once it held it is a `Proven`, for which alone
  `Sessions::start`, `SecondFactor::begin` and `waive` begin anything, under
  the epoch it holds. So sessions ended between the two end that one as well,
  a password reset's among them.
- **Who answers a `Proven`.** A password is judged as the account has it
  after the epoch was read, whoever the address is of. A link is judged, and
  its epoch read, by one read. A passkey's sign-in takes the `Proving` of the
  account its record is kept with. For a provider's, and for a sign-up, the
  application says that it held.
- **A password kept.** A hash is written only in place of the one that was
  judged, in one step of the application's accounts, so nothing judged under
  an old password undoes a reset that was kept meanwhile. A change is then
  `credentials` and a reset by another link `no_token`; a hash made again as
  its holder signs in is let go.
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
- **An address left.** A reset keeps the address it was sent to, and is
  `no_token` once the account signs in by another. A sign-in link keeps it
  alike, and is `link`.
- **A session ended under way.** `Sessions::stands` says whether a session a
  request was found to carry is kept still, under its subject's epoch. It is
  asked just before a second factor is turned on or off, recovery codes are
  made or a passkey is added, each `no_session` otherwise. `rotate` and
  `end_others` begin no session again that was signed out of. So the record of
  a session ended with its subject's others is left to the sweep: `end_others`
  reads one that is gone as a sign-out.
- **A sign-out as a session is renewed.** The new record is written first, and
  a mark then in place of the old one, only over what was read. Where a
  sign-out took the old one, the new one is removed and the answer is
  `no_session`. A sign-out that finds the mark ends what it names, over 32
  renewals at most, and past them says that the store did not answer.
- **What the mark is.** It holds the SHA-256 the new record is kept under,
  which opens nothing, and ends in five minutes: a request that carries the old
  id follows it until then, and one that found the session before follows it
  while it is kept. Every other reader finds no session, and the sweep removes
  it an hour after it ended. A renewal cut short leaves the old session, and a
  new one whose id nobody has, which its idle time ends.
- **A verification.** The link says that its reader has the mailbox, and not
  that they asked for the account: anybody asks for one by any address, with
  a password of their own. So an account that has a password is verified by
  the two together. A wrong one is `credentials`, counted against the account
  as a change's is, and leaves the link as it was, as an outage does.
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
  an account or not. The store is asked for the same in each: a token is
  kept for an address that is sent none too, with an empty address or
  mark, which no account has, so it opens nothing. What a person is sent, a link's token or that the
  address is taken, is put in an outbox, and whether it went changes no
  answer. An address is held to three such
  mails at once and one more every ten minutes unless the application
  says.
- **Sent once the answer is.** A mail takes a dialogue with a server, and
  only an address with an account is sent one, so an answer that waited
  for it would say so by its time. A password's work and a link's take an
  `Outbox` and no other sender: a list in memory over the port the
  application implements, which holds a notice and answers at once.
- **The outbox's work.** The program runs it once it has answered, eight
  notices at a time at most: `begin` for one that goes on, `finish` for one
  that may stop once it is done. Work that is dropped leaves what it had
  not begun to the next.
- **An outbox that is full.** It holds 256 notices unless the program
  says. One more is let go of and the answer is as ever. A refusal would
  name the address, as one with no account puts nothing there. The program
  is told as the next work is asked for, and not while the request waits,
  so that a slow log says nothing either.
- **A notice that was lost** is told to the program by its kind, how many
  and why, `unsent`, `cut` or `full`, and never by its address, its link or
  its words. A notice is written to no store, as it holds a live link: a
  process that is killed loses what waits, and its reader asks again.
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
  address is, a token is signed, its SHA-256 is kept below `magic-link` with
  the address and the second it ends at, and the mail is written, whoever the
  address is of. For an address nobody signs in by, what is kept names no
  address, token and mail are let go, and the answer is the same. What the application's
  own port takes to find somebody or nobody is not made equal. A subject no token carries is a `setting`, which is said of an
  address that signs somebody in alone.
- **A link's mail.** The application words a subject, a text and, where
  it has one, an HTML part, each part with `{link}` where the link
  goes; a part without it is a `setting`. The link is written into the
  text as it is, and into the HTML part with `&`, `<`, `>`, `"` and `'`
  escaped. The subject is sent as it is written. The mail is put in the
  outbox a password's notices are, and whether it went changes no answer.
- **Opening a link.** The token is read from the query, where it is
  named once, or handed over from a form's field. It is checked as a
  bearer token is. One that names no subject opens nothing, and neither
  does one issued in the second its subject's sessions were last all
  ended, or before it. One that is not kept opens nothing, nor does one
  whose address signs in another subject by then, or nobody, as the
  application's port is asked again. Then it is spent: what is kept of it is
  removed in one step, so of requests that carry one link one is signed in.
  A session is begun as every sign-in begins one, ending the one the browser
  carried. A link whose session could not be begun is kept again. A link is looked at with
  nothing spent, which answers its subject, or what opening it would
  refuse it as.
- **A link refused.** A link that can no longer be used is `link`,
  `400`, with one sentence and one explanation, whether it is
  malformed, forged, made for another purpose, out of its time, spent,
  sent to an address its subject left, ended with its subject's sessions or names nobody. Which it was is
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
  subject, answers the page with `Referrer-Policy: same-origin`, and
  sends the browser on to an address with no token in it.
- **Policies.** A policy is one ability of the application's, named
  for its log, and the rule of who has it: a function of who asks and
  of the thing, which waits for nothing. It rules a thing allowed,
  denied or hidden. An
  `Allowed` is made for who asks, and asks the policy of the thing that
  was found. A thing denied is `forbidden`, `403`, its
  ability named in the log alone. A thing hidden is `not_found`, `404`,
  as a thing a lookup did not find is: the two are one refusal, with
  one sentence and no cause, so neither the answer nor a problem's
  detail says which it was. What a policy rules of the subject alone is
  ruled as the `Allowed` is made, before anything is looked up, and one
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
  verifier; and an `OpenID` provider's ID token is checked by `openid`'s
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
- **A sign-in with no store.** `ReplayableProvider` wraps a `Provider` and
  asks a `Sealer` where that asks a store. What the store would keep, with the
  second it ends at, is sealed in the flow's cookie, for a purpose of its own
  and bound to the cookie's name, the client, both endpoints and the redirect
  URI, so a sign-in begun at one provider is `no_flow` at another.
- **Read and not taken.** Such a sign-in is judged as one in a store is, but
  stays: an answer sent again is sent to the provider again, which refuses a
  code it redeemed.
- **A device's sign-in with no store.** Its cookie holds the device code, the
  interval and when the provider may next be asked, and is written again each
  time it was, its end as it was. A page that asks too soon is told to wait and
  handed no cookie. One that sends an older cookie asks sooner: the provider's
  `slow_down` is what holds it.
- **Sessions with no store.** `IrrevocableSessions` seals a session, its
  subject, its form's token, its times and what the application adds, in the
  cookie `__Host-session`, bound to that name. It lasts an hour unless the
  application says, a day at most, from its sign-in, and has no idle time. It
  ends at the sooner of the time it was begun for and the one that is set as it
  is read; one that says it was begun more than a minute ahead is `no_session`.
- **What such a session is not.** Nothing ends one: `cleared` takes the cookie
  from the browser alone. `Sessions::end`, `rotate`, `end_others` and `stands`
  refuse one as a `setting`, and so does an access key made in it, since an
  answer that it was ended would be believed.
- **The keys of cookies.** `CookieKeys` holds a key of 32 bytes or more and
  those before it, which open and never seal. Replacing the key with none named
  before it ends every session and sign-in at once.
- **A cookie too long.** One past 4,096 bytes, its name and its attributes
  counted, is `overfull`, `500`, and not set. A value longer than that is
  `no_session` or `no_flow` and is not decoded.
- **Revocation.** A token the application keeps, such as a refresh token,
  is revoked at the provider as the person signs out (RFC 7009).
- **Passkeys.** Each ceremony of `webauthn`'s, a registration or a
  sign-in, is kept in the store under a token the cookie
  `__Host-passkey` names, and the browser's answer takes it, whether the
  answer holds or not. The first of an account is a sign-up's, by
  `begin_sign_up` and `finish_sign_up`. One more is added by `begin_adding`
  and `finish_adding`, which take the session and refuse one signed in to
  ten minutes ago or more, unless the application says, as `not_fresh`. A
  ceremony that adds one keeps whose account it is, and is `no_flow` in
  another's session and as a sign-up; a sign-up's adds none. A user of
  another handle than the account's passkeys have is a `setting`; an account
  with none has no handle to hold it to, and its passkey opens it alone.
- **A second factor.** A person confirms a sign-in by a TOTP code of
  `token`'s, or by a recovery code. `Passwords::prove` and
  `MagicLinks::prove` say whose a first factor is and begin no session;
  `SecondFactor::begin` then begins one for an account with no second
  factor, and a half sign-in for one that has it.
- **A half sign-in.** It is no session: a record of its own, whose it is
  and the epoch it was begun under, under a random token the cookie
  `__Host-second-factor` names, for five minutes unless the application
  says. It answers whose it is, and a code. It is of the epoch its first
  factor was judged under, and is `no_flow` once that was moved on.
- **A half sign-in answered.** A code that holds takes it, and a session is
  begun as every sign-in begins one, ending the one the browser carried
  until then. It is begun under the half sign-in's epoch, so sessions ended
  while a code is judged end it too.
- **No way past it.** `Sessions::start`, in which every other sign-in
  ends, reads whether its subject has a second factor and refuses one that
  has, `setting`, `500`, as the route asked for no code. A session of such
  an account is begun by `SecondFactor` alone: once a code held, by a
  passkey that verified the person, or by `waive`, which an application
  names for a sign-in that was of two factors elsewhere.
- **A code.** It holds as `Totp::check` says, past the last step taken for
  the account, so a code is taken once and none of an earlier step after it
  (RFC 6238, section 5.2; NIST SP 800-63B, section 3.1.4.2). The step, the
  count of wrong codes and the recovery codes left are one record, written
  only over what was judged and judged again up to three times, so of two
  requests with one code one is let in. A code that does not hold, for
  whichever reason, is `second_factor`, `401`, and leaves the half sign-in
  as it was.
- **Tries.** Each account is let five codes at once and one more every
  five minutes unless the application says, whatever addresses they come
  from, counted before the code is looked at, and recovery codes alike,
  counted apart. A hundred wrong codes in a row turn the app off for the
  account (NIST SP 800-63B, section 3.2.2), `throttled` with no wait, until
  a recovery code holds or an app is enrolled again.
- **An app turned off is told.** Whoever tried the hundred codes had proved
  the first factor, so the person is sent `app_off`, whose mail says that the
  password should be changed. Where they are reached is asked before the last
  of the hundred is looked at: where that is not answered it is `accounts`,
  and is neither judged nor counted.
- **Recovery codes.** Ten at a time, each 112 random bits as 28 hex digits
  in groups of four, shown once. At 112 bits a plain hash is enough (NIST
  SP 800-63B, section 3.1.2.2), so each is kept as its SHA-256; one is
  read in either case, with hyphens, spaces or neither, compared with each
  kept hash in constant time, and gone once it holds.
- **The secret at rest.** It is sealed through `crypto`'s `Sealer` for the
  purpose `lunarlight-signin.second-factor.v1`, bound to the account's
  subject, under a key of 32 bytes or more: one copied into another
  account's record opens there for nobody. A key that was replaced is
  named with `sealed_before`, and a secret it sealed is sealed under the
  new one as its next code holds. A secret in `crypto`'s earlier form is
  opened too, unasked, under each of these keys once none opened it in the
  form secrets are sealed in, and is sealed anew with its next code. A
  factor lasts as long as its account, and nobody else could have sealed
  it. A cookie of that form is none, and its holder signs in again.
- **Enrolment.** The secret is shown once, as base32 and as the
  `otpauth://` address, and waits ten minutes for a first code. Until one
  holds the account's sign-in is as it was, and an app enrolled before
  stands. The first code takes the enrolment, so one request is shown the
  recovery codes, and begins the session again under a new id.
- **A change to it.** Enrolling, turning it off and new recovery codes ask
  for a session signed in to within ten minutes unless the application
  says, or are `not_fresh`, `401` (OWASP ASVS 5.0, 7.5.1). The person's
  other sessions stand, and the application offers to end them (7.4.3).
- **A change is told.** A password changed or reset, a passkey registered,
  a second factor turned on or off, new recovery codes, one that was used
  and an access key made are each a `Notice` put in the `Outbox` (NIST SP
  800-63B, section 4.6; OWASP ASVS 5.0, 6.3.7). It goes to the address the
  application's `Contacts` name, asked for before anything is changed: where
  they do not answer nothing is, and where they know none nobody is told.
- **In whose language.** A notice names a language, which its sender words it
  by: the one the application keeps of whoever it is for, on the `Account` or
  in the `Contact` its `Contacts` answer. None is guessed from an address.
- **Where none is kept,** a link that verifies or resets is in the language of
  the request, which `Outbox::read_in` is told of. A notice of something done
  names none: an intruder who did it would choose the language of the warning.
- **A link that signs in** is the exception: its mail is in the request's
  language whatever is kept, by `MagicLinks::also`, as `Addresses` answers a
  subject alone. A stranger chooses among the application's own wordings.
- **A sign-in of just now.** `Session::signed_in_within` refuses a session
  signed in to longer ago, `not_fresh`. A route asks it before it changes
  an address.
- **Beside a passkey.** A passkey whose authenticator verified the person
  is two factors in one and is not phished (NIST SP 800-63B, sections
  3.1.7 and 3.2.5), so `begin_with_passkey` begins a session. One that did
  not verify them is a first factor, and is asked for a code.
- **Access keys.** A person makes a key with a name of 1 to 100 bytes,
  scopes (RFC 6749, section 3.3) and an expiry, a second to 366 days
  unless the application says, and holds fifty at most unless it says, a soft
  limit that keys asked for in one moment may pass. A
  key given a scope its maker does not have, or made otherwise outside
  these, is `access_key_unmade`, `422`; one that makes another hands on
  its own scopes at most, and until its own time is up at most. A person
  makes one in a session signed in to within ten minutes, unless the
  application says, or is refused `not_fresh`.
- **How a key is written.** The application's mark, 2 to 16 lower-case
  letters and digits, `_`, 40 hex digits of 160 random bits, and the first
  8 hex digits of the SHA-256 of all before them. So a scanner of secrets
  finds one by `AccessKeys::pattern` and tells it by its check, and one
  mistyped is refused with nothing asked of the store. It is shown once and
  kept as its SHA-256, whose digits are its id in its holder's list.
- **A key carried.** It is the bearer credential of a request (RFC 6750,
  section 2.1). None is `no_bearer`, one that cannot be read
  `unread_authorization`, and one mistyped, unknown, out of its
  time or ended is `access_key`, `401` with a challenge that names it
  invalid, why for the log alone. Its last use is written at most once an
  hour.
- **A key ended.** It keeps the epoch of the session it was made in, or of
  the key that made it, and is ended with the sessions of that epoch, however
  late the request that made it was finished. An application whose keys
  outlive a reset asks for that by name.
- **A list of keys.** It holds those that are taken and those that are not,
  each with why: `expired` or `ended`. Those that are not do not count toward
  the fifty. A list is no longer than that, so the oldest of them goes as a
  key is made that would lengthen it.
- **A key revoked.** Its record goes first and its place in the list
  after, so a key said to be revoked opens nothing. Somebody else's key is
  `not_found` as one that is not there is, for the same read of the store.
- **A scope asked for.** `AccessKey::granted` holds the scopes of a key to
  those a route needs: one lacking is
  `insufficient_scope`, `403`, with the challenge of `oauth`'s
  `BearerChallenge` that names them.
- **What is kept.** Every record is kept below `auth` unless the
  application names another prefix, under the SHA-256 of the token that
  names it; a second factor under its subject's, and a key's place in its
  holder's list below the holder's. The store's `Kv` keeps a record until it is removed, so a
  session or a flow whose time is up is removed when it is next
  presented, or swept.
- **A sweep.** `Sessions::sweep` looks at a page of what is kept below their
  prefix and removes what is past its time: sessions, links and flows an hour
  past it, access keys thirty days, and a limit's count once it holds nothing.
  A record is removed only where it is still what was read. A second factor,
  an epoch and what `signin` did not write are never removed; a record of
  no kind it keeps is counted as foreign in the store's `Swept`.
- `testkit`'s `FakeAccounts`, `FakeAddresses`, `FakeContacts` and
  `FakeNotices` stand in for an application's, and its
  `accounts_conformance` is the suite an application holds its own
  accounts to.

## L3 `lunarlight-signin-mailer` (Rust only)

`Notifier` is `signin`'s `Notices` over a mailer of `mailer`, for a program
that sends what a sign-in says as mail.

- A link that verifies or resets is written into the program's `Wording`. A
  sign-in link's mail is sent as `signin` wrote it.
- The port answers `NoticesError` for any failure. Why is told to what the
  program names, by the notice's kind and an error that holds neither an
  address nor a link.
- A wording that leaves a notice out is refused as the notifier is made,
  unless the program says that it has none of its kind.
