// Base64url without padding (RFC 4648, section 5), which a JWT, a JWK and a PKCE verifier are
// written in.

import { type Bytes, base64, fromBase64 } from '@nightworksio/lunarlight-bytes';

import { written } from './encoding.ts';

/** `bytes` in base64url without padding. */
export function base64url(bytes: Uint8Array): string {
    return base64(bytes, false).replaceAll('+', '-').replaceAll('/', '_');
}

/**
 * The bytes `text` writes, or nothing where it is not base64url without padding as an encoder
 * writes it: no other character, no length a byte cannot end at, and no bit left over set. A token
 * or a key with two spellings is two to whatever remembers the ones it has seen.
 */
export function fromBase64url(text: string): Bytes | undefined {
    if (!/^[A-Za-z0-9_-]*$/.test(text)) {
        return undefined;
    }
    const standard = text.replaceAll('-', '+').replaceAll('_', '/');
    // A length a byte cannot end at is padded to one Base64 refuses.
    return fromBase64(standard.padEnd(Math.ceil(standard.length / 4) * 4, '='));
}

/**
 * The bytes `text` writes in base64url without padding, written at the start of `into`, and how
 * many there are, as the Rust crate's `decode_base64url_into` reads them: `undefined` where
 * {@link fromBase64url} reads nothing, or where the bytes do not fit. A buffer of exactly their
 * length is enough. Where the answer is `undefined`, `into` may hold part of the bytes, so nothing
 * is read from it then.
 */
export function fromBase64urlInto(text: string, into: Uint8Array): number | undefined {
    return written(fromBase64url(text), into);
}
