/**
 * The keys a signature is made and checked with, read as the Rust crate `lunarlight-crypto` reads
 * them, and the algorithms by the names JWS and HTTP Message Signatures give them.
 *
 * - {@link Jwk}, one JSON Web Key; {@link PublicKey}, read from a `SubjectPublicKeyInfo`, PKCS#1,
 *   PEM or a JWK and written back as each; {@link PrivateKey}, read from PKCS#8, PKCS#1, SEC1, PEM
 *   or a JWK and held as PKCS#8; and {@link SharedKey}, the secret of an HMAC. A key that cannot be
 *   read is refused when it is made, with a {@link KeyError} that names why and never the key.
 * - The {@link Algorithm} table, the ECDSA signature in its two forms, base64url in its one
 *   spelling, and Ed25519 signed and verified with WebCrypto as strictly as Rust checks it.
 */

export {
    ALGORITHMS,
    type Algorithm,
    type Curve,
    type Hash,
    type KeyKind,
    curveLength,
    curveOf,
    fits,
    fromHttp,
    fromJws,
    hashOf,
    httpNameOf,
    jwsNameOf,
    keyOf,
    kindOf,
} from './algorithm.ts';
export { base64url, fromBase64url } from './base64url.ts';
export { signatureFromDer, signatureToDer } from './ecdsa.ts';
export { ed25519Signed, ed25519Verifies, ed25519Weak } from './ed25519.ts';
export { KeyError, type Reason } from './error.ts';
export { Jwk } from './jwk.ts';
export { ED25519_SEED_LENGTH, PrivateKey, SharedKey } from './private.ts';
export {
    ED25519_LENGTH,
    FEWEST_RSA_BITS,
    MOST_KEY_BYTES,
    MOST_RSA_BITS,
    MOST_RSA_BYTES,
    MOST_TEXT_BYTES,
    type Material,
    PublicKey,
} from './public.ts';
