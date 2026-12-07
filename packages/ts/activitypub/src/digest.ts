// A body's digest, as the `Digest` header of RFC 3230 writes it and as the `Content-Digest` of
// RFC 9530 does, written and checked as `lunarlight-signature` writes and checks them.

import { type Bytes, base64, fromBase64, lower, same, utf8 } from '@nightworksio/lunarlight-bytes';

import { type Reason } from './error.ts';
import { type Dictionary, StructuredError, dictionary } from '@nightworksio/lunarlight-http';

/** An algorithm a digest an attacker may choose the body of is checked by: its key, and WebCrypto's name. */
const HASHES = { 'sha-256': 'SHA-256', 'sha-512': 'SHA-512' } as const;

/** A digest's algorithm, by its key in `Content-Digest`. */
export type Hash = keyof typeof HASHES;

/** Why a digest does not name a body. */
export type Unnamed = Extract<Reason, `digest_${string}`>;

/** The digest of `body` by `hash`. */
export async function digest(hash: Hash, body: Bytes): Promise<Bytes> {
    return new Uint8Array(await crypto.subtle.digest(HASHES[hash], body));
}

/** The `Digest` header naming `body` by `hash`, such as `SHA-256=…`. */
export async function digestField(hash: Hash, body: Bytes): Promise<string> {
    return `${hash.toUpperCase()}=${base64(await digest(hash, body))}`;
}

/** The `Content-Digest` header naming `body` by `hash`, such as `sha-256=:…:`. */
export async function contentDigestField(hash: Hash, body: Bytes): Promise<string> {
    return `${hash}=:${base64(await digest(hash, body))}:`;
}

/**
 * Why the `Digest` header `field`, all its lines joined by `, `, does not name `body`, or nothing
 * where it does: it holds at most `most` bytes, at least one digest by an algorithm that is checked,
 * whose name is read in any case, and every such digest is the body's.
 */
export async function checkDigest(
    field: string,
    body: Bytes,
    most: number,
): Promise<Unnamed | undefined> {
    if (utf8(field).length > most) {
        return 'digest_too_long';
    }
    let checked = false;
    for (const entry of field.split(',')) {
        const trimmed = entry.replace(/^[ \t]+|[ \t]+$/g, '');
        const at = trimmed.indexOf('=');
        if (at < 0) {
            return 'digest_malformed';
        }
        const hash = lower(trimmed.slice(0, at));
        if (Object.hasOwn(HASHES, hash)) {
            const wrong = await differs(hash as Hash, fromBase64(trimmed.slice(at + 1)), body);
            if (wrong !== undefined) {
                return wrong;
            }
            checked = true;
        }
    }
    return checked ? undefined : 'digest_unknown';
}

/**
 * Why the `Content-Digest` header `field`, all its lines joined by `, `, does not name `body`, or
 * nothing where it does: it is a dictionary of at most `most` bytes, with at least one digest by an
 * algorithm that is checked, and every such digest is the body's.
 */
export async function checkContentDigest(
    field: string,
    body: Bytes,
    most: number,
): Promise<Unnamed | undefined> {
    if (utf8(field).length > most) {
        return 'digest_too_long';
    }
    let members: Dictionary;
    try {
        members = dictionary(field);
    } catch (error) {
        if (error instanceof StructuredError) {
            return 'digest_malformed';
        }
        throw error;
    }
    let checked = false;
    for (const [key, member] of members) {
        if (Object.hasOwn(HASHES, key)) {
            const bytes =
                'bare' in member && member.bare.kind === 'bytes'
                    ? Uint8Array.from(member.bare.value)
                    : undefined;
            const wrong = await differs(key as Hash, bytes, body);
            if (wrong !== undefined) {
                return wrong;
            }
            checked = true;
        }
    }
    return checked ? undefined : 'digest_unknown';
}

/** Why `written`, a digest by `hash` or nothing where it cannot be read, is not `body`'s. */
async function differs(
    hash: Hash,
    written: Bytes | undefined,
    body: Bytes,
): Promise<Unnamed | undefined> {
    if (written === undefined) {
        return 'digest_malformed';
    }
    return same(written, await digest(hash, body)) ? undefined : 'digest_mismatch';
}
