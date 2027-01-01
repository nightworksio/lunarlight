/**
 * The keys a signature is made and checked with, read as the Rust crate `lunarlight-crypto` reads
 * them, and the algorithms by the names JWS, HTTP Message Signatures and COSE give them.
 *
 * - {@link Jwk}, one JSON Web Key; {@link PublicKey}, read from a `SubjectPublicKeyInfo`, PKCS#1,
 *   PEM or a JWK and written back as each, and from a `COSE_Key` as a {@link CoseKey} with the
 *   algorithm it names; {@link PrivateKey}, read from PKCS#8, PKCS#1, SEC1, PEM
 *   or a JWK and held as PKCS#8; and {@link SharedKey}, the secret of an HMAC. A key that cannot be
 *   read is refused when it is made, with a {@link KeyError} that names why and never the key,
 *   which {@link CryptoError.unread} makes a crypto error. {@link Key} owns either, read once from a
 *   secret's text by the algorithm it signs under, and {@link PublicKey.raw} reads a public key
 *   from the bytes a peer hands over beside its kind. {@link Ed25519Pkcs8} reads an Ed25519 key's
 *   seed, and the public key it carries, out of whatever PKCS#8 it came in, for an implementation
 *   that imports the seed alone after {@link ED25519_PKCS8_PREFIX}, as a P-256 scalar alone is
 *   imported after {@link P256_UNPAIRED_PKCS8_PREFIX}.
 * - {@link AgreementPublicKey} and {@link AgreementPrivateKey}, the halves of an ECDH key pair on
 *   P-256, {@link AuthSecret} and {@link Subscription}, what Web Push hands a sender, the bounds
 *   of RFC 8188's coding and of a push message in it, as the crate names them, {@link readCoded},
 *   which reads a coded body's header as a {@link Coded} so that every implementation of the ports
 *   reads it alike, and {@link CryptoError}, why the adapter did not agree or seal.
 * - {@link JwkSet}, the keys an issuer publishes, which passes over a member it cannot read, and
 *   {@link Compact}, a JSON Web Signature read within bounds, with its algorithm checked, its key
 *   looked up in a set and its signature checked through the implementation of the ports a caller
 *   hands over; {@link signingInput}, {@link compact} and {@link sign} write one, and
 *   {@link jwtHeader} and {@link JwtClaims} write a JWT's header and its claims in the order the
 *   caller gives them.
 * - {@link VapidKey}, an application server's key on P-256 with the point it carries; {@link Subject}
 *   and {@link Claims}, what a VAPID token holds; {@link vapidToken}, which signs one through the
 *   implementation of the ports a caller hands over, and {@link vapidAuthorization}, the value that
 *   carries it; and {@link VapidError}, why a key, contact or token was refused.
 * - {@link Parts}, one SHA-256 of a named domain tag and a list of parts, each framed as its
 *   {@link Framing} says so that no two lists are the same bytes, and the {@link Digest} it gives,
 *   written as hex whole or half; {@link bucket}, a subject's stable bucket in an experiment, and
 *   {@link rollout}, whether a percentage rollout reaches a subject, read from one with no modulo
 *   bias.
 * - {@link Sealing}, what a value is sealed for and the {@link Cipher} it is sealed with,
 *   AES-256-GCM or ChaCha20-Poly1305, found by its name by {@link cipherNamed}, and
 *   {@link sealingInfo}, the info each cipher's key is derived with; the value is sealed by
 *   `@nightworksio/lunarlight-crypto-rustcrypto`.
 * - {@link SealingKey}, a 32-byte key of the caller's that values are sealed under with associated
 *   data, in a form whose first byte is its version, by that package too.
 * - {@link ed25519Weak}, the Ed25519 points a strict verifier refuses, of small order or not
 *   written canonically, which every implementation of the ports refuses before it is asked.
 * - {@link digestBy}, the digest of bytes by a {@link DigestHash}, SHA-1 or a SHA-2 hash by the name
 *   FIPS 180-4 gives it, found by that name in its case alone by {@link digestHashNamed}: a format
 *   that names the hash of a digest of its own maps its names onto these.
 * - The {@link Algorithm} table, with its JWS, HTTP and COSE names, ECDSA over the other curve's
 *   hash and ML-DSA among them, and RSA over SHA-1 and ML-DSA checked and never made
 *   ({@link signs}); the ECDSA signature in its two forms; base64url, standard base64 and hex, each
 *   in its one spelling, hex read in either case, and either base64 read into the caller's buffer
 *   as strictly ({@link fromBase64Into}, {@link fromBase64urlInto}); and `der`, the DER reader, with tag numbers of
 *   more than one byte, and its writers; and `pem`, the armour around DER, written and read for
 *   anything public, a private key's refused there and written from a secret into another by
 *   `armourPrivate`. Every signature is made and checked by
 *   `@nightworksio/lunarlight-crypto-rustcrypto`, as the Rust adapter is beside the core crate:
 *   this package asks WebCrypto for PBKDF2 alone, for `password`.
 * - `password`, a password's hash as other programs write and read it: Argon2id in the PHC string
 *   format, bcrypt in its modular crypt form and PBKDF2-SHA512 in Qt's, each read within bounds and
 *   written back byte for byte, made with a salt drawn from the host and checked against a
 *   password, the hash compared in constant time. PBKDF2 is Web Crypto's; Argon2id, with the
 *   BLAKE2b it hashes with, and bcrypt's Blowfish, which no platform carries, are worked out here.
 * - `x509`, an X.509 certificate read whole within bounds, and a chain of them checked through the
 *   implementation of the ports to roots the caller gives, at the moment the caller gives: each
 *   authority one by its constraints, each link signed under an algorithm the caller accepts (RSA
 *   over SHA-1 only where it says so), and a critical extension not understood refused. A JWS that
 *   carries its key's certificates in `x5c` is checked by them ({@link Compact.verifyChained}).
 *   A certificate is made there too, signed through the implementation of the ports by its own
 *   key for the names and the addresses a server is reached by (`x509.SelfSigned`), for a party
 *   that pins it rather than trusting a root, or issued by an authority the caller holds
 *   (`x509.Authority`), which refuses a name outside its name constraints, as a chain's check does
 *   (`x509.NameConstraints`); and the names a certificate bears are read each by its kind
 *   (`x509.AlternativeName`). A chain is held to its issuers' revocation lists where the caller
 *   hands them over (`x509.RevocationList`), and refused where none answers for a certificate.
 */

export {
    ALGORITHMS,
    type Algorithm,
    type Curve,
    type Hash,
    type KeyKind,
    coseOf,
    curveLength,
    curveOf,
    fits,
    fromCose,
    fromHttp,
    fromJws,
    hashOf,
    httpNameOf,
    jwsNameOf,
    keyOf,
    kindOf,
    nameOf,
    signs,
} from './algorithm.ts';
export {
    AGREEMENT_PRIVATE_LENGTH,
    AGREEMENT_PUBLIC_LENGTH,
    AUTH_LENGTH,
    AgreementPrivateKey,
    AgreementPublicKey,
    AuthSecret,
    CryptoError,
    FEWEST_RECORD_BYTES,
    type Failed,
    type Failure,
    MOST_PUSH_BYTES,
    PUSH_RECORD_SIZE,
    SALT_LENGTH,
    Subscription,
} from './agreement.ts';
export { type Coded, type Coding, readCoded } from './coded.ts';
// The spellings a key, a signature and a digest are written in, as the Rust crate hands on its
// own: each is the encoding package's.
export {
    base64,
    base64url,
    fromBase64,
    fromBase64Into,
    fromBase64url,
    fromBase64urlInto,
    fromHex,
    hex,
} from '@nightworksio/lunarlight-encoding';
export { isLowerHex } from '@nightworksio/lunarlight-bytes';
export * as der from './reading.ts';
export * as password from './password.ts';
export * as pem from './pem.ts';
export * as x509 from './x509.ts';
export { signatureFromDer, signatureToDer } from './ecdsa.ts';
export { ed25519Weak } from './ed25519.ts';
export { KeyError, type Reason } from './error.ts';
export { DIGEST_HASHES, type DigestHash, digestBy, digestHashNamed } from './hash.ts';
export { Jwk, JwkSet, Limits } from './jwk.ts';
export { Key } from './key.ts';
export { ED25519_PKCS8_PREFIX, Ed25519Pkcs8, P256_UNPAIRED_PKCS8_PREFIX } from './pkcs8.ts';
export {
    Compact,
    JwsError,
    type JwsReason,
    MOST_COMPACT_BYTES,
    MOST_SIGNATURE_BYTES,
    type Sign,
    type Verify,
    compact,
    sign,
    signingInput,
} from './jws.ts';
export { JwtClaims, jwtHeader } from './jwt.ts';
export { DIGEST_LENGTH, Digest, type Framing, Parts, bucket, rollout } from './parts.ts';
export { ED25519_SEED_LENGTH, PrivateKey, SharedKey } from './private.ts';
export {
    COSE_KEY_LIMITS,
    CoseKey,
    ED25519_LENGTH,
    FEWEST_RSA_BITS,
    ML_DSA_44_LENGTH,
    ML_DSA_65_LENGTH,
    ML_DSA_87_LENGTH,
    MOST_KEY_BYTES,
    MOST_RSA_BITS,
    MOST_RSA_BYTES,
    MOST_TEXT_BYTES,
    type Material,
    PublicKey,
} from './public.ts';
export { CIPHERS, type Cipher, type Sealing, cipherNamed, sealingInfo } from './sealing.ts';
export {
    SEALING_KEY_LENGTH,
    SEALING_KEY_PURPOSE,
    SEALING_KEY_VERSION,
    SealingKey,
} from './sealing_key.ts';
export {
    Claims,
    HEADER as VAPID_HEADER,
    LIFETIME as VAPID_LIFETIME,
    MOST_AUDIENCE_BYTES as VAPID_MOST_AUDIENCE_BYTES,
    MOST_LIFETIME as VAPID_MOST_LIFETIME,
    MOST_SUBJECT_BYTES as VAPID_MOST_SUBJECT_BYTES,
    Subject,
    VapidError,
    VapidKey,
    type VapidReason,
    vapidAuthorization,
    vapidToken,
} from './vapid.ts';
