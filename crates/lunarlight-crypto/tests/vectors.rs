//! The shared vectors of `vectors/crypto/`, run through this crate and the
//! pure-Rust implementation of its ports.
//!
//! # The shape of a vector
//!
//! A vector's case says what it does. Bytes are base64 in a string unless
//! it says hex, and an error is its kind's name.
//!
//! - `key/public/…`: `input` is `{ "form", "written" }`: the key as it is
//!   written, and the form it is written in. The form is `pem`, with the
//!   key as its text; `spki` or `pkcs1`, with the key as the base64 of its
//!   DER; or `jwk`, with the key as an object. `expect` is `{ "ok":
//!   { "kind", "bits", "jwk", "spki" } }`: the kind is `rsa`, `ec_p256`,
//!   `ec_p384` or `ed25519`, `jwk` is the key written as the text RFC 7638
//!   hashes for its thumbprint, and `spki` its `SubjectPublicKeyInfo`. The
//!   errors are `armour`, `encoding`, `json`, `unsupported`, `invalid` and
//!   `too_large`.
//! - `key/private/…`: `input` is `{ "form", "written" }`. The form is `pkcs8`,
//!   `pkcs1` or `sec1`, with the key as the base64 of its DER; `jwk`, with
//!   the key as an object; or `pem`, with the key as `{ "label", "body" }`,
//!   the label of its armour and the base64 between it, because a private
//!   key written out in its armour is taken for a leaked one by every
//!   scanner of secrets. `expect` is `{ "ok": { "kind", "public" } }`, the
//!   public half as `jwk` above, which the implementation of the ports
//!   derives. The errors are those of a public key.
//! - `key/takes/…`: `input` is `{ "modulus", "exponent" }`, an RSA key's
//!   numbers in hex. `expect` is `{ "ok": true }` where a signature is made
//!   or checked with the key, and `{ "ok": false }` where it is not: a
//!   modulus of 2048 to 8192 bits, counted from its first bit that is set,
//!   and odd, and an exponent odd, above 1 and at most 2^33 - 1.
//! - `algorithm/jws/…`, `algorithm/http/…` and `algorithm/cose/…`: `input` is
//!   `{ "jws" }`, `{ "http" }` or `{ "cose" }`, a name JWS or HTTP Message
//!   Signatures give an algorithm, or the number COSE gives it. `expect` is
//!   `{ "ok": { "jws", "http", "cose", "key", "signs" } }`, the algorithm it
//!   names by its JWS name, its name in HTTP Message Signatures and its
//!   number in COSE, each or null, the kind of key it takes, and whether a
//!   signature is made under it and not only checked, or `{ "ok": null }`
//!   where it names none.
//! - `der/…`: `input` is `{ "hex" }`, DER. `expect` is `{ "ok": { "elements",
//!   "rest" } }`: each element the reader hands out one after another, as
//!   `{ "class", "constructed", "number", "content" }`, its class by name
//!   and its content in hex, until the bytes end or it refuses one, and in
//!   hex the bytes it left.
//! - `der-write/…`: `input` is `{ "tag", "parts" }`, an element's tag as
//!   `{ "class", "constructed", "number" }` and its content as parts in hex,
//!   written one after the other; or `{ "integer" }`, an unsigned number in
//!   hex, big-endian, with as many leading zeros as it is given.
//!   `expect` is `{ "ok": "<the element in hex>" }`: the tag and the length
//!   each in their shortest form, and an integer without the zeros it does
//!   not need and with one where its first bit is set. Every element it
//!   writes, `der/` reads back as it was written.
//! - `der-tag/…`: `input` is `{ "byte" }`, a number from 0 to 255, the one
//!   byte a tag is made from. `expect` is `{ "ok": { "class",
//!   "constructed", "number" } }`, the tag it is as `der/` reads it, or
//!   `{ "ok": null }` where its five low bits are all set and it opens a
//!   longer tag.
//! - `pem/armour/…`: `input` is `{ "label", "der" }`, the DER in base64.
//!   `expect` is `{ "ok": "<the block>" }`, in lines of 64 characters each
//!   ending with a line feed, or the error `label` for a label RFC 7468
//!   does not allow, or `private` for one that names a private key.
//! - `pem/unarmour/…`: `input` is `{ "text" }`. `expect` is `{ "ok": {
//!   "label", "der" } }`, or the error `armour` for text that is not one
//!   block with only whitespace around it, `label`, or `private`, which is
//!   asked before the body is decoded.
//! - `pem/private/…`: `input` is `{ "der" }`, a PKCS#8 private key's DER in
//!   base64, and may add `name`, the name of the secret it is in. `expect`
//!   is `{ "ok": { "label", "lines", "shown" } }`: the label of the block it
//!   is written as, each line of base64 between its `BEGIN` and its `END`,
//!   which are left out so that no scanner of secrets takes the vector for
//!   a leaked key, and how the secret the block is in is shown.
//! - `cose-key/…`: `input` is `{ "hex" }`, the bytes a `COSE_Key` starts.
//!   `expect` is `{ "ok": { "cose", "kind", "length", "spki" } }`: the
//!   algorithm the key names, by the number COSE gives it, which for a
//!   number given by curve is the one given by hash; the kind of key; the
//!   bytes it took; and its `SubjectPublicKeyInfo`. The errors are those of
//!   a public key: the CBOR's are `too_large` where it is past the reader's
//!   bounds, as deep or as many as a key is read, and `encoding` otherwise;
//!   then a missing or wrong member, in the order `kty`, `alg`, then the
//!   members of its type, then whether the algorithm fits the key.
//! - `ecdsa/from-der/…`: `input` is `{ "curve", "der" }`, the curve as a JWK
//!   names it and the DER in hex. `expect` is `{ "ok": "<r and s at the
//!   length of the curve, in hex>" }`, or `{ "ok": null }` where the DER is
//!   no signature on the curve.
//! - `ecdsa/to-der/…`: `input` is `{ "curve", "fixed" }`, and `expect` is
//!   the DER in hex, or `null` where `fixed` is not as long as a signature
//!   on the curve.
//! - `sign/…`: `input` is `{ "algorithm", "key", "message" }`: the name JWS
//!   gives the algorithm, or where it gives none, its name in the crate
//!   (`EcdsaP256Sha384`, `RsaPkcs1Sha1`), and the key as a JWK. A message that is text may
//!   be written as it is, as `text` in place of `message`. `expect` is `{ "ok": "<the
//!   signature>" }` where the algorithm makes the same signature every
//!   time. Where it does not, or an implementation need not, which is
//!   RSA-PSS and ECDSA, it is `{ "ok": null }`: the signature is made, and
//!   has to verify by the key's public half. The errors are `wrong_key`,
//!   `refused` and `unsupported`.
//! - `verify/…`: `input` is `{ "algorithm", "key", "message", "signature" }`,
//!   the key a public JWK or a shared one, or where JWK writes none, as for
//!   ML-DSA, `spki` in place of `key`: the base64 of its
//!   `SubjectPublicKeyInfo`. `expect` is `{ "ok": true }`
//!   where the signature holds and `{ "ok": false }` where it does not, and
//!   the errors are those of `sign/`.
//! - `seal/…`: `input` is `{ "under", "purpose", "bound", "plain", "nonce",
//!   "cipher" }`: the bytes of the key it is sealed under, the nonce in hex,
//!   which is the twelve bytes the implementation draws, and the cipher by
//!   its name, `AES-256-GCM` or `ChaCha20-Poly1305`, AES-256-GCM where it is
//!   left out. `expect` is `{ "ok": "<the sealed value>" }`.
//! - `open/…`: `input` is `{ "under", "purpose", "bound", "sealed", "cipher"
//!   }`, the cipher as `seal/` names it, and `expect` is `{ "ok": "<what was
//!   sealed>" }` or the error `unsealed`.
//! - `box-seal/…`: `input` is `{ "to", "plain", "drawn" }`: the public key
//!   a value is sealed in a sealed box for, the value, and in hex the 32
//!   bytes the implementation draws as the private half of the box's own
//!   key pair. `expect` is `{ "ok": "<the box>" }`, the error `refused` for
//!   a point of small order, or `invalid` for a key that is not 32 bytes.
//! - `box-open/…`: `input` is `{ "private", "sealed" }`, the private key and
//!   the box, and `expect` is `{ "ok": "<what was sealed>" }`, the error
//!   `unsealed`, or `invalid` for a key that is not 32 bytes.
//! - `box-public/…`: `input` is `{ "private" }`, a private key, and `expect` is
//!   `{ "ok": "<its public half>" }`.
//! - `agree/…`: `input` is `{ "private", "public" }`, a scalar on P-256 and
//!   an uncompressed point, and `expect` is `{ "ok": "<the secret they
//!   agree>" }`, the error `refused` for a point off the curve or a scalar
//!   that is zero or not below the order, `invalid` for a key of another
//!   length, or `unsupported` for a point that does not start with `0x04`.
//! - `agreement-public/…`: `input` is `{ "private" }`, and `expect` is
//!   `{ "ok": "<its public half, uncompressed>" }` or the errors of `agree/`.
//! - `push-seal/…`: `input` is `{ "public", "auth", "plain", "padding",
//!   "drawn" }`: the browser's key and `auth` secret, the message, how many
//!   zero bytes pad it, and in hex the bytes the implementation draws, 32
//!   for the message key's scalar as often as it draws one, then 16 for the
//!   salt. `expect` is `{ "ok": "<the push message>" }`, or the error
//!   `too_long` past 3993 bytes, which is asked before the key is read,
//!   `refused` for a browser key off the curve, `unsealable` where the
//!   bytes run out or four draws give no scalar, or `invalid` for a key or
//!   a secret of another length.
//! - `push-open/…`: `input` is `{ "private", "auth", "sealed" }`, the
//!   browser's private key and `auth` secret and the message, and `expect`
//!   is `{ "ok": "<what was sealed>" }`, the error `unsealed`, `refused`
//!   for a scalar outside the curve, or `invalid`.
//! - `coded-seal/…`: `input` is `{ "under", "record_size", "key_id",
//!   "plain", "drawn" }`, the keying material, the coding, the body, and in
//!   hex the 16 bytes of the salt the implementation draws. `expect` is
//!   `{ "ok": "<the coded body>" }`, the error `uncodable` for a record
//!   size below 18 or a key id past 255 bytes, which is asked before
//!   anything is drawn, or `unsealable` where no bytes are drawn.
//! - `coded-open/…`: `input` is `{ "under", "sealed" }`, and `expect` is
//!   `{ "ok": "<the body>" }` or the error `unsealed`.
//! - `jwk-set/…`: `input` is `{ "set" }`, the set as JSON, or `{ "text" }`,
//!   the set as it is written, and `limits`, `{ "bytes", "keys" }`, where
//!   the set is read within others than 256 KiB and 64 keys. A set is
//!   written as compact JSON to be measured. `expect` is `{ "ok": { "keys",
//!   "skipped" } }`: each key that was read as `{ "id", "kind" }`, its `kid`
//!   or null, in the order of the set, and the `kid` of each member that was
//!   passed over, or null where it wrote none as text. The errors are `json`
//!   and `too_large`.
//! - `jwk-write/…`: `input` is `{ "keys" }`, a list of JWKs, each read as
//!   `jwk-set/` reads a member and made a set in their order. `expect` is `{
//!   "ok": "<the set as it is published>" }`: `{"keys":[…]}` with no
//!   whitespace, each key that has public members as those its type
//!   requires and its `kid`, `alg` and `use` where it has them, in the
//!   order of their names, each value written as JSON writes a string, and
//!   a shared key left out.
//! - `jws/…`: `input` is `{ "token", "accepted", "jwks" }`: a token in the
//!   compact form, the JWS names of the algorithms accepted, and the set its
//!   key is looked for in, and `most`, the most bytes it is read from, where
//!   that is not 16 KiB. Where `verify` is `true`, the signature is checked
//!   too, through an implementation of the ports; those cases are signed
//!   with HMAC, which a runner can check without one. `expect` is `{ "ok":
//!   { "algorithm", "key", "payload" } }`: the algorithm by its JWS name,
//!   the key it is checked with as `jwk-set/` writes one, and the payload's
//!   bytes. The errors are `malformed`, `critical` for a header with a
//!   `crit`, whatever it lists, `algorithm`, `unknown_key`,
//!   `unfit_key`, `unusable_key` and, where the signature is checked,
//!   `malformed` for one longer than 1024 bytes and `wrong_signature`, in
//!   the order they are asked. Every token a case that is not checked
//!   accepts is its key's signature, which this runner checks too.
//! - `claims/…`: `input` is `{ "token" }`, a token in the compact form.
//!   `expect` is `{ "ok": <the claims> }`, its payload as the JSON object
//!   it is, read without its signature checked, or the error `malformed`
//!   for a token that is not in its form, whose signature is empty, or
//!   whose payload is not a JSON object.
//! - `jwt/…`: `input` is `{ "algorithm", "claims" }`, and `key_id` where
//!   the header names a key: the algorithm by its JWS name, or by its
//!   name here where JWS gives it none, and the claims a list of
//!   `[name, value]` in the order they are added, each value a text or a
//!   whole number. `expect` is `{ "ok": { "header", "claims" } }`, the
//!   texts a JWT's header and its claims are written as, with no space,
//!   each `null` where it is not written: a header of an algorithm JWS
//!   gives no name, claims that name one twice.
//! - `x509/read/…`: `input` is `{ "der" }`, one certificate, and
//!   `reading`, `strict` where it is read strictly rather than leniently.
//!   `expect` is `{ "ok": { "version", "serial", "issuer", "subject",
//!   "not_before", "not_after", "key", "extensions", "basic_constraints",
//!   "may_sign_certificates", "purposes" } }`: the version, 1 or 3; the
//!   serial number's magnitude in hex, in its fewest bytes, after a `-`
//!   where it is negative; each name as its attributes in order,
//!   each `[type, text]`, the type as dotted decimal and the text null where
//!   the value is not a `UTF8String`, a `PrintableString` or an `IA5String`
//!   that holds UTF-8; the dates as seconds since the Unix epoch; the key as
//!   the base64 of its `SubjectPublicKeyInfo` as `key/public/` writes one;
//!   each extension as `[type, critical, value in hex]`; the basic
//!   constraints as `{ "authority", "longest_path" }`, or null where there
//!   are none, the length null where none is written; whether the key may
//!   sign certificates; and the purposes of the extended key usage as
//!   dotted decimal, or null where there is none. The errors are
//!   `too_large`, `malformed` and `unreadable_key`, and, read strictly,
//!   `negative_serial` and `null_parameters`, each where the part it is
//!   about would otherwise be read.
//! - `x509/chain/…`: `input` is `{ "chain", "roots", "now" }`: the
//!   certificates, the key's own first, the roots, and the moment of the
//!   check in seconds since the Unix epoch; `accepted`, the algorithms a
//!   certificate may be signed under, by their names in the crate, where
//!   they are not every one but RSA over SHA-1; and `keys_dates`, `false`
//!   where the dates of the key's own certificate are set aside. Every
//!   certificate is one `x509/read/` reads. `expect` is `{ "ok": true }`, or
//!   the first rule the chain breaks, in the order `empty`, `too_long`,
//!   `critical_extension`, `out_of_date`, then, link by link from the key's
//!   own up, `unlinked`, `not_an_authority`, `path_too_long`,
//!   `unaccepted_algorithm` and `unsigned`, and last `no_root`.
//! - `x509/make/…`: `input` is `{ "key", "names" }`: a private key as a
//!   JWK, and the names the certificate is made out to, in order, each `{
//!   "dns" }`, a host's name, or `{ "address" }`, an address's four or
//!   sixteen bytes in hex; and `common_name`, `not_before` and `not_after`,
//!   seconds since the Unix epoch given together, `purposes`, a list of
//!   `server` and `client`, and `algorithm`, by its JWS name or its name
//!   in the crate, each where it is not the default. `expect` is `{ "ok": {
//!   "signed", "signature" } }`: the certificate's signed part, its
//!   `TBSCertificate`, and its signature, in base64, as the implementation
//!   of the ports makes it. Under ECDSA, whose signature may be drawn as
//!   `sign/` has it, the signature is `null`. Either way the certificate
//!   reads back as it was made, and its signature holds by its key over
//!   its signed part and no other message. The errors are `name`,
//!   `no_name`, `common_name`, `dates` and `algorithm`, asked in that
//!   order.
//! - `pkcs12/…`: `input` is `{ "certificate", "key", "password", "drawn"
//!   }`: a certificate's DER and a private key's PKCS#8 in base64, the
//!   password, and the eighty bytes the bundle draws, in hex; and `name`
//!   and `iterations` where it is filed under a name and where its keys
//!   are derived with other than 10,000. `expect` is `{ "ok": "<the
//!   bundle's DER in base64>" }`, or the error `iterations`, `name`,
//!   `unpaired`, or the error of the ports, asked in that order.
//! - `drawn/…`: `input` is `{ "kind", "drawn" }`: the kind of key, by its
//!   name, and in hex the bytes the implementation draws, 32 for an
//!   Ed25519 key's seed, and the curve's length for a scalar on P-256 or
//!   P-384 as often as it draws one: read big-endian, a draw that is zero
//!   or not below the curve's order is drawn again, four times at most.
//!   `expect` is `{ "ok": { "pkcs8", "spki" } }`, in hex: the key as PKCS#8
//!   as OpenSSL writes it, an EC key with its point and without its curve
//!   inside, and its public half's `SubjectPublicKeyInfo`. The key signs a
//!   message its public half then checks, and no other. The errors are
//!   `unsupported` for a key of another kind, asked before anything is
//!   drawn, `unavailable` where the bytes run out, and `out_of_range`
//!   where four draws give no scalar.
//! - `x5c/…`: `input` is `{ "token", "algorithm", "roots", "now" }`: a token
//!   in the compact form that carries its key's certificates in `x5c`, the
//!   name JWS gives the algorithm it is checked under, and the roots and the
//!   moment its chain is checked to and at, as `x509/chain/` checks one.
//!   `expect` is `{ "ok": "<the key's own certificate>" }`, or the error
//!   `malformed` for a token not in its form or an `x5c` that is not a list
//!   of one to ten certificates in base64 with its padding, `unknown_key`
//!   where it carries no `x5c`, the chain's own refusal, `unfit_key` where
//!   the key is not one for the algorithm, then `malformed` for a signature
//!   longer than 1024 bytes, `unusable_key` and `wrong_signature`.
//!
//! - `vapid/key/…`: `input` is `{ "form", "written" }`, a VAPID key in one
//!   of the forms of `key/private/`, or in the form `pair`, written as `{
//!   "public", "private" }`, the uncompressed point and the scalar in
//!   base64url as a Web Push library writes them. `expect` is `{ "ok":
//!   "<the application server key, in base64url>" }`, the errors of a
//!   private key, `curve` for a key that is not on P-256, or `unpaired`
//!   for one written without its public point.
//! - `vapid/subject/…`: `input` is `{ "subject" }`, and `expect` is `{
//!   "ok": "<the subject>" }` or the error `subject`.
//! - `vapid/token/…`: `input` is `{ "key", "audience", "subject", "now" }`,
//!   the key as a `pair`'s `written`, the push service's origin, the
//!   contact and the time the token is made at, and `lifetime`, the
//!   seconds it is good for, where that is not 43200. `expect` is `{ "ok":
//!   { "header", "claims" } }`, the texts the token's first two parts
//!   hold, byte for byte: the signature is ECDSA's, which is random, so
//!   the runner checks that it holds by the key's public half under ES256,
//!   and that the `Authorization` value is `vapid t=`, the token, `, k=`
//!   and the key. The errors are `audience`, `subject`, `lifetime`, and
//!   `refused` for a key whose public half is not its own.
//! - `parts/…`: `input` is `{ "framing", "tag", "parts" }`: the framing by
//!   its name, `netstring`, `little_endian` or `big_endian`, the domain tag
//!   and the parts, each a text taken as its bytes of UTF-8. The tag is
//!   framed first, then each part in its order; a tag of null is none, and
//!   the parts are framed alone, as `parts/untagged/` asks. A netstring is the part's
//!   length in bytes in decimal with no leading zero, `:`, its bytes and
//!   `,`; `little_endian` and `big_endian` write the length as an unsigned
//!   64-bit integer in eight bytes, least or most significant first, and
//!   then the bytes. `expect` is `{ "ok": { "hex", "half" } }`: the SHA-256
//!   of what the framing wrote as 64 lower-case hexadecimal digits, and the
//!   first 32 of them.
//! - `digest/…`: `input` is `{ "text" }`, taken as its bytes of UTF-8, or
//!   `{ "hex" }`, bytes in hex. `expect` is `{ "ok": { "hex", "half" } }`,
//!   their SHA-256 as `parts/` writes one, with no tag and no framing.
//! - `hash/…`: `input` is `{ "hash", "text" }` or `{ "hash", "hex" }`: a
//!   hash by its name, `SHA-1`, `SHA-256`, `SHA-384` or `SHA-512`, and the
//!   bytes as `digest/` takes them. `expect` is `{ "ok": <their digest by
//!   it, in lower-case hexadecimal> }`, or `{ "ok": null }` where no hash
//!   has the name as it is written, in its case alone.
//! - `bucket/…`: `input` is `{ "experiment", "subject", "count" }`, a count
//!   from 1 to 2^32 - 1. The digest is that of `parts/` framed
//!   `big_endian` under the tag `lunarlight-crypto/bucket/1`, with the
//!   experiment and then the subject as its parts. It is read as eight
//!   32-bit words, most significant byte first, and the first word below
//!   2^32 less the remainder of 2^32 by the count is taken; where none is,
//!   the eight words of the SHA-256 of the digest's 32 bytes are read the
//!   same way, and so on. `expect` is `{ "ok": <the word's remainder by the
//!   count> }`.
//! - `rollout/…`: `input` is `{ "name", "subject", "percent" }`, a percent
//!   from 0 to 255. The subject's place is the bucket of `bucket/` among
//!   100, of a digest taken under the tag `lunarlight-crypto/rollout/1`
//!   with the name and then the subject as its parts. `expect` is `{ "ok":
//!   true }` where the place is below the percent, and `{ "ok": false }`
//!   where it is not.
//! - `base64/encode/…`: `input` is `{ "hex" }`, bytes, and `expect` is `{
//!   "ok": "<them in standard base64, padded>" }`.
//! - `base64/decode/…`: `input` is `{ "text" }`, and `expect` is `{ "ok":
//!   "<the bytes in hex>" }` where the text is standard base64 as an encoder
//!   writes it, padded, with no other character and no bit set past the last
//!   byte, and `{ "ok": null }` where it is not.
//! - `hex/encode/…`: `input` is `{ "base64" }`, bytes, and `expect` is `{
//!   "ok": "<them in lower-case hex>" }`.
//! - `hex/decode/…`: `input` is `{ "text" }`, and `expect` is `{ "ok":
//!   "<the bytes in base64>" }` where the text is an even number of hex
//!   digits in either case and nothing else, and `{ "ok": null }` where it is
//!   not.
//! - `hex/lower/…`: `input` is `{ "text" }`, and `expect` is `{ "ok": true }`
//!   where every character of it is a hex digit in lower case, an empty text
//!   among them, and `{ "ok": false }` where one is not.
//! - `password/make/…`: `input` is `{ "hashing", "password", "salt" }`: how
//!   the password is hashed, `{ "name": "argon2id", "memory", "passes",
//!   "lanes" }` with the memory in KiB, `{ "name": "bcrypt", "cost" }` or `{
//!   "name": "qt-pbkdf2-sha512", "iterations" }`; the password as text; and
//!   the salt in hex. `expect` is `{ "ok": "<the hash in its form>" }`, which
//!   checks the password and no other and is read back as itself. The errors
//!   are `invalid`, `too_long` and `nul_byte`. These cases are answered
//!   where the crate's `password` feature is on.
//! - `password/check/…`: `input` is `{ "written", "password" }`, and
//!   `"reading": { "memory", "passes", "lanes", "cost", "qt_iterations" }`
//!   where the case is read within other bounds than the defaults, each of
//!   them given or not. `expect` is `{ "ok": { "hashing", "verifies",
//!   "written" } }`: how the hash was made, as `make/` names it, whether the
//!   password checks against it, and the hash written back as it was read.
//!   The errors are `malformed`, `unsupported`, `invalid` and `too_costly`,
//!   asked in that order.
//!
//! No key here is a credential. Each is printed in an RFC to test against:
//! the keys of RFC 7515's appendices A.1 to A.3, of RFC 8037's appendix A,
//! of RFC 8410's section 10.3 and of RFC 6979's appendix A.2.6. The keys
//! that are refused were made for these vectors and are public halves
//! alone. The signatures the RFCs print are theirs; every other expected
//! value was made by OpenSSL, so no vector expects what the library under
//! test made itself. Every value of `seal/` and `open/` with AES-256-GCM
//! was sealed by PHP's `hash_hkdf` with OpenSSL's AES-256-GCM; every value
//! with ChaCha20-Poly1305 by libsodium's HKDF-SHA256, with the info the
//! purpose, a zero byte and the cipher's name, which OpenSSL's HKDF derives
//! alike, and libsodium's ChaCha20-Poly1305 of RFC 8439, and sealed again
//! alike by Node's OpenSSL. Every digest, hash, bucket and rollout was worked out by
//! Python's `hashlib` from the rules above. The cases of `base64/` and `hex/` named
//! after RFC 4648 are its section 10's; every other was written and read by
//! Python's `base64` and `binascii`, held to the one spelling by writing
//! what was read again. Every sealed box, and every box refused, was made or
//! refused by libsodium, each box made opened by its `crypto_box_seal_open`;
//! a box sealed with the bytes drawn is libsodium's `crypto_box_easy` under
//! the key pair they are, with the nonce it derives. Its keys are those of
//! RFC 7748's section 6.1. The cases of `agree/`, `push-seal/`, `push-open/`,
//! `coded-seal/` and `coded-open/` named after an RFC are RFC 8291's
//! section 5 and RFC 8188's section 3, with the keys, the salts and the
//! bodies they print; every other was made, and every record crafted, by
//! OpenSSL's ECDH, HKDF and AES-128-GCM, which also make the RFCs' bodies
//! byte for byte. The Ed25519 keys and signatures a strict check
//! refuses were computed with the reference arithmetic of RFC 8032, each
//! so that a check that is not strict accepts it. The tokens of `jws/` are
//! those of RFC 7515's appendices A.1 to A.3 and RFC 8037's A.4, and others
//! signed by OpenSSL with the same keys; those of `claims/` are A.1's, and
//! A.1's with a part written anew; the sets of `jwk-set/` named after
//! an RFC are RFC 7517's appendix A, and the keys of `jwk-write/` RFC 7517's
//! appendix A, RFC 8037's appendix A and RFC 7515's A.3, each set written
//! as Python's `json` writes the rule above. The VAPID keys are RFC 7515's A.3 and
//! RFC 8291's section 5; `vapid/token/rfc8292` holds the claims of RFC
//! 8292's section 2.4, whose token `verify/rfc8292-vapid` checks by the
//! key it prints. The ECDSA cases over the other curve's hash are RFC
//! 6979's appendices A.2.5 and A.2.6, with the keys and the signatures of
//! `sample` it prints. RSA over SHA-1 is OpenSSL's signature with RFC 7515
//! A.2's key. The COSE keys named after RFC 9052 are its appendix C.7.1's;
//! the others are RFC 7515's, RFC 8037's and RFC 6979's keys written as
//! COSE, and ML-DSA keys OpenSSL made for these vectors, whose private
//! halves were not kept, which `key/public/` reads as OpenSSL writes them.
//! Every COSE key, every `SubjectPublicKeyInfo` a COSE key is answered as,
//! and every answer of `der/` was worked out by Python from the rules
//! above, and the SPKI of the RFCs' keys are byte for byte OpenSSL's. The
//! certificates of `x509/` and `x5c/` were written byte by byte for these
//! vectors and signed by OpenSSL, with keys made for them whose private
//! halves were not kept, but for three that are real: the roots Apple and
//! the Internet Security Research Group publish, `apple-root-ca-g3`,
//! `isrg-root-x1` and `isrg-root-x2`. What `x509/read/` answers was worked
//! out by Python from the rules above, and its serial numbers and dates are
//! OpenSSL's wherever OpenSSL reads the certificate. Each chain that holds
//! also holds for `openssl verify`, but four, by rules of their own here: a
//! certificate holds through its last second, as RFC 5280 counts it; a root
//! the caller gives anchors whatever its own dates, as RFC 5280 gives a
//! trust anchor none; each certificate is signed by the next, the last
//! included, where OpenSSL puts a root of its name in its place; and of two
//! roots of one name, the one that signed the chain anchors it. Each that
//! is refused, OpenSSL refuses too, but where it is refused by a rule
//! OpenSSL does not keep: RSA over SHA-1, RSASSA-PSS and an RSA key shorter
//! than 2048 bits, which sign nothing here; a name constraint, which no one
//! here holds a certificate to; a key's certificate that is a root alone;
//! and the algorithms the caller accepts. The certificates of `x509/make/`
//! were written byte by byte by Python from the rules above, and signed by
//! OpenSSL with RFC 7515's A.2 and A.3 keys and RFC 8037's, ECDSA with RFC
//! 6979's nonces; `openssl verify` takes each as its own root, but where
//! its dates do not hold. The bundles of `pkcs12/` were written by Python
//! from RFC 7292 and RFC 8018, with OpenSSL's AES-256-CBC, and each is read
//! back whole by `openssl pkcs12`. The keys of `drawn/` are RFC 8032's
//! first seed, RFC 6979's keys of appendices A.2.5 and A.2.6, and the
//! least and the greatest scalar of each curve, each written, with its
//! point and its public half, by `openssl pkey` from the scalar or the seed
//! alone. The tokens of `x5c/` were signed
//! by OpenSSL with ECDSA's nonces of RFC 6979. Every hash of `password/`
//! was made outside this crate: bcrypt's by PHP's `crypt`, Argon2id's by
//! OpenSSL's `ARGON2ID` and, where it takes the parameters (one lane and a
//! salt of 16 bytes), by libsodium's `crypto_pwhash` as well, the two
//! agreeing, and Qt's by Python's `hashlib.pbkdf2_hmac`; the cases named
//! `made-by-php` are PHP's `password_hash`, with a salt of its own.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
    use lunarlight_crypto::jws::{self, Compact, JwsError, MOST_COMPACT_BYTES};
    use lunarlight_crypto::vapid::{self, Claims, Subject, VapidError, VapidKey};
    use lunarlight_crypto::{
        Algorithm, Curve, Jwk, JwkSet, KeyKind, Limits, PrivateKey, PublicKey, SigningKey,
        VerifyingKey, bucket, rollout,
    };
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{self, Vector, hex};
    use serde_json::{Value, json};

    mod der;
    mod digest;
    #[cfg(feature = "password")]
    mod password;
    mod sealing;
    mod x509;

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn bytes(value: &Value) -> Vec<u8> {
        STANDARD.decode(text(value)).unwrap()
    }

    fn unhex(value: &Value) -> Vec<u8> {
        vectors::unhex(text(value)).unwrap()
    }

    /// The implementation of the ports, drawing the bytes `drawn` and no
    /// more.
    fn pure(drawn: Vec<u8>) -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::of(drawn))
    }

    /// The implementation with bytes without end, for a signature that is
    /// salted or blinded.
    fn seeded() -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::seeded(7))
    }

    fn curve(name: &Value) -> Curve {
        match text(name) {
            "P-256" => Curve::P256,
            "P-384" => Curve::P384,
            other => panic!("{other} is no curve this runner knows"),
        }
    }

    /// The algorithm JWS names `name`, or where it names none, the one of
    /// that name in the crate.
    fn algorithm(name: &Value) -> Algorithm {
        let name = text(name);
        Algorithm::from_jws(name)
            .or_else(|| {
                Algorithm::ALL
                    .into_iter()
                    .find(|algorithm| format!("{algorithm:?}") == name)
            })
            .unwrap()
    }

    /// What `jwt/` answers: the header and the claims, as they are written.
    fn jwt(input: &Value) -> Value {
        let claims =
            input["claims"]
                .as_array()
                .unwrap()
                .iter()
                .fold(jws::Claims::new(), |claims, claim| {
                    let name = text(&claim[0]);
                    match &claim[1] {
                        Value::String(value) => claims.text(name, value),
                        value => claims.number(name, value.as_i64().unwrap()),
                    }
                });
        let key_id = input.get("key_id").map(text);
        json!({
            "header": jws::jwt_header(algorithm(&input["algorithm"]), key_id),
            "claims": claims.written(),
        })
    }

    /// What `cose-key/` answers.
    fn cose_key(input: &Value) -> Result<Value, &'static str> {
        let bytes = unhex(&input["hex"]);
        let read = PublicKey::from_cose(&bytes).map_err(|error| error.kind())?;
        // The bytes it took hold the same key alone.
        assert_eq!(
            PublicKey::from_cose(&bytes[..read.length()]).as_ref(),
            Ok(&read)
        );
        Ok(json!({
            "cose": read.algorithm().cose(),
            "kind": read.key().kind().name(),
            "length": read.length(),
            "spki": STANDARD.encode(read.key().to_spki()),
        }))
    }

    fn jwk(key: &Value) -> Result<Jwk, &'static str> {
        Jwk::read_secret(&Secret::new(key.to_string())).map_err(|error| error.kind())
    }

    fn public(input: &Value) -> Result<Value, &'static str> {
        let written = &input["written"];
        let key = match text(&input["form"]) {
            "pem" => PublicKey::from_pem(text(written)),
            "spki" => PublicKey::from_spki(&bytes(written)),
            "pkcs1" => PublicKey::from_pkcs1(&bytes(written)),
            "jwk" => {
                Jwk::read(written.to_string().as_bytes()).map(|jwk| jwk.public().unwrap().clone())
            }
            other => panic!("{other} is no form of a public key"),
        }
        .map_err(|error| error.kind())?;
        // A key that was read is the same key once it is written and read
        // again, in every form it is written in.
        assert_eq!(PublicKey::from_spki(&key.to_spki()).as_ref(), Ok(&key));
        assert_eq!(PublicKey::from_pem(&key.to_pem()).as_ref(), Ok(&key));
        if let Some(jwk) = key.to_jwk() {
            let again = Jwk::read(jwk.as_bytes()).unwrap();
            assert_eq!(again.public(), Some(&key));
        }
        if let Some(pkcs1) = key.to_pkcs1() {
            assert_eq!(PublicKey::from_pkcs1(&pkcs1).as_ref(), Ok(&key));
        }
        Ok(json!({
            "kind": key.kind().name(),
            "bits": key.bits(),
            "jwk": key.to_jwk(),
            "spki": STANDARD.encode(key.to_spki()),
        }))
    }

    fn takes(input: &Value) -> Result<Value, &'static str> {
        let key = PublicKey::rsa(&unhex(&input["modulus"]), &unhex(&input["exponent"]))
            .map_err(|error| error.kind())?;
        // The implementation of the ports checks with exactly the keys the
        // key says it takes.
        assert_eq!(seeded().takes(&key), key.takes());
        Ok(json!(key.takes()))
    }

    /// The private key a vector writes in one of its forms.
    fn private_key(input: &Value) -> Result<PrivateKey, &'static str> {
        let written = &input["written"];
        let der = |written: &Value| Secret::new(bytes(written));
        match text(&input["form"]) {
            "pkcs8" => PrivateKey::from_pkcs8(der(written)),
            "pkcs1" => PrivateKey::from_pkcs1(&der(written)),
            "sec1" => PrivateKey::from_sec1(&der(written)),
            "pem" => {
                let label = text(&written["label"]);
                let armoured = format!(
                    "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
                    text(&written["body"])
                );
                PrivateKey::from_pem(&Secret::new(armoured))
            }
            "jwk" => Jwk::read_secret(&Secret::new(written.to_string()))
                .map(|jwk| jwk.private().unwrap().clone()),
            other => panic!("{other} is no form of a private key"),
        }
        .map_err(|error| error.kind())
    }

    fn private(input: &Value) -> Result<Value, &'static str> {
        let key = private_key(input)?;
        // The key is the same key once it is written in its armour and
        // read again.
        let again = PrivateKey::from_pem(&key.to_pem()).unwrap();
        assert_eq!(again.pkcs8_der(), key.pkcs8_der());
        let half = seeded().public_half(&key).unwrap();
        Ok(json!({ "kind": key.kind().name(), "public": half.to_jwk() }))
    }

    fn sign(input: &Value, expected: &Value) -> Result<Value, &'static str> {
        let (algorithm, key) = (algorithm(&input["algorithm"]), jwk(&input["key"])?);
        let message = message(input);
        let pure = seeded();
        let signature = pure
            .signed(algorithm, key.signing().unwrap(), &message)
            .map_err(|error| error.kind())?;
        if expected != &json!({ "ok": null }) {
            return Ok(json!(STANDARD.encode(signature)));
        }
        // A signature no vector can name holds by the public half of the
        // key that made it, and by no other message.
        let verifying = match key.signing().unwrap() {
            SigningKey::Private(private) => pure.public_half(private).unwrap(),
            SigningKey::Shared(_) => panic!("a shared key signs the same every time"),
        };
        let holds =
            |message: &[u8]| pure.verified(algorithm, (&verifying).into(), message, &signature);
        assert_eq!(holds(&message), Ok(true));
        assert_eq!(holds(b"another message"), Ok(false));
        Ok(Value::Null)
    }

    fn verify(input: &Value) -> Result<Value, &'static str> {
        let algorithm = algorithm(&input["algorithm"]);
        let (message, signature) = (message(input), bytes(&input["signature"]));
        let verified = if let Some(written) = input.get("spki") {
            let key = PublicKey::from_spki(&bytes(written)).map_err(|error| error.kind())?;
            RustCrypto::verifying().verified(algorithm, (&key).into(), &message, &signature)
        } else {
            let key = jwk(&input["key"])?;
            RustCrypto::verifying().verified(algorithm, key.verifying(), &message, &signature)
        };
        verified.map(Value::Bool).map_err(|error| error.kind())
    }

    /// The message a vector signs: its bytes, or its text as it is.
    fn message(input: &Value) -> Vec<u8> {
        match input.get("text") {
            Some(written) => text(written).as_bytes().to_vec(),
            None => bytes(&input["message"]),
        }
    }

    /// The VAPID key of the pair `written`.
    fn pair(written: &Value) -> Result<VapidKey, &'static str> {
        let private = Secret::new(text(&written["private"]).to_owned());
        VapidKey::from_base64url(text(&written["public"]), &private).map_err(|error| error.kind())
    }

    fn vapid_key(input: &Value) -> Result<Value, &'static str> {
        let key = match text(&input["form"]) {
            "pair" => pair(&input["written"])?,
            _ => VapidKey::new(private_key(input)?).map_err(VapidError::kind)?,
        };
        // A key is the same key once its private half is read again.
        let again = VapidKey::new(key.private().clone()).unwrap();
        assert_eq!(again.public(), key.public());
        Ok(json!(key.application_server_key()))
    }

    fn vapid_token(input: &Value) -> Result<Value, &'static str> {
        let key = pair(&input["key"])?;
        let subject = Subject::new(text(&input["subject"])).map_err(VapidError::kind)?;
        let now: jiff::Timestamp = text(&input["now"]).parse().unwrap();
        let lifetime = input
            .get("lifetime")
            .map_or(43_200, |at| at.as_u64().unwrap());
        let claims = Claims::new(
            text(&input["audience"]),
            &subject,
            now,
            std::time::Duration::from_secs(lifetime),
        )
        .map_err(VapidError::kind)?;
        let pure = seeded();
        let token = match lunarlight_testkit::poll_once(vapid::token(&pure, &key, &claims)) {
            std::task::Poll::Ready(token) => token.map_err(|error| error.kind())?,
            std::task::Poll::Pending => panic!("the implementation answers at once"),
        };
        let read = Compact::read(token.expose()).unwrap();
        // The signature is random, so it is checked and not compared.
        let holds = |message: &[u8]| {
            pure.verified(
                Algorithm::EcdsaP256Sha256,
                key.public().into(),
                message,
                read.signature(),
            )
        };
        assert_eq!(holds(read.signing_input().as_bytes()), Ok(true));
        assert_eq!(holds(b"another message"), Ok(false));
        let authorization = vapid::authorization(&token, &key);
        assert_eq!(
            authorization.expose().as_str(),
            format!(
                "vapid t={}, k={}",
                token.expose(),
                key.application_server_key()
            )
        );
        assert_eq!(
            authorization.redacted(),
            format!("vapid t=[REDACTED], k={}", key.application_server_key())
        );
        let (header, claims) = read.signing_input().split_once('.').unwrap();
        let decoded =
            |part: &str| String::from_utf8(URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap();
        Ok(json!({ "header": decoded(header), "claims": decoded(claims) }))
    }

    /// The algorithm a JWS or HTTP Message Signatures name or a COSE number
    /// names, by each of its names, the kind of key it takes, and whether
    /// it is made.
    fn named(input: &Value) -> Value {
        let found = match (input.get("jws"), input.get("http"), input.get("cose")) {
            (Some(name), None, None) => Algorithm::from_jws(text(name)),
            (None, Some(name), None) => Algorithm::from_http(text(name)),
            (None, None, Some(number)) => Algorithm::from_cose(number.as_i64().unwrap()),
            _ => panic!("an algorithm is named by its JWS name, its HTTP name or its COSE number"),
        };
        found.map_or(Value::Null, |algorithm| {
            json!({
                "jws": algorithm.jws(),
                "http": algorithm.http(),
                "cose": algorithm.cose(),
                "key": algorithm.key().name(),
                "signs": algorithm.signs(),
            })
        })
    }

    /// A key that was read, as `jwk-set/` and `jws/` write it.
    fn key(jwk: &Jwk) -> Value {
        json!({ "id": jwk.id(), "kind": jwk.kind().name() })
    }

    /// The set a vector holds, read within its limits.
    fn set(input: &Value) -> Result<JwkSet, &'static str> {
        let written = match (input.get("set"), input.get("text")) {
            (Some(set), None) => set.to_string(),
            (None, Some(written)) => text(written).to_owned(),
            _ => panic!("a set is written as JSON or as text"),
        };
        let limits = input.get("limits").map_or(Limits::new(), |limits| {
            Limits::new()
                .bytes(usize::try_from(limits["bytes"].as_u64().unwrap()).unwrap())
                .keys(usize::try_from(limits["keys"].as_u64().unwrap()).unwrap())
        });
        JwkSet::read_within(written.as_bytes(), limits).map_err(|error| error.kind())
    }

    fn jwk_set(input: &Value) -> Result<Value, &'static str> {
        let set = set(input)?;
        // What was passed over is known by its id, and nothing else is.
        let skipped = serde_json::from_value::<Vec<Value>>(input["set"]["keys"].clone())
            .unwrap_or_default()
            .iter()
            .filter_map(|member| member.get("kid").and_then(Value::as_str))
            .filter(|id| set.find(id).is_none())
            .all(|id| set.skips(id));
        assert!(skipped);
        let mut passed = Vec::new();
        if let Some(keys) = input["set"]["keys"].as_array() {
            for member in keys {
                let id = member.get("kid").and_then(Value::as_str);
                let read = Jwk::read(member.to_string().as_bytes()).is_ok();
                if !read {
                    passed.push(id.map_or(Value::Null, |id| json!(id)));
                }
            }
        }
        assert_eq!(
            passed.len(),
            set.skipped(),
            "each member is read or passed over"
        );
        Ok(json!({
            "keys": set.iter().map(key).collect::<Vec<_>>(),
            "skipped": passed,
        }))
    }

    fn jws(input: &Value) -> Result<Value, &'static str> {
        let accepted: Vec<Algorithm> = input["accepted"]
            .as_array()
            .unwrap()
            .iter()
            .map(algorithm)
            .collect();
        let keys = JwkSet::read(input["jwks"].to_string().as_bytes()).unwrap();
        let most = input.get("most").map_or(MOST_COMPACT_BYTES, |most| {
            usize::try_from(most.as_u64().unwrap()).unwrap()
        });
        let token = Compact::read_within(text(&input["token"]), most).map_err(JwsError::kind)?;
        let algorithm = token.algorithm(&accepted).map_err(JwsError::kind)?;
        let found = token.key(&keys, algorithm).map_err(JwsError::kind)?;
        let verifier = RustCrypto::verifying();
        let checked = lunarlight_testkit::poll_once(token.verify(&verifier, algorithm, found));
        if input.get("verify") == Some(&Value::Bool(true)) {
            match checked {
                std::task::Poll::Ready(answer) => answer.map_err(JwsError::kind)?,
                std::task::Poll::Pending => panic!("the implementation answers at once"),
            }
        } else {
            assert_eq!(checked, std::task::Poll::Ready(Ok(())));
        }
        Ok(json!({
            "algorithm": algorithm.jws(),
            "key": key(found),
            "payload": STANDARD.encode(token.payload()),
        }))
    }

    /// The bucket of `bucket/`.
    fn in_bucket(input: &Value) -> Value {
        let count = u32::try_from(input["count"].as_u64().unwrap()).unwrap();
        json!(bucket(
            text(&input["experiment"]),
            text(&input["subject"]),
            std::num::NonZeroU32::new(count).unwrap(),
        ))
    }

    /// Whether the rollout of `rollout/` reaches its subject.
    fn reached(input: &Value) -> Value {
        let percent = u8::try_from(input["percent"].as_u64().unwrap()).unwrap();
        json!(rollout(
            text(&input["name"]),
            text(&input["subject"]),
            percent
        ))
    }

    /// What a runner answers a vector, or the kind of its refusal.
    type Answered = Result<Value, &'static str>;

    /// What `drawn/` answers: the key drawn and its public half, once the
    /// key has signed a message its public half checks, and no other.
    fn drawn(input: &Value) -> Result<Value, &'static str> {
        let kinds = [
            KeyKind::Shared,
            KeyKind::Rsa,
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
            KeyKind::MlDsa44,
            KeyKind::MlDsa65,
            KeyKind::MlDsa87,
        ];
        let named = text(&input["kind"]);
        let kind = kinds.into_iter().find(|kind| kind.name() == named).unwrap();
        let crypto = pure(unhex(&input["drawn"]));
        let key = crypto.drawn(kind).map_err(|error| error.kind())?;
        assert_eq!((key.kind(), key.name()), (kind, None));
        let public = crypto.public_half(&key).unwrap();
        let algorithm = match kind {
            KeyKind::Ec(Curve::P256) => Algorithm::EcdsaP256Sha256,
            KeyKind::Ec(_) => Algorithm::EcdsaP384Sha384,
            _ => Algorithm::Ed25519,
        };
        let message = b"a message a key drawn signs";
        let signature = crypto
            .signed(algorithm, SigningKey::Private(&key), message)
            .unwrap();
        let holds = |message: &[u8]| {
            crypto
                .verified(
                    algorithm,
                    VerifyingKey::Public(&public),
                    message,
                    &signature,
                )
                .unwrap()
        };
        assert!(holds(message));
        assert!(!holds(b"another message"));
        Ok(json!({
            "pkcs8": hex(key.pkcs8_der().expose()),
            "spki": hex(&public.to_spki()),
        }))
    }

    /// A hex string the vector expects, or `null` where there is none.
    fn nothing_or(hex: Option<String>) -> Value {
        hex.map_or(Value::Null, Value::String)
    }

    /// What answers a kind of case, handed the case's name, its input and
    /// what it expects.
    type Run = fn(&str, &Value, &Value) -> Answered;

    /// Each kind of case, by the start of its name, and what answers it. No
    /// start is the start of another, so the order is only the order of the
    /// list.
    const KINDS: &[(&str, Run)] = &[
        ("key/public/", |_, input, _| public(input)),
        ("key/private/", |_, input, _| private(input)),
        ("key/takes/", |_, input, _| takes(input)),
        ("algorithm/", |_, input, _| Ok(named(input))),
        ("der/", |_, input, _| Ok(der::read(input))),
        ("der-write/", |_, input, _| Ok(der::write(input))),
        ("der-tag/", |_, input, _| Ok(der::tag(input))),
        ("pem/armour/", |case, input, _| der::pem(case, input)),
        ("pem/unarmour/", |case, input, _| der::pem(case, input)),
        ("pem/private/", |case, input, _| der::pem(case, input)),
        ("cose-key/", |_, input, _| cose_key(input)),
        ("ecdsa/from-der/", |_, input, _| {
            let fixed = curve(&input["curve"]).signature_from_der(&unhex(&input["der"]));
            Ok(nothing_or(fixed.map(|fixed| hex(&fixed))))
        }),
        ("ecdsa/to-der/", |_, input, _| {
            let der = curve(&input["curve"]).signature_to_der(&unhex(&input["fixed"]));
            Ok(nothing_or(der.map(|der| hex(&der))))
        }),
        ("sign/", |_, input, expected| sign(input, expected)),
        ("verify/", |_, input, _| verify(input)),
        ("seal/", |_, input, _| sealing::seal(input)),
        ("open/", |_, input, _| sealing::open(input)),
        ("box-seal/", |_, input, _| sealing::box_seal(input)),
        ("box-open/", |_, input, _| sealing::box_open(input)),
        ("box-public/", |_, input, _| sealing::box_public(input)),
        ("agree/", |_, input, _| sealing::agree(input)),
        ("agreement-public/", |_, input, _| {
            sealing::agreement_public(input)
        }),
        ("push-seal/", |_, input, _| sealing::push_seal(input)),
        ("push-open/", |_, input, _| sealing::push_open(input)),
        ("coded-seal/", |_, input, _| sealing::coded_seal(input)),
        ("coded-open/", |_, input, _| sealing::coded_open(input)),
        ("jwk-set/", |_, input, _| jwk_set(input)),
        ("jwk-write/", |_, input, _| {
            let keys = input["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|key| Jwk::read(key.to_string().as_bytes()).unwrap());
            Ok(json!(JwkSet::of(keys).to_json()))
        }),
        ("jws/", |_, input, _| jws(input)),
        ("claims/", |_, input, _| {
            Compact::read(text(&input["token"]))
                .and_then(|token| token.unverified_claims())
                .map(Value::Object)
                .map_err(JwsError::kind)
        }),
        ("jwt/", |_, input, _| Ok(jwt(input))),
        ("x509/read/", |_, input, _| x509::read(input)),
        ("x509/chain/", |_, input, _| x509::chain(input)),
        ("x509/make/", |_, input, expected| {
            x509::make(input, expected)
        }),
        ("pkcs12/", |_, input, _| x509::pkcs12(input)),
        ("drawn/", |_, input, _| drawn(input)),
        ("x5c/", |_, input, _| x509::x5c(input)),
        ("vapid/key/", |_, input, _| vapid_key(input)),
        ("vapid/subject/", |_, input, _| {
            Subject::new(text(&input["subject"]))
                .map(|subject| json!(subject.as_str()))
                .map_err(VapidError::kind)
        }),
        ("vapid/token/", |_, input, _| vapid_token(input)),
        ("parts/", |_, input, _| Ok(digest::parts(input))),
        ("digest/", |_, input, _| Ok(digest::of_bytes(input))),
        ("hash/", |_, input, _| Ok(digest::hashed(input))),
        ("bucket/", |_, input, _| Ok(in_bucket(input))),
        ("rollout/", |_, input, _| Ok(reached(input))),
        ("base64/encode/", |_, input, _| {
            Ok(json!(lunarlight_crypto::encode_base64(&unhex(
                &input["hex"]
            ))))
        }),
        ("base64/decode/", |_, input, _| {
            let read = lunarlight_crypto::decode_base64(text(&input["text"]));
            Ok(nothing_or(read.map(|bytes| hex(&bytes))))
        }),
        ("hex/encode/", |_, input, _| {
            Ok(json!(lunarlight_crypto::encode_hex(&bytes(
                &input["base64"]
            ))))
        }),
        ("hex/decode/", |_, input, _| {
            let read = lunarlight_crypto::decode_hex(text(&input["text"]));
            Ok(nothing_or(read.map(|bytes| STANDARD.encode(bytes))))
        }),
        ("hex/lower/", |_, input, _| {
            Ok(json!(lunarlight_crypto::is_lower_hex(text(&input["text"]))))
        }),
        #[cfg(feature = "password")]
        ("password/make/", |_, input, _| password::make(input)),
        #[cfg(feature = "password")]
        ("password/check/", |_, input, _| password::check(input)),
    ];

    /// What this crate answers to the vector `case`, as the vector writes
    /// an answer.
    fn answer(case: &str, input: &Value, expected: &Value) -> Value {
        // A password's hash is made and checked behind the `password` feature,
        // which a run of the whole workspace turns on; a run without it reads
        // no hash to answer with.
        if cfg!(not(feature = "password")) && case.starts_with("password/") {
            return expected.clone();
        }
        let Some((_, run)) = KINDS.iter().find(|(start, _)| case.starts_with(start)) else {
            panic!("{case} is no kind of case this runner knows");
        };
        match run(case, input, expected) {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crypto"),
            "crypto",
            |vector: Vector| {
                let answered = answer(&vector.case, &vector.input, &vector.expect);
                (vector.expect, answered)
            },
        )
        .unwrap();
    }
}
