// A body's digest, as the `Digest` header of RFC 3230 writes it and as the `Content-Digest` of
// RFC 9530 does, written and checked as `lunarlight-signature` writes and checks them.

import {
    type Bytes,
    longerThan,
    lower,
    same,
    trimmed,
    upper,
} from '@nightworksio/lunarlight-shared';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';

import { type DigestHash, digestBy } from '@nightworksio/lunarlight-crypto';
import { type Dictionary, dictionary } from '@nightworksio/lunarlight-http';

import type { Unnamed } from './error.ts';
import * as messages from './signature.ts';

/** An algorithm a digest an attacker may choose the body of is checked by: its key, and WebCrypto's name. */
const HASHES: Readonly<Record<'sha-256' | 'sha-512', DigestHash>> = {
    'sha-256': 'SHA-256',
    'sha-512': 'SHA-512',
};

/** A digest's algorithm, by its key in `Content-Digest`. */
export type Hash = keyof typeof HASHES;

/** A digest that is not in its form. */
const malformed = (): Unnamed => ({
    reason: 'digest_malformed',
    message: messages.digestMalformed(),
});

/** Digests none of which is by an algorithm that is checked. */
const unknown = (): Unnamed => ({ reason: 'digest_unknown', message: messages.digestUnknown() });

/** A field of digests longer than the `most` bytes read. */
const tooLong = (most: number): Unnamed => ({
    reason: 'digest_too_long',
    message: messages.digestTooLong(most),
});

/** The digest of `body` by `hash`. */
export function digest(hash: Hash, body: Bytes): Promise<Bytes> {
    return digestBy(HASHES[hash], body);
}

/** The `Digest` header naming `body` by `hash`, such as `SHA-256=…`. */
export async function digestField(hash: Hash, body: Bytes): Promise<string> {
    return `${upper(hash)}=${base64(await digest(hash, body))}`;
}

/** The `Content-Digest` field naming `body` by `hash`, such as `sha-256=:…:`. */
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
    if (longerThan(field, most)) {
        return tooLong(most);
    }
    let checked = false;
    for (const written of field.split(',')) {
        const entry = trimmed(written, ' \t');
        const at = entry.indexOf('=');
        if (at < 0) {
            return malformed();
        }
        const hash = lower(entry.slice(0, at));
        if (Object.hasOwn(HASHES, hash)) {
            const wrong = await differs(hash as Hash, fromBase64(entry.slice(at + 1)), body);
            if (wrong !== undefined) {
                return wrong;
            }
            checked = true;
        }
    }
    return checked ? undefined : unknown();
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
    if (longerThan(field, most)) {
        return tooLong(most);
    }
    let members: Dictionary;
    try {
        members = dictionary(field);
    } catch {
        // A dictionary is read whole or refused with a `StructuredError`, and nothing else.
        return malformed();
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
    return checked ? undefined : unknown();
}

/** Why `written`, a digest by `hash` or nothing where it cannot be read, is not `body`'s. */
async function differs(
    hash: Hash,
    written: Bytes | undefined,
    body: Bytes,
): Promise<Unnamed | undefined> {
    if (written === undefined) {
        return malformed();
    }
    return same(written, await digest(hash, body))
        ? undefined
        : { reason: 'digest_mismatch', message: messages.digestMismatch(hash) };
}
