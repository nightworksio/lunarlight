# Lunarlight — specification, L1 crypto

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the keys, the
signatures, the sealed values and the forms they travel in of `crypto`
and its implementations; the other values are in [L1 values](l1.md) and
[L1 formats](l1-formats.md).

## L1 `lunarlight-crypto` (+ `lunarlight-crypto-rustcrypto`, `lunarlight-crypto-native`, `lunarlight-crypto-webcrypto`)

- The ports a signature is made and checked through and a value is sealed
  and opened through: `Signer`, `Verifier` and `Sealer`, each with a `Dyn…`
  twin. The library that signs is the host's choice, so it is an adapter,
  and the core signs and seals only through the ports and holds no
  arithmetic of a curve.
  SHA-1 and SHA-2, which have one answer and leave the host no choice, are
  computed here, as `Hash` (for `Parts`, a TPM's attestation, an OCI
  digest and an HTTP message's digest alike); `hash/` vectors. So is an
  HMAC over any of them, `hmac(&SharedKey, Hash, &[u8])`, with
  `hmac_holds` comparing a tag in time that says nothing of where it
  differs, synchronous and with no port, for a caller that seals a record
  where no runtime runs, and `hmac_under` the same under a key an HMAC
  derived, as AWS's signing key is; `Signer` and `Verifier` carry HMAC as well, and
  `crypto-rustcrypto` signs one with these; `hmac/` and `hmac-holds/`
  vectors, RFC 4231's and RFC 2202's. So is a
  password's hash, which has one answer too, bcrypt's Blowfish with it,
  behind the `password` feature, below.
  A key, a signature and a digest are written in base64url, standard
  base64 and hexadecimal as `lunarlight-encoding` writes them, each in its
  one spelling, and a caller names those functions from `encoding`, in
  Rust and in TypeScript; its vectors are `vectors/encoding/`'s. PHP's
  `Lunarlight\Crypto\Encoding` carries `base64`, `fromBase64`,
  `base64url`, `fromBase64url`, `hex`, `fromHex` and `isLowerHex` from
  those crates.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments, which an error of another crate says
  within its own.
- `Algorithm` names what signs, by the names JWS and HTTP message
  signatures give it and the numbers COSE gives it: HMAC over SHA-256,
  SHA-384 and SHA-512, RSASSA-PKCS1-v1_5 and RSASSA-PSS over each, ECDSA on
  P-256 and P-384 over SHA-256 or SHA-384, Ed25519, RSASSA-PKCS1-v1_5 over
  SHA-1 and ML-DSA-44, -65 and -87 (FIPS 204; COSE's `-48` to `-50` and
  key type AKP, RFC 9964). The last two are checked and
  never made (`Algorithm::signs`), and have no JWS name, so no token asks
  for them; the adapter checks SHA-1 only where a build turns on `sha1`. An
  ECDSA signature is `r` and `s` at the length of the curve;
  `Curve::signature_from_der` and `signature_to_der` convert at the edge of
  a format that writes DER. Ed25519 is checked strictly: a key or a point of
  small order, and a key, point or scalar that is not written canonically,
  is a signature that does not hold. An ML-DSA signature is checked with an
  empty context, as COSE and X.509 make one.
- `PublicKey::from_cose` reads the `COSE_Key` bytes start with, in CTAP2's
  canonical CBOR through `cbor`, and says how many bytes it took: EC2 on
  P-256 and P-384, OKP on Ed25519, RSA, and AKP for ML-DSA. Its `alg` is
  required and must fit the key, each coordinate is as long as its curve's,
  a compressed point is unsupported, and a key carrying a private part is
  refused. `der` is the reader of DER the keys and certificates travel in,
  public, one element at a time with tag numbers of more than one byte, in
  DER's one spelling of each, and its writers (`header`, `write`,
  `integer`) write that spelling and no other; `Tag::from_byte` makes a
  tag from the one byte it is written in, `vectors/crypto/der-tag/`.
  `pem` writes and reads the armour of RFC 7468 for anything public, a
  label held to the RFC's grammar; a block whose label names a private
  key is `private` in both directions, since a private key is held in a
  `Secret`: `PrivateKey` reads and writes one, and `armour_private`
  writes the `PRIVATE KEY` block of a PKCS#8 key of any algorithm from
  one `Secret` into another, `vectors/crypto/pem/private/`. The
  TypeScript twin reads the same keys and DER, `vectors/crypto/cose-key/`
  and `der/`, writes `der-write/` and `pem/` too, and answers
  `der-tag/`. The TypeScript adapter checks ML-DSA itself, with SHAKE of
  its own, since WebCrypto in a Worker checks none, so it answers
  `verify/ml-dsa-…` as the Rust adapter does on every runtime.
- `x509::Certificate::read` reads one X.509 certificate (RFC 5280) whole,
  within 16 KiB and 64 extensions or attributes of a name: version 1 or 3,
  a serial other than zero of at most 20 bytes, the signature algorithm the
  same bytes inside the signed part as outside it, the dates as `UTCTime`
  or `GeneralizedTime` in whole seconds of UTC, held as Unix seconds since
  `99991231235959Z` is past a `Timestamp`, a key `PublicKey` reads, and no
  extension twice; basic constraints, key usage and extended key usage are
  refused where they are written wrongly, a basic constraint's default
  written out among them. It reads leniently by default, as RFC 5280 asks
  of a reader: a negative serial (read as its magnitude and a sign) and
  ECDSA named with a `NULL` parameter, both of which real authenticators
  write, are taken; `Certificate::read_as` with `Reading::Strict` refuses
  them as `negative_serial` and `null_parameters`. `x509::Check` checks a chain,
  the key's own certificate first, at most ten, to roots the caller gives,
  at a moment the caller gives, and names the first rule it breaks, in one
  order: `empty`, `too_long`, `critical_extension` (policy and any-policy
  constraints are not held to, so one marked critical is
  refused), `out_of_date` (the key's own certificate may be set aside, and
  by `ignoring_expiry` every end, and no start),
  `unlinked`, `not_an_authority`, `path_too_long`, `unaccepted_algorithm`,
  `unsupported_algorithm` (the verifier handed over does not check it, and
  nothing else is said of the chain), `unsigned`, `no_root`, `root_out_of_date` (the root that signed it is
  held to its dates unless `ignoring_the_roots_dates` sets them aside),
  and last those of the names, `unreadable_constraints`,
  `uncompared_name` and `outside_constraints`. RSA over SHA-1 is accepted only where the caller
  says so; a certificate signed under RSASSA-PSS is read and signs nothing
  a chain is checked with, as no authenticator or root checked here signs
  under it, and it is checked once one does; and a root alone, or another
  issue of it, vouches for no key. A root is held to the length of path it
  allows too (`path_too_long`, after its dates), as RFC 5937 has a reader
  apply an anchor's constraints, counting no certificate issued under its
  own name. A JWS
  carrying `x5c` is checked by its
  first certificate once the chain holds (`Compact::verify_chained`).
  One signed by a key of a set is checked by the key it names, an RSA key
  from the bits the caller takes (`Compact::verify_among`), and a time it
  claims is read by its value (`claimed_instant`).
- `Certificate::alternative_names` reads the names a certificate is made
  out to beside its subject, each an `AlternativeName` of its kind:
  `email`, `dns`, `uri`, `address`, `directory`, `registered`, `other`,
  `x400` or `edi_party`. One not written as its kind is, a NUL in a host's
  name among them, refuses them all as `unreadable_name`; at most 1024 are
  read. The certificate itself is read whatever they are, so a party that
  pins one needs none of them; `x509/names/` vectors.
- A chain is held to the `NameConstraints` (RFC 5280, section 4.2.1.10) of
  every authority in it and of its root, marked critical or not. Each asks
  the certificates below it, the key's own first, for their subject, the
  mail addresses in that and their alternative names; one issued under its
  own name is passed over unless it is the key's own. A name has to be
  within a permitted subtree of its kind, where there is one, and within no
  excluded one. A mailbox beyond ASCII, an `otherName` of RFC 9598, is held
  to the subtrees of mailboxes by its host.
- What cannot be compared is refused and never let through: a kind of name
  that is not compared here (`other`, `x400`, `edi_party`, `registered`),
  a host's name that is none, a mailbox in quotes, a URI with no host or
  with two readings of one. A wildcard is excluded where a host it stands
  for is. A common name is no host's name (RFC 9525), so a constraint in
  DNS does not hold it. Where several roots signed the last certificate,
  one whose constraints are met is enough.
- `x509::RevocationList` reads a certificate revocation list (RFC 5280,
  section 5) whole, within 1 MiB, or refuses it as `unreadable_list`: the
  name of the authority that wrote it, when it was written and when the
  next one comes, which it must say, and the serial number of each
  certificate it takes back, whatever the reason. `x509/list/` vectors.
- `Check::against` holds each certificate of a chain but the root to its
  issuer's list, once the rest holds: `revoked` where a list names it, and
  `revocation_unknown` where none answers for it. A list answers where its
  issuer signed it, may sign lists, and wrote it for this moment; one that
  marks anything critical answers for nothing, nor does one of changes, of a
  part of the certificates or of another authority's, marked or not.
- `Certificate::revocation_points` names the URIs a certificate's issuer
  publishes its whole list at, for the caller to fetch; one point it cannot
  read names none, so the chain is refused. `x509/points/` vectors.
- `x509::SelfSigned` makes a certificate signed by its own key, through
  `Signer`, for the DNS names and the addresses a server is reached by,
  for a party that pins it by the SHA-256 of its DER rather than trusting
  a root. Every implementation writes the same bytes for the same key,
  names and dates: version 3; a serial from the SHA-256 of what it says;
  the common name given, or the first name in DNS that fits in 64
  characters, or an empty subject with the names marked critical; dates
  from the Unix epoch to `99991231235959Z` by default, since nothing
  renews a pinned certificate; and the extensions in one order: no
  authority, the key usage its key needs, the purposes asked (a server's
  by default), the names, and the key's identifier, the first 20 bytes of
  the SHA-256 of its bits (RFC 7093). It signs under RSASSA-PKCS1-v1_5,
  ECDSA or Ed25519, as the key fits, and refuses as `no_name`, `name`,
  `common_name`, `dates` or `algorithm`; `x509/make/` vectors.
- `x509::SelfSignedAuthority` makes an authority of the caller's own, signed
  by its own key, its subject its common name alone. `permitting` names the
  hosts it may vouch for, each with what is below it, and the networks
  (`x509::Network`, an address and its first bits, or one address), in
  critical name constraints, and `of_any_name` is asked for where it may
  vouch for anything. It allows no authority below it unless
  `with_path_length` says so, in critical basic constraints, and its key
  signs certificates and revocation lists alone.
- Each kind it is given none of is excluded whole, as RFC 5280 constrains
  each by itself and the CA/Browser Forum's Baseline Requirements have it
  written (section 7.1.2.5.2): every host by the empty name, IPv4 by
  `0.0.0.0/0` and IPv6 by `::/0`. Mailboxes and URIs stay open: no TLS client
  takes either for the host it connects to, and RFC 5280 gives neither a
  base that means every one.
- `for_purposes` names an extended key usage, which it has none of by
  itself. RFC 5280 gives the usage no meaning in an authority's certificate,
  and the Baseline Requirements forbid it in a root's own (section
  7.1.2.1.2) while they ask it of an authority below one.
- What holds a chain to such an authority as its root: `x509::Check` and
  OpenSSL to its hosts, its networks and its path length, and OpenSSL to its
  purposes; `rustls-webpki` to its hosts and its networks alone; and Java's
  PKIX validator to none of them.
- It refuses as `common_name`, `network`, `name`, `unreadable_constraints`
  (neither a host nor a network, or more than are read), `dates` or
  `algorithm`. `x509/authority/` vectors, and `x509/chain/own-authority-*`,
  each of which `openssl verify` answers the same, but that it asks the
  first of two issues of a root alone; webpki is asked them too.
- `x509::Authority` is an authority the caller holds, its certificate and
  its key, and `issue` the certificate a `SelfSigned` asks for, for the key
  of another. The bytes are those a certificate signed by its own key has,
  but for the issuer, the signature and one extension after the others, the
  authority key identifier: the authority's own, as its certificate writes
  it, or else the one derived from its key.
- It refuses before anything is signed: `not_an_authority`,
  `unreadable_constraints`, `unpaired` where the key is not its
  certificate's, and `outside_constraints` for a name a check of the chain
  would refuse by the authority's own constraints. What the authorities
  above it constrain, and its dates, are the check's to ask; `x509/issue/`
  vectors.
- `Parts` takes one SHA-256 of a named domain tag and a list of parts, the
  tag framed first as a part is and each part written after its length: as
  a netstring (`<length in decimal>:<bytes>,`), or as eight bytes little-
  or big-endian. The caller names the framing, because a digest that is
  kept cannot change, so every framing a kept digest was taken with is
  one. `Parts::untagged` frames the parts under no tag, only to keep
  digests taken before a tag was named; a new use names a tag.
  `Digest::of` is the SHA-256 of bytes as they are. A `Digest` is written
  as 64 lower-case hex digits or the first 32. A crate that writes the
  hex SHA-256 of a body or a file takes it from here.
- `bucket` and `rollout` read a digest of the experiment's or rollout's
  name and the subject, framed big-endian under `lunarlight-crypto/bucket/1`
  and `lunarlight-crypto/rollout/1`, as the first of its eight 32-bit words
  below the largest multiple of the count within 2^32, by its remainder,
  and the words of the digest's own SHA-256 where all eight are past it,
  so no bucket is favoured. A rollout takes whole percents: a subject is
  in where its place among 100 is below the share, so raising the share
  only adds subjects, and 100 and above is everyone. Vectors under
  `vectors/crypto/parts/`, `digest/`, `bucket/` and `rollout/`, which the
  crate and both packages answer.
- Keys are read from every form they are handed out in, and checked before
  any library is asked to use them. A `PublicKey` is read from a
  `SubjectPublicKeyInfo`, PKCS#1, PEM or a JWK and written back as each,
  with the text its JWK thumbprint hashes. A `PrivateKey` is read from
  PKCS#8, PKCS#1, SEC1, PEM or a JWK and held as PKCS#8 in a `Secret`. A
  `SharedKey` is what an HMAC is keyed with and a value is sealed under.
  A key that cannot be read is a `KeyError`, by the secret's name and
  never by what the key holds, and is a `CryptoError` too, `unread`, which
  says what the key error says, so that one `?` reads a key and signs
  with it. A key of a kind an implementation gives no public half of,
  one it was built without or its host's library does not read, is
  `unsupported_key`, which names the kind, told apart from `refused`, a
  key of a kind it takes that it will not use.
  `Key` owns a shared or a private key, read once from a secret's text by
  the algorithm it signs under (`Key::read`): an HMAC's key is the bytes
  of the text, any other a private key's one PEM block, and a private key
  of a kind the algorithm does not take is `wrong_key` where it signs.
  `PublicKey::raw` reads a public key from the form a peer hands it over
  in beside its kind: Ed25519's 32 bytes, an EC point with both of its
  coordinates, RSA's PKCS#1 and ML-DSA's encoding; a shared secret is no
  public key, `unsupported`. In TypeScript too (`CryptoError.unread`,
  `Key.read`, `PublicKey.raw`, and the kind an `unsupported_key` names as
  `keyKind`). Vectors under `vectors/crypto/key/raw/` and `key/read/`,
  which the crate and the package answer.
  A private key is also read from RFC 5915's `EC PRIVATE KEY`, where it
  names its curve. `PrivateKey::carried` is the public key a private key
  carries beside its private value, as it is written and not held to it:
  an RSA key's modulus and exponent, and an EC or Ed25519 key's public
  key where it has one (Rust's alone, for an implementation whose host
  keeps the private key).
  `Jwk` and `JwkSet` are the keys of RFC 7517. A `JwkSet` skips a member
  it cannot use (RFC 7517 §5), and a `kid` naming one is `unusable_key`. A
  key or a set in which an object names a member twice, however deep, is no
  JSON of one: of the two values one reader keeps the first and another the
  last.
  A set is written as an issuer publishes it: `Jwk::public_of`,
  `with_id`, `with_algorithm` and `with_usage` make a key to publish,
  `Jwk::to_public_json` writes its public members with its `kid`, `alg`
  and `use` in the order of their names, and `JwkSet::of`, `with` and
  `to_json` write the set, leaving out every private member, shared keys
  and ML-DSA keys. The package's `Jwk.publicOf`, `withId`,
  `withAlgorithm`, `withUsage`, `toPublicJson`, `JwkSet.of`, `with` and
  `toJson` are their twins, `vectors/crypto/jwk-write/`.
- `jws` reads a JSON Web Signature in its compact form within 16 KiB,
  takes its `alg` only where the caller accepts it, refuses a header that
  marks anything `crit` as `critical`, a refusal of its own, takes the
  key its `kid` names in a `JwkSet` (or the only one) that fits the
  algorithm, and checks a signature of at most 1024 bytes through
  `Verifier`; it writes the signing input and the token and signs
  through `Signer`. `Compact::unverified_claims` reads what a signed
  token says of itself, its payload as a JSON object, without checking
  its signature, for a party that only hands the token on. A header or a
  payload in which an object names a member twice, however deep, is `malformed`.
- A JWT a caller signs has its header written by `jwt_header`, or by
  `typed_jwt_header` under a type of its own (RFC 8725, section 3.11), and
  its `Claims` in the order they are added, with no space, so the bytes
  signed are the caller's and the same in every language. The package's
  `jwtHeader` and the extension's `Jws::jwtHeader()` take the type last.
  Vectors under `vectors/crypto/jws/`, `jwt/` and `jwk-set/`.
- `PublicKey::takes` says whether a signature is made or checked with a
  key at all: an RSA key is taken where its modulus is odd and of 2048 to
  8192 bits, and its exponent odd, above 1 and at most 2^33 − 1, and a key
  of another kind always. A key that is read is not therefore one to check
  with: an even modulus is no RSA key, an exponent of 1 makes everything
  its own signature, and a short key is forged. So a caller asks before
  there is a signature, and tells such a key from a signature that does
  not hold. `takes_from` sets another floor, for a caller that has promised
  to take what another verifier takes.
- Every reader is bounded: 32 KiB of DER, twice that of PEM or JWK text,
  and an RSA modulus of at most 2048 bytes. The DER reader never recurses
  and never reads past the bytes it was handed.
- `password` reads, writes, makes and checks a password's hash in the
  forms other programs keep it in: Argon2id (RFC 9106) in the PHC string
  format, `$argon2id$v=19$m=…,t=…,p=…$<salt>$<hash>`; bcrypt in its
  modular crypt form, `$2b$`, with `$2a$` and `$2y$` read and written back
  as they were and `$2x$` refused; and PBKDF2-HMAC-SHA512 in Qt's
  `@ByteArray(<salt>:<hash>)`, read at the iterations the caller gives
  `read_within`, `QT_ITERATIONS` (100,000) where it gives none. A
  `PasswordHash` is read only in the spelling its writers write, held to
  its `Limits` (Argon2id of 256 MiB, 32 passes and 16 lanes, bcrypt of
  cost 16 by default) before
  anything is computed, and written back byte for byte; it shows how it
  was made and never its bytes, and its written form is a `Secret`.
  Reading and writing need nothing more; `make`, `salted` and `verifies`
  are behind the `password` feature, with `argon2`, `blowfish` and
  `pbkdf2`, since a password's hash has one answer for its salt and its
  cost, as a digest has. The defaults are OWASP's Argon2id (19 MiB, two
  passes, one lane), bcrypt at cost 10 and Qt's 100,000 iterations, and a
  salt is 16 bytes drawn from `Random`. A hash that is made is held to a
  floor of cost, `FLOOR_ARGON2_WORK` (35,840 KiB times passes, OWASP's
  lowest setting of 7 MiB and five passes), `FLOOR_BCRYPT_COST` (10) and
  `FLOOR_QT_ITERATIONS` (10,000), and one below it is refused as
  `below_floor` unless the caller makes it with `Hashing::below_floor`,
  for a test or to match a system that checks cheaper hashes; a hash
  that is read is not held to it, and `Hashing::meets_floor` tells a
  caller whose user's password checked to make the hash again. bcrypt
  makes no hash of a password past 72 bytes or holding a NUL, rather than of a part of it, and checks
  one on its first 72 bytes as every implementation does; a check compares
  in constant time. `FEWEST_PASSWORD_CHARS`, the eight characters NIST's
  SP 800-63B asks of a password a person chooses, and
  `MOST_PASSWORD_BYTES`, 1024, are the bounds a program that takes a
  password holds it to where it sets no other; no hash is held to them.
  The TypeScript package's `password` is its twin, with
  PBKDF2 from WebCrypto and Argon2id and bcrypt in its own code; where the
  host's WebCrypto refuses a Qt hash's count of iterations, as Cloudflare
  Workers does above a cap of its own, the hash is refused as
  `too_costly`, with the host's error as its cause. Vectors
  under `vectors/crypto/password/make/` and `check/`, every hash made by
  PHP's `crypt` and `password_hash`, OpenSSL's and libsodium's Argon2id,
  or Python's `hashlib`.
- One sealed form, which every adapter writes and opens: AES-256-GCM or
  ChaCha20-Poly1305 (RFC 8439), the `Cipher` a `Sealing` names
  (`with_cipher`, AES-256-GCM where it names none), under the key
  HKDF-SHA256 derives from the shared key with a salt of 16 random bytes
  drawn for the value and `Sealing::info` as its info: the purpose for
  AES-256-GCM, and the purpose, a zero byte and `ChaCha20-Poly1305` for
  ChaCha20-Poly1305, so that one key never seals under two algorithms;
  with the data the value is bound to as the associated data. The sealed
  value is the 16-byte salt, the 12-byte nonce, the ciphertext and the
  16-byte tag, in that order, with either cipher; the salt and the nonce
  are drawn in one.
- So each value has a key of its own. NIST SP 800-38D's 2^32 values under
  one key with random nonces is never neared: two of `n` values share a
  key and a nonce with a chance below `n² / 2^225`. A value sealed for one
  purpose does not open as another's, and one sealed with one cipher does
  not open with the other. Vectors under `vectors/crypto/seal/` and
  `open/`, made by Node's OpenSSL, its HKDF-SHA256, AES-256-GCM and
  ChaCha20-Poly1305.
- The earlier form has no salt: the nonce, the ciphertext and the tag, under
  the key derived with none for the same info, bound to the same data.
  `Sealer::open_earlier` reads it, with either cipher, for an application
  whose store holds values in it. Nothing writes it, and `open` is never
  asked for it in its place: what does not open is `unsealed` either way,
  with no word of why. The caller seals what it read anew with `seal` at its
  next write. A build that reads the earlier form alone does not open that,
  so going back to one costs what was written since.
- Taking it lets in nobody who was kept out: a value that opens in it was
  sealed by a holder of the key, for that purpose and data. Every value of a
  purpose is under one key in it, though, which SP 800-38D holds to 2^32
  random nonces, so it is let go of once no value is left in it. HMAC fills
  a short key with zeros, so `open` takes such a value behind a salt of 16
  zero bytes. Vectors under `vectors/crypto/open-earlier/`, and
  `open/with-no-salt` and `open/with-chacha20-poly1305-and-no-salt`, which
  do not open.
- `SealingKey` is a 32-byte key of the caller's that values are sealed under
  through `Sealer`, with associated data, and `invalid` at any other length.
  What it seals is a version, one byte, `1`, and then the sealed form above
  with AES-256-GCM for the purpose `lunarlight/sealing-key/1`, which names
  the version, so that a byte changed to another version's opens as neither.
  The salt and the nonce are drawn by the sealer, and no caller hands one
  over.
- One sealing key may seal 2^64 values, as each has a key of its own; GCM's
  2^32 under one key is not its bound. TypeScript's `sealUnder` and
  `openUnder` and PHP's `SealingKey` answer the same vectors,
  `vectors/crypto/seal-under/` and `open-under/`, made by Node's OpenSSL.
- `BoxSealer`, with its `Dyn…` twin, seals a value for whoever holds a
  private key, in libsodium's sealed-box format (`crypto_box_seal`), so
  libsodium opens what any adapter seals and each adapter opens what
  libsodium seals. Its keys are X25519 halves, `BoxPublicKey` and
  `BoxPrivateKey`. A box is bound to no purpose and no other data, and
  proves nothing of who sealed it.
- `KeyAgreement`, with its `Dyn…` twin, agrees a shared secret by ECDH on
  P-256 between an `AgreementPrivateKey`, which redacts, and an
  `AgreementPublicKey`; a point off the curve and a scalar out of range
  are refused. `PushSealer`, with its `Dyn…` twin, seals and opens the
  records of RFC 8188's `aes128gcm` coding and RFC 8291's push messages to
  a `Subscription` under its `AuthSecret`, which redacts; `Coded` reads a
  coded body's header and cuts its records, `Coding::framed` writes the
  header and each record's plain text with its delimiter and padding,
  `record_nonce` gives each record's nonce and `record_text` what an
  opened record holds, so every implementation frames a body alike and
  seals each record itself. The message key
  is drawn from `Random` 32 bytes at a time, at most four draws, and then
  the salt; a message too long for one record is refused before anything
  is drawn. A coding whose record size is below 18 or whose key id is
  past 255 bytes is `uncodable`, asked before anything is drawn, and the
  bounds of the coding are constants of the `crypto` package in every
  language. The port's documentation writes out every byte, as `Sealer`'s
  does, and the adapter carries them out. testkit's crypto suites hold
  every implementation of the six ports to what each promises, and
  `FakeCrypto` passes them as the adapter does.
- `crypto-rustcrypto` carries the ports out in pure Rust, with the
  RustCrypto libraries. It is an adapter so that those libraries, all but
  `sha1`, `sha2` and `hmac`, which `crypto` computes its hashes and its
  HMACs with, and `argon2`, `blowfish` and `pbkdf2`, which it hashes a
  password with, stay out of what a core
  crate of the layer may name; it needs no runtime and no C
  compiler, and builds for both wasm32 targets. Each family of algorithms
  (`rsa`, `ecdsa`, `ed25519`, `seal`, `sealed-box`, `ecdh`, `push`,
  `pkcs12`) is a feature, and HMAC, which `crypto` computes, is always
  there. `chacha20-poly1305`, which `seal` turns on, seals and
  opens with that cipher alone and leaves AES out, for a build that has
  AES-256-GCM from its host.
  Beside the ports, `RustCrypto::bundled` writes a certificate and its key
  as one PKCS#12 file that OpenSSL, .NET, the JVM and Windows read:
  each bag under PBES2 with PBKDF2-HMAC-SHA256 and AES-256-CBC, both
  carrying the certificate's SHA-256 as their `localKeyId` (OpenSSL
  writes the SHA-1; a reader only compares the two), and the whole held
  to an HMAC-SHA256 under RFC 7292's derivation of a key, its count left
  out at one iteration as `macData` takes one by default. The password may be empty, each
  key takes 10,000 iterations unless 10,000 to 100,000 are asked, or from
  1 where `Bundling::below_floor` asks for fewer than that floor (a
  `below_floor` refusal otherwise), and the salts
  and IVs are drawn from the implementation's `Random`; `pkcs12/`
  vectors, answered by the TypeScript adapter package byte for byte.
  `RustCrypto::drawn` draws a private key from the same `Random`, so a
  self-signed certificate needs no key from outside: an Ed25519 key from
  32 bytes, its seed, and a key on P-256 or P-384 from the curve's length
  of bytes, read big-endian and drawn again where they are zero or not
  below the curve's order, at most `MOST_SCALAR_DRAWS` (4) times, each
  written as PKCS#8 as OpenSSL writes one; any other kind is refused as
  `unsupported` before anything is drawn. Bytes a test chose make the
  same key in every language; `drawn/` vectors, answered by the
  TypeScript adapter package byte for byte. `RustCrypto::drawn_rsa` draws
  an RSA key by its size, one of `RSA_DRAWN_BITS` (2048, 3072, 4096 and
  8192, AWS-LC's four), with the exponent 65537, as PKCS#8 in a `Secret`;
  any other size is `unsupported_bits` before anything is drawn. Its
  primes are searched for with the `rsa` crate, from the same `Random`, so
  the key is the same as another library's in its shape alone, and the
  `drawn/` vectors of an RSA key hold it to that: its size, its exponent,
  its PKCS#8 and PEM read back as itself, and a signature its public half
  checks. A signature made with the `rsa` crate carries RUSTSEC-2023-0071
  (Marvin), which its 0.10 answers with arithmetic of constant time;
  AWS-LC's and ring's RSA have stood against it longer, so a native
  process signs and draws RSA with `crypto-native`, and this is the RSA
  of a wasm32 target.
- `RustCrypto::unbundled` reads the key and the certificates of a PKCS#12
  bundle anybody wrote (RFC 7292), as an `Unbundling` says, the key's own
  certificate first. Its MAC, HMAC over a SHA-2 hash, is compared in
  constant time before anything in it is decrypted, and a bundle without
  one is refused as `unauthenticated`. The password and the key are shown
  by no message; `pkcs12-read/` vectors.
- A bundle is read in DER, from at most 256 KiB, 64 bags nested 4 deep, and
  1,000,000 iterations in all unless the caller names another bound. Each
  derivation counts its own: the MAC's key, a key of PBES2, and the key and
  the IV of an older scheme.
- An old algorithm is read only where the caller allows it by its name, and
  is refused as `old_algorithm` otherwise: `sha1` in a MAC or in PBKDF2,
  `triple_des`, and `rc2` of 40 or 128 bits. RC4, triple DES under two
  keys and PBMAC1 are `unsupported`, as is a bag that is no key and no
  X.509 certificate: nothing in a bundle is passed over in silence.
- `crypto-native` carries out `Signer`, `Verifier` and `Sealer` with ring
  (`Ring`) or aws-lc-rs (`AwsLc`), each behind a feature of its name, for a
  process that has one of them beneath its TLS already or is held to a
  validated module. Both build C of their own: AWS-LC's for no wasm32
  target, so it is an adapter and no core crate, and ring's for
  `wasm32-wasip1` and `wasm32-wasip2` too, so `Ring` signs in a WASI
  component as in a native process. `Ring`, `AwsLc` and `RustCrypto` are
  each a `Random` as well, whose every draw is the source it is made with.
  What neither library carries out, ECDSA over the other curve's hash and
  ML-DSA, it hands to `crypto-rustcrypto`; it checks Ed25519 as strictly as
  that does, refusing a point of small order or not written canonically
  before the library is asked. A signature that draws, ECDSA's and PSS's,
  draws from the library's own source, and ring signs with an RSA key of
  at most 4096 bits. `BoxSealer`, `KeyAgreement` and `PushSealer` are
  `crypto-rustcrypto`'s alone. `drawn` draws a key on a curve or of
  Ed25519 as `crypto-rustcrypto` does, the key being the bytes drawn, and
  `AwsLc::drawn_rsa` an RSA key of one of `RSA_DRAWN_BITS` with AWS-LC,
  from the system's source, which it takes none in place of; ring draws
  no RSA key. It passes the suites and answers every case of `sign/`,
  `verify/`, `seal/`, `open/`, `open-earlier/` and `drawn/` with each library, an RSA key
  by its size with AWS-LC alone.
- `crypto-webcrypto` carries out `Signer`, `Verifier`, `Sealer`,
  `KeyAgreement` and `PushSealer` with the host's WebCrypto, on
  `wasm32-unknown-unknown` beside a JavaScript host such as a Worker, and is
  empty anywhere else. It signs with HMAC, RSA PKCS#1 v1.5 and PSS, ECDSA
  on P-256 and P-384 and, where the host has it, Ed25519, checked as
  strictly as `crypto-rustcrypto` checks it, a scalar `S` not below the
  group's order included; seals with AES-256-GCM; and
  agrees, seals push messages and codes bodies on P-256 with WebCrypto's
  ECDH, HKDF and AES-128-GCM, a private scalar held to the curve before
  WebCrypto is asked. A private key is imported so that no script can
  export it, and one that carries its public key (`PrivateKey::carried`)
  signs only what that key checks; the public half of a key that carries
  none is read from the JWK WebCrypto exports it as, whose private members
  are JavaScript strings nothing zeroes. What WebCrypto has no algorithm
  for, ChaCha20-Poly1305 and ML-DSA's checks, it hands to
  `crypto-rustcrypto` (its `chacha20-poly1305`, `ml-dsa` and `ecdh`
  features, the last for the public point of a P-256 scalar, which
  WebCrypto gives out only in such a JWK); RSA over SHA-1 is
  checked behind its `sha1` feature; `BoxSealer` is not carried out, so
  asking it to fails the build; and a host without an algorithm, or
  without WebCrypto, answers `unsupported`, or `unsealable` for a seal.
  Each future is wrapped as `Send`, as the Workers adapters wrap theirs.
  It passes the suites and answers every case of `sign/`, `verify/`,
  `seal/`, `open/`, `open-earlier/`, `agree/`, `agreement-public/`, `push-seal/`,
  `push-open/`, `coded-seal/` and `coded-open/` inside workerd.
- The TypeScript `crypto` package asks WebCrypto for PBKDF2 alone, for a
  Qt password's hash; the rest is its own code: keys read from a JWK, a
  `SubjectPublicKeyInfo`, PKCS#1, PKCS#8, SEC1 and PEM, within the
  crate's bounds; the algorithms under Rust's names, with their JWS and
  HTTP Message Signatures names; base64url; an ECDSA signature turned
  between DER and the fixed length; `takes`; and `Parts`, `Digest`,
  `bucket` and `rollout`, whose SHA-256 is the `shared` package's; and a
  password's hash read, written, made and checked (`password`). Every
  signature, Ed25519's as strictly as the Rust adapter checks it, is made
  and checked in the `crypto-rustcrypto` package, the one place that asks
  WebCrypto for a key's work, and keys are agreed, push messages sealed
  and values sealed at rest there too (`seal`, `open` and `openEarlier`, with
  ChaCha20-Poly1305 written in the package, since WebCrypto has none). The
  sealed box is Rust's alone.
  The packages answer `vectors/crypto/algorithm/`, `key/`, `ecdsa/`,
  `jws/`, `jwk-set/`, `jwk-write/`, `base64/`, `hex/`, `vapid/key/`,
  `vapid/subject/`, `parts/`, `digest/`, `bucket/`, `rollout/` and
  `password/`, with `x509/read/` and `x509/names/`, and the
  TypeScript adapter package every case of `sign/`, `verify/`, `seal/`,
  `open/`, `open-earlier/`, `seal-under/`, `open-under/`, `agree/`, `agreement-public/`, `push-seal/`, `push-open/`,
  `coded-seal/`, `coded-open/`, `x509/chain/`, `x509/make/`,
  `x509/issue/`, `x509/authority/`, `pkcs12/`, `pkcs12-read/`, `drawn/`,
  `hmac/` and `hmac-holds/`, the HMAC under a `SharedKey` (`hmac` and
  `hmacHolds`) asked of WebCrypto as every other signature is, so it
  answers with a promise where the crate's is computed at once, and an
  RSA key drawn by WebCrypto (`drawnRsa`), held to its shape. Triple DES
  and RC2, which WebCrypto does not carry, are decrypted in the package
  for a bundle whose caller allows them.
- A package that signs or checks with a key reads that key with the
  `crypto` twin of its language, so a key is refused for the same reason
  in every language. A private key's bytes leave it only through a method
  whose name starts with `expose` (`exposePkcs8`, and `Ed25519Pkcs8`'s
  `exposeSeed`). An implementation that imports an Ed25519 key's seed
  alone reads it with `Ed25519Pkcs8`, in every language, and refuses a
  key whose carried public key is not the seed's own.
- The extension's `Lunarlight\Crypto\…` carries `crypto` over its crate
  and answers `vectors/crypto/hash/`, `hmac/`, `hmac-holds/`, `digest/`,
  `parts/`, `bucket/`, `rollout/`, `base64/` and `hex/`: a `Hash` whose
  cases answer their length and their digest (`Hash::Sha256->digest()`),
  `Parts` and the `Digest` they give, `Bucket::of()` and
  `Bucket::rollout()`, `Encoding`'s base64, base64url and hex in their one
  spelling, and a `SharedKey` whose `hmac()` and `hmacHolds()` are the
  crate's. A key is shown redacted in a dump, has no string, cannot be
  serialised and is a `SensitiveParameter` wherever it is handed over, and
  its bytes leave it only through `exposeBytes()`. A key that cannot be
  read is a `KeyError`, which implements `Problem\Explain` where the build
  carries `problem`.
- It answers `seal/`, `open/`, `open-earlier/`, `seal-under/`, `open-under/`, `box-seal/`, `box-open/`, `box-public/`,
  `agree/`, `agreement-public/`, `push-seal/`, `push-open/`,
  `coded-seal/`, `coded-open/` and `coded-read/` too. A `SharedKey` seals
  and opens as a `Sealing` with its `Cipher` says, through
  `lunarlight-crypto-native` with aws-lc, and codes a body in RFC 8188's
  `aes128gcm` as a `Coding` says, read back by `Coded::read()`; a
  `BoxPublicKey` seals what its `BoxPrivateKey` opens; an
  `AgreementPrivateKey` agrees a secret with an `AgreementPublicKey` and
  opens what a `Subscription` of its public half and an `AuthSecret`
  seals. Those four are `lunarlight-crypto-rustcrypto`'s, as
  crypto-native hands them on. What is drawn is drawn from the
  `Random\Randomizer` the caller hands over, one draw for each the crate
  makes, or from `random_bytes()`; what is opened is a `Secret`. Each
  private key and auth secret is held as `SharedKey` is, and what cannot be
  done is a `CryptoError` of its `Failure`, which holds what the randomizer
  threw as the throwable before it.
- It answers `algorithm/`, `key/`, `sign/`, `verify/`, `ecdsa/` and
  `drawn/` too. An `Algorithm`, a `KeyKind` and a `Curve` are enums whose
  cases answer what the crate answers of them; a `PublicKey` is read and
  written in every form the crate has, and a `PrivateKey` is held as
  PKCS#8 in a secret, its bytes only through `exposePkcs8()` and
  `exposePem()`; a `Jwk` holds one key, and `Key::read()` the key a
  secret's text holds for an algorithm. `Signer::sign()` and
  `Verifier::verify()` make and check a signature through
  `lunarlight-crypto-native` with aws-lc, RSA over SHA-1 checked and
  never made, and a key on a curve or of Ed25519 is drawn from the
  `Random\Randomizer` handed over byte for byte as every language draws
  it, an RSA key of 2048 to 8192 bits by aws-lc. Why no key was drawn is
  a `DrawError` of its `DrawReason`.
- It answers `der/`, `der-tag/`, `der-write/` and `pem/` too. A `Tag` of
  its `TagClass` is made of its parts or its byte, a `DerReader` hands
  out each `DerElement` in DER's one spelling and takes nothing it does
  not find, and `Der` reads an element whole and writes one, as the crate
  does. `Pem` armours and reads a block of anything public, and
  `Pem::armourPrivate()` writes a PKCS#8 key's block from one `Secret`
  into another; a block that is not read or written is a `PemError` of
  its `PemReason`.
- It answers `jwk-set/` and `jwk-write/` too. A `Jwk` is made of a
  `PublicKey` by `Jwk::publicOf()`, said anew by `withId()`,
  `withAlgorithm()` and `withUsage()`, and written by `toPublicJson()` as
  a set publishes it, a private key as its public half alone. A `JwkSet`
  is read within its `Limits`, passing over what it does not read, or
  made of keys, and written by `toJson()`; it may hold private keys, so a
  dump shows how many it holds alone.
- It answers `jws/` and `jwt/` too. `Compact::read()` reads a token
  within its bound, and its `algorithm()`, `key()` and `verify()` ask
  what the crate asks, in its order, the signature checked with aws-lc;
  a token refused is a `JwsError` of its `JwsReason`. `Jws` writes what a
  token signs, a token and a JWT's header, and signs one into a `Secret`;
  `Claims` are written in the order they are added. A token and claims
  are held as secrets: a dump shows what names them alone.
- It answers `claims/` too: `Compact::unverifiedClaims()` reads the
  claims a token makes of itself, unchecked, as `json_decode` reads them,
  in their order, and refuses a token with no signature, or a payload that
  is no JSON object or names a member twice, as `JwsReason::Malformed`.
- It answers `cose-key/` too: `PublicKey::fromCose()` reads the
  `COSE_Key` some bytes start with, within the crate's bounds, as a
  `CoseKey` of the key, the algorithm its `alg` names and the bytes it
  took.
- It answers `x509/` and `x5c/` too. `Certificate::read()` reads a
  certificate leniently or strictly, as its `Reading` says, into its
  `Name`s, their `Attribute`s, its `Extension`s and its
  `BasicConstraints`; a `Check` holds a chain to the roots the caller
  gives, at a moment, under the algorithms it accepts, the key's own dates
  set aside where it says so, and refuses it with a `ChainError` of the
  first `ChainReason` it breaks, its signatures checked with aws-lc, which
  hands ML-DSA on to `lunarlight-crypto-rustcrypto`. `SelfSigned` makes a
  certificate out to `Named` hosts (held to `idna`'s `host::check`, a
  wildcard first label taken) and addresses for its `Purpose`s, signed
  by its own `PrivateKey`, a `SensitiveParameter`. A certificate that is
  not read is an `X509Error`, and one that is not made a `MadeError`, or
  the `X509Error` or `CryptoError` the crate names. `Compact::
  certificates()` reads a token's `x5c`, and `Compact::verifyChained()`
  checks its chain and then its signature, a chain's refusal a `JwsError`
  of `JwsReason::Chain` whose `kind()` and `chain()` are the chain's.
- `Certificate::alternativeNames()` answers an `AlternativeName` for each
  name, by its `NameKind`, and `nameConstraints()` the `NameConstraints` of
  an authority, whose `permits()` holds one certificate to them.
  `Authority::of()` takes an authority's certificate and `PrivateKey`, and
  `issue()` signs what a `SelfSigned` asks for a `PublicKey`; a dump of it
  shows the key's redaction.
- It answers `vapid/` too. A `VapidKey` is made of a `PrivateKey` on
  P-256 that carries its point, or of a pair in base64url as a Web Push
  library writes it, and is held as a private key is: a dump shows its
  application server key and its private half's redaction. `Subject::of()`
  and `VapidClaims::of()` refuse what the crate refuses, with a
  `VapidError` of its `VapidReason`; `Vapid::token()` signs a token with
  aws-lc into a `Secret`, and `Vapid::authorization()` writes the header
  that carries it as a `SecretText`.
- It answers `password/` too. `Hashing::argon2id()`, `bcrypt()` and
  `qtPbkdf2Sha512()` make a way of hashing from the crate's parameters,
  held to the floor: `PasswordHash::make()` and `salted()` refuse one
  below it with a `PasswordError` of `below_floor`, unless it is made
  through `belowFloor()`. `PasswordHash::read()` reads any of the three
  forms within `PasswordLimits`; a hash is held as a secret, its dump
  showing how it was made, its written form a `Secret`, and a password,
  a salt and a hash's text are `SensitiveParameter`s.
- Where the extension carries `crypto-rustcrypto`, it answers `pkcs12/`
  too. `Bundling::of()` takes the password as a `Secret`, and `named()`,
  `iterated()` and `belowFloor()` answer a bundling anew; a dump shows
  the password's redaction. `Pkcs12::bundled()` writes the certificate
  and its key with the adapter into a `Secret` named as the key is,
  drawing its salts and IVs from PHP's randomizer, and refuses a bundling
  below the floor unless it is made through `belowFloor()`, with a
  `BundleError` of `below_floor`.
- There it answers `pkcs12-read/` too. `Pkcs12::unbundled()` reads a bundle
  handed over as a `Secret`, as an `Unbundling` of its password says,
  `within()` its iterations and `allowing()` each `OldAlgorithm`, into an
  `Unbundled` of its key and certificates, or refuses it with an
  `UnbundleError` of its `UnbundleReason`.
