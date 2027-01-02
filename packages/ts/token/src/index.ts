/**
 * Short signed tokens for a purpose, with an expiry, for a magic link, an invite or a consent
 * value, made and read as the Rust crate `lunarlight-token` makes and reads them: the same tokens,
 * byte for byte, the same hashes and the same refusals by the same names. A token is a JWT (RFC
 * 7519) held to RFC 8725, which any JWT library checks, given the key.
 *
 * - {@link Signing} is the one key new tokens are signed with, HMAC-SHA-256 under a shared key or
 *   Ed25519, through `crypto-rustcrypto`; {@link Keys} is every key a token is read under, by its
 *   id, so a key is rotated by signing with a new one while the old one still reads.
 * - {@link Keys.read} checks what is expected, the form, the key id, the algorithm, which is that
 *   key's, the signature, the purpose, which is the token's type, the claims, the issuer and the
 *   audience, and the times against a clock with a leeway, in that order, and reads nothing a token
 *   claims before its signature holds. Each refusal is a {@link TokenError} whose kind is the same
 *   in every language.
 * - A token used once is spent by the caller's store with one compare-and-set on its hash;
 *   {@link Claims.once} takes whether that write was the first.
 * - A {@link Token} never prints and leaves through `expose`; its owner keeps a {@link Hash}.
 * - {@link Codes} mints one-time codes of `DIGITS` digits under a shared key and keeps each as a
 *   {@link KeptCode}, the HMAC of its purpose, its subject and its digits, which
 *   {@link Codes.holds} checks a presented code against in constant time. The caller counts the
 *   tries.
 * - {@link Totp} is TOTP (RFC 6238), the code an authenticator app shows: a secret drawn as
 *   `TOTP_SECRET_BYTES` bytes and shown in base32, whose {@link Totp.check} answers the step a code
 *   of `TOTP_DIGITS` digits holds at, so the caller takes each code once.
 */

export {
    ED25519_BYTES,
    FEWEST_DIGITS,
    FEWEST_KEY_BYTES,
    HASH_PREFIX,
    HMAC_BYTES,
    JTI_BYTES,
    LEEWAY,
    MOST_DIGITS,
    MOST_LIFE,
    MOST_NAME_BYTES,
    MOST_SECOND,
    MOST_SUBJECT_BYTES,
    MOST_TOKEN_BYTES,
    RANDOM_BYTES,
    STANDARD_TYPES,
    TOTP_DIGITS,
    TOTP_FEWEST_SECRET_BYTES,
    MOST_TOTP_DIGITS,
    MOST_TOTP_SECRET_BYTES,
    MOST_TOTP_STEP,
    TOTP_SECRET_BYTES,
    TOTP_STEP,
    TOTP_WINDOW,
    TYPE_SUFFIX,
} from './bounds.ts';
export {
    CODE_LABEL,
    Code,
    Codes,
    DIGITS,
    DRAWN_BYTES,
    KEPT_PREFIX,
    KeptCode,
    MOST_DRAWS,
    type MintedCode,
} from './code.ts';
export { type Module, VERSION, requireWasm, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export { KINDS, type Kind, TokenError, refused, says } from './error.ts';
export { Hash } from './hash.ts';
export { Claims, type Expect, Keys, type Spend } from './keys.ts';
export { type Mint, type Minted, Signing } from './signing.ts';
export { Token } from './token.ts';
export { Totp } from './totp.ts';
