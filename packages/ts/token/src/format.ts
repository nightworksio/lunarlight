// What a token is written as, and what of one is read.
//
// A token is a JWT (RFC 7519), signed in the compact form of `crypto`'s JWS, which reads and writes
// it. What is here is what its header and its claims say, held to RFC 8725: the type that names its
// purpose, the times and the bounds of each.

import { isList, longerThan, lower, wellFormed } from '@nightworksio/lunarlight-shared';

import {
    MOST_LIFE,
    MOST_SECOND,
    MOST_SUBJECT_BYTES,
    STANDARD_TYPES,
    TYPE_SUFFIX,
} from './bounds.ts';
import { TokenError } from './error.ts';

/** A key id or a purpose. */
const NAME = /^[A-Za-z0-9_-]{1,64}$/;

/** What a token claims, read once its signature holds. */
export interface Said {
    /** Who issued it, its `iss`, where it says. */
    readonly issuer: string | undefined;
    /** The caller's subject, its `sub`, where it has one. */
    readonly subject: string | undefined;
    /** Whom it is for, its `aud`, where it says. */
    readonly audiences: readonly string[] | undefined;
    /** When it was issued, its `iat`, in seconds since 1970. */
    readonly issued: number;
    /** When it expires, its `exp`, in seconds since 1970. */
    readonly expires: number;
    /** From when it is valid: when it was issued, or its `nbf` where that is later. */
    readonly begins: number;
}

/** A JSON object that was read: none of the names asked of it here is one every object has. */
type Claimed = Readonly<Record<string, unknown>>;

/**
 * What `claims` say of a token. A claim that is not known here is passed over, as RFC 7519 has it
 * (section 4).
 *
 * Refused as `malformed` where they are not those of a token: with no `iat`, `exp` or `jti`, with a
 * life of less than a second or more than `MOST_LIFE`, or with a claim that is not of its kind or
 * not within its bounds.
 */
export function said(claims: Claimed): Said {
    const issued = second(claims, 'iat') ?? malformed();
    const expires = second(claims, 'exp') ?? malformed();
    // Both are at most eleven digits, so the difference is exact.
    const lasts = expires - issued;
    if (lasts < 1 || lasts > MOST_LIFE || text(claims, 'jti') === undefined) {
        malformed();
    }
    const listed = claims['aud'];
    return {
        issuer: text(claims, 'iss'),
        subject: text(claims, 'sub'),
        audiences: isList(listed) ? listed.map(written) : one(text(claims, 'aud')),
        issued,
        expires,
        begins: Math.max(second(claims, 'nbf') ?? issued, issued),
    };
}

/**
 * Whether a token for `audiences` is for `audience`, or for nobody by name where the reader names
 * none. A token that says whom it is for is for nobody else (RFC 7519, section 4.1.3), so a reader
 * that does not say who it is takes none that does.
 */
export function isFor(audiences: readonly string[] | undefined, audience?: string): boolean {
    return audiences === undefined || audience === undefined
        ? audiences === audience
        : audiences.includes(audience);
}

/** The `typ` of a token for `purpose`. */
export function typ(purpose: string): string {
    return purpose + TYPE_SUFFIX;
}

/** Whether `text` is 1 to `MOST_NAME_BYTES` of the ASCII letters, digits, `-` and `_`. */
export function name(text: string): boolean {
    return NAME.test(text);
}

/** Whether `text` is a purpose a token is for: a name, and none of `STANDARD_TYPES` in any case. */
export function purposed(text: string): boolean {
    return name(text) && !STANDARD_TYPES.includes(lower(text));
}

/**
 * Whether `text` is 1 to `MOST_SUBJECT_BYTES` bytes, as each text a token claims is. A text is one as
 * Rust holds it, and Rust holds no half of a character, so one that has a half is none.
 */
export function carried(text: string): boolean {
    return text !== '' && !longerThan(text, MOST_SUBJECT_BYTES) && wellFormed(text) === text;
}

/** The instant `second` seconds after 1970. */
export function at(second: number): Date {
    return new Date(second * 1000);
}

/** The claim `name`, where it is there, as a text a token carries. */
function text(claims: Claimed, name: string): string | undefined {
    const value = claims[name];
    return value === undefined ? undefined : written(value);
}

/** `text` alone in a list, where there is one. */
function one(text: string | undefined): string[] | undefined {
    return text === undefined ? undefined : [text];
}

/** `value`, where it is a text a token carries. */
function written(value: unknown): string {
    return typeof value === 'string' && carried(value) ? value : malformed();
}

/**
 * The claim `name`, where it is there, as whole seconds since 1970, at most `MOST_SECOND`. A number
 * is judged by its value and not by how it is written, as RFC 7519's `NumericDate` allows: `1.0` and
 * `1e9` are whole.
 */
function second(claims: Claimed, name: string): number | undefined {
    const value = claims[name];
    if (value === undefined) {
        return undefined;
    }
    return typeof value === 'number' &&
        Number.isInteger(value) &&
        value >= 0 &&
        value <= MOST_SECOND
        ? value
        : malformed();
}

function malformed(): never {
    throw new TokenError('malformed');
}
