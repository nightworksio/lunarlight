// A token's parts, written and read one way.
//
// A token is eight parts of URL-safe ASCII joined by `.`:
// `llt1.<key id>.<purpose>.<issued>.<expires>.<nonce>.<subject>.<signature>`. Every part has one
// spelling, so a token has one hash: a number has no leading zero, and a base64url part has no
// padding and no bit set past its last byte. The first part starts with `llt` so that a secret
// scanner finds a token, and is joined to the key id by a `.`, not a `_`: a key id may start with
// `_`, and no part holds a `.`.

import { type Bytes, longerThan, textOf, utf8 } from '@nightworksio/lunarlight-bytes';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-crypto';

import {
    LABEL,
    MOST_LIFE,
    MOST_SUBJECT_BYTES,
    MOST_TOKEN_BYTES,
    NONCE_BYTES,
    TOKEN_VERSION,
    VERSION_PREFIX,
} from './bounds.ts';
import { TokenError } from './error.ts';

/** A key id or a purpose. */
const NAME = /^[A-Za-z0-9_-]{1,64}$/;

/** `VERSION_PREFIX` and digits, as the first part of a token of any version is written. */
const VERSIONED = new RegExp(`^${VERSION_PREFIX}[0-9]+$`);

/** A second in decimal, with no sign and no leading zero, of at most eleven digits. */
const SECOND = /^(?:0|[1-9]\d{0,10})$/;

/** The eight parts a token is written in, between its dots. */
type Fields = [
    version: string,
    keyId: string,
    purpose: string,
    issued: string,
    expires: string,
    nonce: string,
    subject: string,
    signature: string,
];

/** The parts of a token that was read, before anything it says is believed. */
export interface Parts {
    /** The id of the key it is signed under. */
    readonly keyId: string;
    /** What it is for. */
    readonly purpose: string;
    /** When it was issued, in seconds since 1970. */
    readonly issued: number;
    /** When it expires, in seconds since 1970. */
    readonly expires: number;
    /** The caller's subject, where it has one. */
    readonly subject: string | undefined;
    /** The token up to its last `.`, which the signature is made over after `LABEL`. */
    readonly signed: string;
    /** The signature's bytes. */
    readonly signature: Bytes;
}

/**
 * The parts of `token`; refused as `unknown_version` where its first part is `VERSION_PREFIX` and
 * digits other than `TOKEN_VERSION`'s, and as `malformed` where it is no token of this form.
 */
export function read(token: string): Parts {
    if (longerThan(token, MOST_TOKEN_BYTES)) {
        throw new TokenError('malformed');
    }
    const parts = token.split('.');
    // A text split holds one part at least.
    const [version] = parts as [string, ...string[]];
    if (version !== TOKEN_VERSION) {
        throw new TokenError(VERSIONED.test(version) ? 'unknown_version' : 'malformed');
    }
    if (!eight(parts)) {
        throw new TokenError('malformed');
    }
    const [, keyId, purpose, issuedText, expiresText, nonce, subjectText, written] = parts;
    if (!name(keyId) || !name(purpose)) {
        throw new TokenError('malformed');
    }
    const issued = second(issuedText);
    const expires = second(expiresText);
    // Both are at most eleven digits, so the difference is exact.
    if (
        issued === undefined ||
        expires === undefined ||
        expires - issued < 1 ||
        expires - issued > MOST_LIFE ||
        fromBase64url(nonce)?.length !== NONCE_BYTES
    ) {
        throw new TokenError('malformed');
    }
    const subject = subjectText === '' ? undefined : subjectOf(subjectText);
    // A signature of no bytes is no part; one of another length than its key's is read here, and
    // refused once its key is known.
    const signature = fromBase64url(written);
    if (signature === undefined || signature.length === 0) {
        throw new TokenError('malformed');
    }
    return {
        keyId,
        purpose,
        issued,
        expires,
        subject,
        signed: token.slice(0, token.lastIndexOf('.')),
        signature,
    };
}

/** The token's parts up to its signature, joined as a token writes them. */
export function unsigned(
    keyId: string,
    purpose: string,
    issued: number,
    expires: number,
    nonce: Uint8Array,
    subject: string | undefined,
): string {
    const written = subject === undefined ? '' : base64url(utf8(subject));
    return `${TOKEN_VERSION}.${keyId}.${purpose}.${issued}.${expires}.${base64url(nonce)}.${written}`;
}

/** What a token's signature is made over: `LABEL`, then `unsigned`. */
export function signed(unsigned: string): Bytes {
    return utf8(LABEL + unsigned);
}

/** Whether `text` is 1 to `MOST_NAME_BYTES` of the ASCII letters, digits, `-` and `_`. */
export function name(text: string): boolean {
    return NAME.test(text);
}

/** The second `text` writes, where it is written as a token writes one. */
function second(text: string): number | undefined {
    return SECOND.test(text) ? Number(text) : undefined;
}

/** Whether `parts` are as many as a token is written in. */
function eight(parts: string[]): parts is Fields {
    return parts.length === 8;
}

/**
 * The subject `text` writes: 1 to `MOST_SUBJECT_BYTES` bytes of UTF-8. The text is not empty, so
 * what it decodes to is a byte or more.
 */
function subjectOf(text: string): string {
    const bytes = fromBase64url(text);
    const read =
        bytes === undefined || bytes.length > MOST_SUBJECT_BYTES ? undefined : textOf(bytes);
    if (read === undefined) {
        throw new TokenError('malformed');
    }
    return read;
}

/** The instant `second` seconds after 1970. */
export function at(second: number): Date {
    return new Date(second * 1000);
}
