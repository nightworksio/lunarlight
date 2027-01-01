# Lunarlight — specification, L2 engines of sign-in

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use.

These are the engines a sign-in service is made of: short signed tokens
and the codes of an authenticator app, cookie sessions, and passkeys;
Lunarlight's wasm module built with `auth` answers all three (ADR-0015).

The others are in [L2 engines](l2.md),
[L2 engines that speak to services](l2-services.md),
[L2 engines that read the web](l2-web.md) and
[L2 engines that read what people write](l2-text.md).

## L2 `lunarlight-token` (Rust + TS + Go, ext + wasm + c + python)

- Short signed tokens for a purpose, with an expiry, for a magic link, an
  invite or a consent value: a JWT (RFC 7519) held to RFC 8725, which
  `crypto`'s `jws` writes and reads. Every scanner that knows a JWT finds
  one, and `redact` withholds it as the shape `jwt`.
- The header's `typ` is the purpose and `+jwt`, so a token of one purpose,
  or any other JWT, never passes for one of another; a purpose that would
  name a type of a standard, as IANA registers them (`at`, `logout`,
  `dpop`), is refused as `bad_purpose`. `alg` is the key's,
  HMAC-SHA-256 or Ed25519: a token that names another, `none` among them,
  or marks an extension as critical is refused before its signature is
  looked at. `kid` picks one of the keys held, and no key is fetched.
- The claims are `iss`, `sub` and `aud` where the caller names them, `exp`,
  `iat` and a random `jti`, each within its bounds; an `nbf` is held to and
  any other is passed over. A header or claims in which an object names a
  member twice are refused. An issuer is checked where the reader names
  one. A token that has an audience is read by whoever names it alone.
- A token has one text and so one hash: what is signed is the text, the
  signature is read in one spelling, and no second signature holds. ES256
  is not offered, as anybody makes a second of each of its signatures.
- `Signing` is the one key new tokens are signed with, HMAC-SHA-256 by
  default and Ed25519 as an option, through `crypto`'s `Signer`, with a
  `jti` of 16 bytes from `rand` and the second `clock` reads. `Keys` is
  every key a token is read under, by its id, so a key is rotated by
  signing with a new one while the old one still reads. A shared key
  shorter than 32 bytes is refused.
- `Keys::read` checks a token's form within 4 KiB, its key id, its
  algorithm, its signature through `crypto`'s `Verifier`, its purpose, its
  claims, its issuer, its audience and its times against the clock with a
  stated leeway (a minute by default), in that order, and reads nothing a
  token claims before its signature holds.
- Each refusal is a `Kind`: malformed, unknown key, wrong algorithm, bad
  signature, wrong purpose, wrong issuer, wrong audience, not yet valid,
  expired and already used.
- A token used once is written to the caller's store under its hash with
  one compare-and-set, never a read and then a write; `Spend` names the
  key and how long it is kept, and `Claims::once` takes whether the write
  was the first. Nothing here reads or writes a store.
- A token is a `Secret` and never prints; it leaves through `expose`. Its
  owner keeps it as `Hash`, `sha256:` and the 64 lowercase hex digits of
  its SHA-256, compared in constant time. `Hash::read_hex` reads the digits
  alone, by that name, and `read` never does. `Token::random` makes a token
  of 32 random bytes alone. Errors explain themselves through `problem` behind a
  feature. What each says is a message of the crate's catalog, and `said()` its
  id with its arguments, the words of a signer, a verifier or a source of random
  bytes private. Vectors under `vectors/token/`.
- `Totp` is TOTP (RFC 6238), the code an authenticator app shows: a
  secret of 16 to 64 bytes, drawn as 20 and read and written in base32,
  and the HMAC-SHA-1 of the 30-second step under it, truncated to 6
  digits (8 at most) as RFC 4226 says. `Totp::check` holds a code of the
  step now or one either side, and answers the step it holds at; the
  caller hands back the last step it took, and a code at or before it
  holds nothing, so each is taken once. The caller counts the wrong tries.
  `Totp::uri` writes the `otpauth://` address an app reads the secret
  from, under an issuer and an account of 1 to 128 bytes with no `:`, or
  refuses `bad_label`.
- The TypeScript package makes and reads the same tokens with its own
  code: HMAC-SHA-256 and Ed25519 through the `crypto-rustcrypto` package,
  which asks WebCrypto, and the time from `clock`.
- In PHP `Lunarlight\Token\` is the extension's, over the crate: it signs
  and checks with aws-lc, draws from a `Random\Randomizer` or
  `random_bytes()`, and is told the time by a clock it is handed or by
  PHP's own. A token or a code it is handed is a `Secret`, as a
  `SensitiveParameter`, and one that is not UTF-8 is a `ValueError`.

## L2 `lunarlight-session` (Rust + TS + Go, wasm + c + python)

- A cookie session's core, with no store and no cookie, so every
  language and framework that keeps a session answers alike; `signin`
  keeps its sessions and guards its forms through it.
- `SessionId` is 32 random bytes from `rand` in base64url, drawn at every
  sign-in and every change of a session's rights, a `Secret` that never
  prints and leaves through `expose`. `SessionKey` is the SHA-256 of an
  id through `crypto`'s `Digest`, `sha256:` and 64 lowercase hex digits,
  compared in constant time: the store keeps a session under it, so a
  copy of the store names no session a browser could present, and the key
  of whatever a cookie presents is looked up, never begun.
- `Limits` keeps a session `IDLE` (two hours) unused and `ABSOLUTE` (a
  day) at all unless the caller says. `Limits::standing` judges a session
  signed in to at one second and last used at another, in whole seconds:
  expired from its absolute lifetime on, which is asked first, idle from
  its idle time on, and else live, to be written as used again (`touch`)
  every `TOUCH` (a minute), or half its idle time where that is less.
  `Limits::left` is what the cookie's `Max-Age` says.
- `CrossSite` holds the origins the application's pages are served from,
  each read as `http`'s `origin_of` reads one. `CrossSite::sent` reads a
  request's method, `Sec-Fetch-Site` and `Origin`: a safe method, a
  `Sec-Fetch-Site` of `same-origin` or `none`, and an `Origin` of the
  application's are its own; another `Origin`, and a `Sec-Fetch-Site`
  with none, are another site's; and a request that says neither is
  unsaid. `CrossSite::check` lets an unsaid request through where it
  carries no session and else where it carries back its session's
  `FormToken`, compared in constant time as a `Form`. A `FormToken` is
  drawn as an id is and apart from it, names no session, and never
  prints; an empty one is none, and is carried back by no request. A
  `Form` prints the redaction of both tokens.
- Errors are `Kind`s, `cross_origin` and `form_token` refusing a request
  and the rest the caller's, and explain themselves through `problem`
  behind a feature. What each says is a message of the crate's catalog, and
  `said()` its id with its arguments, the words of the source of random
  bytes private. Vectors under `vectors/session/`.
- The TypeScript package answers the same with its own code: the id's
  SHA-256 through the bytes package, the random bytes from the
  platform's.

## L2 `lunarlight-webauthn` (Rust + TS + Go, wasm + c + python)

- Passkeys on the server, sans I/O: Web Authentication Level 3's
  registration and authentication checked by a relying party, in the order
  of its sections 7.1 and 7.2, the first check that fails naming the
  refusal. A refusal's kind is for the caller's logs; a person is shown one
  refusal whatever the kind, since one that tells a wrong origin from a
  wrong challenge from a wrong signature answers whoever probes it.
- `RelyingParty` is built by `builder` or read from JSON by `from_json`,
  and refused then where it could not hold: an id that is a domain in lower
  case, a name, exact origins (`https://` and a host with a port only where
  it is not 443, `http://` on `localhost` or a name under it, or an Android
  app's `android:apk-key-hash:`), top origins, algorithms by their COSE
  numbers (a public key's, not RSA over SHA-1; ES512 and Ed448 are not
  read), formats (`compound` only beside another), each format's roots
  (DER in base64 with padding, given once, only for a format that is
  allowed and reads a chain itself), Google's status list of Android
  attestation keys (`StatusList`, the JSON it serves at
  `https://android.googleapis.com/attestation/status`, its entries named by
  serial numbers in hexadecimal, read case-blind and with any leading
  zeros, one of digits alone naming the certificate of that number in
  decimal too, since the list does not say which it is and a revoked key
  taken is the worse fault, what else it holds passed over, and given only
  where `android-key` is allowed), and a
  challenge's lifetime of 30 seconds to 10 minutes. A format that vouches
  by a chain alone (`tpm`, `android-key`, `fido-u2f`, `apple`) is refused
  as `roots` with no roots unless `unrooted` is `allowed`. Its defaults:
  the user verified, a passkey kept where it can be found, Ed25519, ES256,
  ES384, RS256, PS256 and ML-DSA-44/65/87, `none` and `packed`
  self-attestation, no roots and no status list, a chain that reaches
  none refused, an
  Android key only where the phone's secure hardware keeps it (`keystore`
  `software` takes one in software too), no frame of another origin (one
  in a frame is taken on the pages `top_origins` names, where the browser
  names the page in `topOrigin`; `unnamed_top` `allowed` takes one whose
  browser names none), a
  counter that must go up where one counts (`unchecked` takes it and says
  so), synced passkeys taken (`refused` takes only one bound to a device),
  and five minutes.
- `begin_registration` and `begin_authentication` draw a 32-byte challenge
  through `rand`'s `Random` and write the options a browser's
  `parseCreationOptionsFromJSON()` and `parseRequestOptionsFromJSON()`
  read, with the `Ceremony` the caller keeps, as JSON, and drops once it is
  answered; the options ask for the attestation `direct` where a chain is
  checked, and `none` otherwise. `register` checks the ceremony, the
  challenge's lifetime (a ceremony issued more than 60 seconds ahead of
  the time it is checked at is refused as expired too), the
  client data (type, challenge, origin, frame), the attestation object (a
  CBOR map of `fmt`, `attStmt` and `authData` alone, `attStmt` a list
  where the format is `compound`), the authenticator
  data (its relying party, the user present and verified, the backup
  flags, attested data and extensions only where the flags say, and
  nothing after them), the id (at most 1023 bytes, the response's), the
  key's algorithm and the key, and the attestation (section 8): `none`;
  `packed`, self-attestation signed by the passkey under its own
  algorithm, or by a certificate's key held to section 8.2.1 and naming
  the authenticator data's AAGUID where it names one; `tpm`, its
  `pubArea` the passkey's key and its `certInfo` naming that key and the
  ceremony's hash, signed by a key certified as a TPM's (8.3.1), RSA over
  SHA-1 taken there alone; `android-key`, its certificate the passkey's
  key, alone in its chain describing a key, one generated to sign for this
  challenge and no app but this relying party's, in the secure hardware
  unless `keystore` says
  otherwise, its own dates set aside, and refused as `revoked` where the
  status list names a certificate of its chain, revoked or suspended,
  before the chain is checked to its roots; `fido-u2f`, a P-256 key's signature
  over U2F's registration; `apple`, its certificate the passkey's key
  naming the ceremony's nonce; and `compound` (8.9), 2 to 4 statements of
  the other formats, each read and allowed before any is checked, every
  one of which must hold, the record's `attestation` the most any of them
  vouched for. Each chain is checked by `crypto`'s X.509
  to that format's roots at the ceremony's moment; one that reaches none
  is taken as `uncertified` only where `unrooted` is `allowed`.
  `android-safetynet` is never read, and no revocation of an attestation's
  certificate is looked up: the status list is the caller's to fetch and
  hand over. It answers a `CredentialRecord`, written as JSON in the order of its names,
  the same in every language, whose `attestation` is `none`, `self`,
  `certified`, `certified_expired` (an Android key of a factory, below) or
  `uncertified`. `authenticate` checks the ceremony, the passkey
  allowed and the record's, the user handle, the client data, the
  authenticator data, the signature over the data and the hash of the
  client data, and the counter, and answers the record brought up to date.
- `Models` are the authenticator models a relying party takes, given as
  `models` in place of the roots of each format: a root of a format vouches
  for every model any of them made, and a `Model` holds its own. An
  attestation is checked last to the roots of the model it names, by the
  AAGUID of the authenticator data, or for `fido-u2f`, which has none, by
  the SHA-1 of its certificate's key (RFC 5280, section 4.2.1.2, method 1).
  A model not listed is refused as `model`, and so is what only the passkey
  vouches for, an AAGUID beside a `fido-u2f` statement among it, whose
  signature covers none; one with a status refused in force as `model_status`;
  and any as `models_expired` once the day the next metadata was due is over.
- The statuses refused are `REVOKED`, whatever the relying party says, and
  by default `USER_VERIFICATION_BYPASS`, `ATTESTATION_KEY_COMPROMISE`,
  `USER_KEY_REMOTE_COMPROMISE` and `USER_KEY_PHYSICAL_COMPROMISE`. A model
  is judged by the reports in force at the moment it is asked of, each
  from the day it took effect (`effectiveDate`, kept as `effective`; one
  of no day is in force while it is listed). A compromise is cleared by a
  FIDO certification of a later day in force then; `REVOKED` and a
  compromise of no day are cleared by nothing, and `UPDATE_AVAILABLE`
  alone clears nothing, since an attestation does not say whether an
  update was installed. A report
  stands for the whole model where it names one batch.
- A certificate a model lists is an anchor wherever it stands in a chain,
  the attestation's own among them, compared byte for byte, as the FIDO
  Metadata Statement has it; one that says it is no authority vouches for
  itself alone. Models beside roots, `none` or `unrooted` `allowed`, or a
  list of none, are refused as `models` when the relying party is built.
- `MetadataService` reads `Models` from the FIDO Metadata Service, version
  3 (its specification 3.1, section 3.2). `check` takes the metadata, a JWS
  of at most 32 MiB under RS256, ES256 or ES384: its `x5c` a chain to the
  root (GlobalSign's Root R3 for FIDO's own, `fido`), each certificate
  asked of its issuer's revocation list, its signature, its certificate
  made out to the service's DNS name, and for a server where it names a
  purpose, its payload, no object of which names a member twice, its `no`
  no lower than the number held, and the day of its `nextUpdate` not over, in UTC.
- `fetch` does so through `http`'s port, asking with the number held as the
  entity tag and answering nothing where nothing changed, then for the
  revocation lists the certificates name, once their chain, the signature
  and the name have held. A list that cannot be had refuses the metadata.
  `x5u` is not read, a model of UAF's alone is passed over, and so are a
  status and a root not read here. `Models::to_json` keeps the list, and
  `Models::only` cuts it to the models taken.
- Each of those checks is made unless the caller names it, for a server that
  is handed its metadata by hand: `check` takes `Revocation::Unchecked` in
  place of the lists, `overdue(Overdue::Allowed)` takes an issue past its
  day, whose models keep the choice and vouch by it, and
  `anchored_at(Anchor::NameAndKey)` trusts a root's name and key and not its
  dates (RFC 5280, section 6.1.1), and ends the chain at the certificate
  above the service's own that has them. `Models::judging(Judging::Latest)`
  judges a model by the reports of its latest day in force and those of no
  day, as section 3.1.3 has the latest report reflect the current status. A
  list's JSON keeps `overdue` and `judging`, and a model's its
  `attachments`, the `attachmentHint` of its metadata statement, which
  nothing is refused for.
- `AppAttest` checks Apple's App Attest, which writes Web Authentication's
  shapes for an app's key in an Apple device's Secure Enclave: built by
  `builder` or read from JSON by `from_json`, it takes App IDs (a Team ID
  of ten capital letters and digits, a dot and a bundle ID, at most 255
  bytes, each once), environments (`production`, the default, and
  `development`) and roots (Apple App Attestation Root CA by default,
  `APP_ATTESTATION_ROOT`). `attest` reads the attestation object of the
  format `apple-appattest` (`x5c` and `receipt` alone) and checks it in
  the order of Apple's "Validating apps that connect to your server": the
  chain to the roots at the moment given, the nonce of the authenticator
  data and the client data's hash in the credential certificate, the key a
  P-256 point whose SHA-256 is the key id, the RP ID hash that of an App ID
  taken, a counter of 0, the AAGUID an environment taken, and the credential
  id the key id. The id the app named is held to it too where the caller
  hands one over; with none, the certified key says it. It answers the
  `AppKey` the caller keeps, written as JSON in the order of its names, the receipt,
  and the two extensions App Attest writes without the flag that says
  they follow, `apple_validation_category_01` and
  `apple_bundle_version_01`, where they are written. `assert` reads an
  assertion (`signature` and `authenticatorData` alone) and checks the
  signature, ES256 over the nonce, the RP ID hash of the key's App ID,
  still taken, the key's environment, still taken, and a counter that went
  up, and answers the key brought up to date. The client data's hash is
  taken as the app handed it over, and the challenge is the caller's to
  draw and answer once; an app for macOS, named by a code-signing
  requirement, is not read. Apple's sample attestation is among the
  vectors. The TS package's `AppAttest` is built by `of` in place of
  `builder`.
- `AndroidAttest` checks Android's key attestation outside Web
  Authentication, App Attest's counterpart for an app's key in an Android
  phone's keystore: built by `builder` or read from JSON by `from_json`,
  it takes apps (`AndroidApp`, a package name of two parts or more between
  dots, each a letter then letters, digits and `_`, with the SHA-256 of
  each certificate it is signed with, each once, the package once), the
  least `SecurityLevel` taken (`software`, `trusted_environment`, the
  default, or `strong_box`), whether a phone that is unlocked or did not
  boot verified is trusted (`trust_unlocked_or_unverified_devices`, not by
  default), roots (Google's three, `ANDROID_ATTESTATION_ROOTS`, by default, the third on
  ML-DSA-87) and
  Google's status list. `attest` takes the chain the
  keystore answers, 1 to `MOST_CHAIN` certificates' DER, the key's own
  first, the challenge and the moment, and checks, in that order: each
  certificate read; the key's description, read as `android-key` reads
  it and the only one in the chain, since one nearer to the root would be
  of a key that may have written this one, names the app at most once, names
  the challenge, lets no other app use the key and says the keystore made it (`key_description`); the
  lower of the levels it was attested and is kept at is the level taken or
  above, and above software the secure hardware says it made the key
  (`security_level`); where the level taken is above software and the
  check does not trust an unlocked or unverified phone, the secure
  hardware's root of trust (`rootOfTrust`, tag 704 of its own list) says
  the bootloader is locked and the verified boot state is `Verified`
  (`root_of_trust`), since the app is written by the operating system,
  which on such a phone can name any; the app it names (`AttestationApplicationId`) has a
  package taken and is signed by one certificate or more, each among that
  app's (`android_app`); no certificate is on the status list
  (`revoked`); and the chain reaches a root, the dates of the key's own
  certificate set aside. It answers the key, the package and its version
  code, and the level. What the description says of the patch levels is
  not read. Google's sample chains are among the vectors. The
  TS package's `AndroidAttest` is built by `of` in place of `builder`.
- A phone launched before 2021 holds a key put into it in the factory,
  whose certificates end and cannot be replaced, and Google has verifiers
  trust one still ("Expired factory keys", on
  <https://developer.android.com/privacy-and-security/security-key-attestation>).
  Both `AndroidAttest` and `android-key` do so by default, and no wider: the
  chain reaches a root of the subject `SERIALNUMBER=f92009e853b6b045`, the
  certificate under it names a serial number in its subject, none carries
  the extension of Remote Key Provisioning, and a status list was handed
  over, which named none of it. Only an end is set aside.
- The answer says so, `factory_expired` of `AndroidAttest` and
  `certified_expired` of a record, for a caller that holds to the dates. The
  root's own certificate such phones send ended on 24 May 2026; a chain that
  ends in it is checked without it, as it is the root by its name and key.
- `KeyDescription::unverified` reads what an Android phone says of a key
  out of its chain by itself, for a server that never learns the challenge
  its app drew: the challenge, the levels it was attested and is kept at,
  its origin as the secure hardware and as the operating system say, whether
  any app may use it, whether the phone booted verified, and the packages
  and signers it was made for. It checks that no certificate above the
  key's own carries a description, and nothing else: no signature, root,
  date or status list, so it is a claim until the caller has checked those,
  as its documentation lists. Any fault is `key_description`. The TS
  package's is `unverifiedKeyDescription`.
- The kinds, in that order: `configuration`, `rp_id`, `app_id`,
  `android_apps`, `origins`,
  `top_origins`, `algorithms`, `formats`, `roots`, `status_list`,
  `lifetime`, `user`,
  `listed`, `random`, `record`, `app_key`, `response`, `ceremony`, `expired`,
  `not_allowed`,
  `user_handle`, `client_data`, `type`, `challenge`, `origin`,
  `cross_origin`, `top_origin`, `attestation_object`, `assertion`,
  `authenticator_data`, `rp_id_hash`, `user_present`, `user_verified`,
  `backup_state`, `backup_eligible`, `id`, `algorithm`, `public_key`,
  `unsupported_format`, `format_not_allowed`, `attestation_statement`,
  `certificate`, `attestation_certificate`, `aaguid`, `environment`,
  `attestation_algorithm`, `pub_area`, `attested_key`, `key_id`, `cert_info`,
  `nonce`, `key_description`, `software`, `security_level`,
  `root_of_trust`, `android_app`,
  `attestation_signature`,
  `revoked`, `chain`, `no_root`, `signature`, `counter`, `unverifiable`. With the `problem` feature an
  error explains itself. What each says is a message of the crate's catalog, and
  `said()` its id, the words of a key, a certificate, a chain or the verifier
  private in it.
