// Base64url without padding (RFC 4648, section 5), which a JWT, a JWK and a PKCE verifier are
// written in.

import { type Bytes, base64, fromBase64 } from '@nightworksio/lunarlight-bytes';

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
