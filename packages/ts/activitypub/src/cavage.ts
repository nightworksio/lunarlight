// The `Signature` header of the draft RFC 9421 came of, `draft-cavage-http-signatures`, read,
// demanded of and written as `lunarlight-signature`'s `cavage` does: one header of `keyId`,
// `algorithm`, `headers`, `signature`, `created` and `expires`, made over a signing string of the
// request's method and path and the headers it names.

import {
    type Bytes,
    longerThan,
    lower,
    LATEST_TIMESTAMP,
    trimmed,
    trimmedEnd,
    trimmedWhite,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { type Headers, headerValues, split } from '@nightworksio/lunarlight-http';
import type { Message } from '@nightworksio/lunarlight-said';
import { Url } from '@nightworksio/lunarlight-url';

import { rfc2822 } from './date.ts';
import { ActivityPubError, refused } from './error.ts';
import * as messages from './signature.ts';

/** Why a signature shown with a request is refused before, or instead of, its bytes being checked. */
export type Refusal =
    | 'unsigned'
    | 'too_long'
    | 'malformed'
    | 'algorithm'
    | 'too_many'
    | 'component'
    | 'nothing'
    | 'key_id'
    | 'missing'
    | 'broken'
    | 'target'
    | 'legacy'
    | 'uncovered'
    | 'undated'
    | 'early'
    | 'expired'
    | 'stale';

/** The error of a signature refused for `kind`, as `lunarlight-signature` says it in `message`. */
export function refusal(kind: Refusal, message: Message): ActivityPubError {
    return ActivityPubError.signature(kind, message);
}

/** A name the draft's registry gives an algorithm, and whether it says which algorithm it is. */
const NAMED = { hs2019: false, 'rsa-sha256': true, 'hmac-sha256': true, 'ecdsa-sha256': true };

/** A name the draft's registry gives an algorithm. */
export type Named = keyof typeof NAMED;

/** A time of the signature: as it is written, which is what is signed, and when that is. */
interface Stamp {
    readonly written: string;
    readonly at: number;
}

/** The request a signature is made over: its method, its target URI and its headers. */
export interface Target {
    readonly method: string;
    readonly target: string;
    readonly headers: Headers;
}

/** How much of a `Signature` header a receiver reads: its bytes, and the names it covers. */
export interface Bounds {
    readonly most: number;
    readonly covered: number;
}

/** 8192 bytes, covering 16 names. */
export const BOUNDS: Bounds = { most: 8192, covered: 16 };

/** What one signature says of itself, and its bytes. */
export class Presented {
    readonly keyId: string;
    readonly algorithm: Named | undefined;
    /** The names covered, in order and in lower case. */
    readonly covered: readonly string[];
    readonly signature: Bytes;
    readonly #created: Stamp | undefined;
    readonly #expires: Stamp | undefined;

    constructor(
        keyId: string,
        algorithm: Named | undefined,
        covered: readonly string[],
        signature: Bytes,
        created?: Stamp,
        expires?: Stamp,
    ) {
        this.keyId = keyId;
        this.algorithm = algorithm;
        this.covered = covered;
        this.signature = signature;
        this.#created = created;
        this.#expires = expires;
    }

    /** The signature the `Signature` header of `headers` carries, read within `bounds`. */
    static find(headers: Headers, bounds: Bounds): Presented {
        const lines = headerValues(headers, 'signature');
        const [line] = lines;
        if (line === undefined) {
            throw refusal('unsigned', messages.draftUnsigned());
        }
        if (lines.length > 1) {
            throw refusal('malformed', messages.draftMalformed('signature'));
        }
        return read(line, bounds);
    }

    covers(name: string): boolean {
        return this.covered.includes(name);
    }

    /** The bytes the key signs: a line of `name: value` for each name covered, in order. */
    signingString(request: Target): string {
        return signingString(this.covered, this.algorithm, request, this.#created, this.#expires);
    }

    /**
     * The signature as it meets what is demanded of it for `request` at `now`, in milliseconds
     * since 1970, which alone can be verified: it covers `covered`, was not made later than now and
     * has not expired, within `skew`, and was signed no longer ago than `skew` and `longest`. When
     * it was signed is its `created` where it covers `(created)`, and the request's `Date` where it
     * covers that. A signature checked before it meets what is demanded of it may hold for a
     * request it was never meant for, or for one long gone.
     */
    meets(
        covered: readonly string[],
        skew: number,
        longest: number,
        request: Target,
        now: number,
    ): Met {
        const left = covered.find((name) => !this.covers(name));
        if (left !== undefined) {
            throw refusal('uncovered', messages.refusedUncovered(left));
        }
        const created = this.#created?.at;
        const expires = this.#expires?.at;
        if (created !== undefined && created > now + skew) {
            throw refusal('early', messages.refusedEarly());
        }
        if (expires !== undefined && expires < now - skew) {
            throw refusal('expired', messages.refusedExpired());
        }
        let signed: number | undefined;
        if (this.covers('(created)')) {
            signed = created;
        } else if (this.covers('date')) {
            signed = dated(request.headers);
        }
        if (signed === undefined) {
            throw refusal('undated', messages.draftUndated());
        }
        if (signed > now + skew) {
            throw refusal('early', messages.refusedEarly());
        }
        if (Math.max(now - signed - skew, 0) > longest) {
            throw refusal('stale', messages.draftStale());
        }
        return new Met(this);
    }
}

/** Whether `signature` is a key's signature of `message`. */
type Verifies = (message: Bytes, signature: Bytes) => Promise<boolean>;

/**
 * A signature that meets what its receiver demands of it, still to be verified. Only
 * {@link Presented.meets} makes one, so a signature is checked only once it covers what its
 * receiver demands and is live.
 */
class Met {
    /** The signature that meets the demands. */
    readonly presented: Presented;

    constructor(presented: Presented) {
        this.presented = presented;
    }

    /**
     * Nothing where `verifies` holds the signature over `request`'s signing string; a signature
     * that does not hold is refused as forged, so no caller takes it by leaving an answer unread.
     */
    async verify(verifies: Verifies, request: Target): Promise<void> {
        const string = this.presented.signingString(request);
        if (!(await verifies(utf8(string), this.presented.signature))) {
            throw refused('forged');
        }
    }
}

export type { Met };

/** When the `Date` header of `headers` says the request was made. */
function dated(headers: Headers): number {
    const [written] = headerValues(headers, 'date');
    if (written === undefined) {
        throw refusal('missing', messages.draftMissing('date'));
    }
    const at = rfc2822(trimmedWhite(written));
    if (at === undefined) {
        throw refusal('malformed', messages.draftMalformed('date'));
    }
    return at;
}

/** The white space around a parameter and a header's value. */
const SPACE = ' \t';

/** The signature `value` writes, read within `bounds`. */
function read(value: string, bounds: Bounds): Presented {
    if (longerThan(value, bounds.most)) {
        throw refusal('too_long', messages.draftTooLong(bounds.most));
    }
    const parameters = parametersOf(value);
    if (parameters === undefined) {
        throw refusal('malformed', messages.draftMalformed('signature'));
    }
    const keyId = parameters.get('keyId');
    const written = parameters.get('signature');
    const signature = written === undefined ? undefined : fromBase64(written);
    if (keyId === undefined || keyId === '' || signature === undefined || signature.length === 0) {
        throw refusal('malformed', messages.draftMalformed('signature'));
    }
    const name = parameters.get('algorithm');
    if (name !== undefined && !Object.hasOwn(NAMED, name)) {
        throw refusal('algorithm', messages.draftAlgorithm());
    }
    const created = stamp(parameters.get('created'));
    const expires = stamp(parameters.get('expires'));
    const unnamed = created === undefined ? 'date' : '(created)';
    const names = (parameters.get('headers') ?? unnamed).split(' ').filter((one) => one !== '');
    if (names.length > bounds.covered) {
        throw refusal('too_many', messages.draftTooMany(bounds.covered));
    }
    const covered = names.map((one) => lower(one));
    if (covered.length === 0) {
        throw refusal('nothing', messages.draftNothing());
    }
    covered.forEach(coveredOf);
    return new Presented(keyId, name as Named | undefined, covered, signature, created, expires);
}

/** The time `written` says, where it is given: seconds since 1970, with or without a fraction. */
function stamp(written: string | undefined): Stamp | undefined {
    if (written === undefined) {
        return undefined;
    }
    if (!/^\d+(?:\.\d+)?$/.test(written)) {
        throw refusal('malformed', messages.draftMalformed('signature'));
    }
    const seconds = Number.parseInt(written, 10);
    // The range of a moment, as the Rust crate holds one.
    if (seconds > LATEST_TIMESTAMP) {
        throw refusal('malformed', messages.draftMalformed('signature'));
    }
    return { written, at: seconds * 1000 };
}

/** The parameters of `header`, each a name and its value without its quotes; nothing where it is not a list of them, or names one twice. */
function parametersOf(header: string): Map<string, string> | undefined {
    const found = new Map<string, string>();
    // The header's end holds no space, so trimming what is left of it trims its start alone.
    let rest = trimmed(header, SPACE);
    while (rest !== '') {
        const at = rest.indexOf('=');
        // Without an `=`, the key is empty, which is no key.
        const key = trimmedEnd(rest.slice(0, Math.max(at, 0)), SPACE);
        if (!/^[a-zA-Z0-9]+$/.test(key) || found.has(key)) {
            return undefined;
        }
        const read = valueOf(trimmed(rest.slice(at + 1), SPACE));
        if (read === undefined) {
            return undefined;
        }
        found.set(key, read.value);
        rest = trimmed(read.after, SPACE);
        if (rest.startsWith(',')) {
            rest = trimmed(rest.slice(1), SPACE);
        } else if (rest !== '') {
            return undefined;
        }
    }
    // A header of no parameters names no key, which is refused as one without.
    return found;
}

/**
 * The value of a parameter at the start of `text`, quoted or a token, and what follows it; nothing
 * where it is neither.
 */
function valueOf(text: string): { value: string; after: string } | undefined {
    if (text.startsWith('"')) {
        // A value never closed leaves its opening quote after it, which nothing reads on from.
        const close = text.indexOf('"', 1);
        return { value: text.slice(1, close), after: text.slice(close + 1) };
    }
    const end = text.includes(',') ? text.indexOf(',') : text.length;
    const value = trimmedEnd(text.slice(0, end), SPACE);
    return value === '' || /["= \t]/.test(value) ? undefined : { value, after: text.slice(end) };
}

/** What `name` names: one of the three in parentheses, or a header by its name. */
function coveredOf(name: string): void {
    if (['(request-target)', '(created)', '(expires)'].includes(name)) {
        return;
    }
    if (name.startsWith('(')) {
        throw refusal('component', messages.draftComponent());
    }
    if (!/^[a-z0-9!#$%&'*+\-.^_`|~]+$/.test(name)) {
        throw refusal('malformed', messages.draftMalformed('signature'));
    }
}

/** The signing string of `request` for a signature covering `covered`. */
export function signingString(
    covered: readonly string[],
    algorithm: Named | undefined,
    request: Target,
    created?: Stamp,
    expires?: Stamp,
): string {
    if (covered.length === 0) {
        throw refusal('nothing', messages.draftNothing());
    }
    const legacy = algorithm !== undefined && NAMED[algorithm];
    const lines = covered.map((name) => {
        const stamped = (given: Stamp | undefined): string => {
            if (legacy) {
                throw refusal('legacy', messages.draftLegacy());
            }
            if (given === undefined) {
                throw refusal('missing', messages.draftMissing(name));
            }
            return given.written;
        };
        coveredOf(name);
        let value: string;
        switch (name) {
            case '(request-target)':
                value = requestTarget(request);
                break;
            case '(created)':
                value = stamped(created);
                break;
            case '(expires)':
                value = stamped(expires);
                break;
            default:
                value = joined(request.headers, name);
        }
        if (/[\r\n]/.test(value)) {
            throw refusal('broken', messages.draftBroken(name));
        }
        return `${name}: ${value}`;
    });
    return lines.join('\n');
}

/** The value `(request-target)` covers: the method in lower case, a space, and the path and the query as they were sent. */
function requestTarget(request: Target): string {
    const parts = split(request.target);
    const { scheme, authority } = parts;
    if (
        scheme === undefined ||
        authority === undefined ||
        !/^[a-zA-Z][a-zA-Z0-9+\-.]*$/.test(scheme) ||
        authority.includes('@') ||
        // An empty authority is an empty opaque host to the URL Standard, and names none here.
        authority === '' ||
        !isAuthority(scheme, authority)
    ) {
        throw refusal('target', messages.target());
    }
    const path = parts.path === '' ? '/' : parts.path;
    const query = parts.query === undefined ? '' : `?${parts.query}`;
    return `${lower(request.method)} ${path}${query}`;
}

/**
 * Whether `authority`, a target's host and its port, is one the URL Standard reads where the scheme
 * is `scheme`, as the crate reads it by `lunarlight-url`: a domain or an address where the scheme is
 * special, and an opaque host where it is not, then a port of digits up to 65535 where it names one.
 * `https://not a host/` names none.
 */
function isAuthority(scheme: string, authority: string): boolean {
    // The platform drops a tab or a line break anywhere in a URL, where the host parser refuses one.
    if (/[\t\n\r]/.test(authority)) {
        return false;
    }
    try {
        // A `\` ends a special URL's host as a `/` does, so a host that holds one leaves a path behind.
        return Url.parse(`${scheme}://${authority}/`).path() === '/';
    } catch {
        // `Url.parse` throws a `UrlError` alone, for what is no URL.
        return false;
    }
}

/** Every value of the header `name`, each trimmed and with its folded lines made one, joined by `, `. */
function joined(headers: Headers, name: string): string {
    const values = headerValues(headers, name).map((value) => unfolded(trimmed(value, SPACE)));
    if (values.length === 0) {
        throw refusal('missing', messages.draftMissing(name));
    }
    return values.join(', ');
}

/** `value` with each line break that space follows, and the space around it, made one space. */
export function unfolded(value: string): string {
    let out = '';
    let rest = value;
    for (;;) {
        const fold = /\r?\n|\r/.exec(rest);
        if (fold === null) {
            return out + rest;
        }
        const next = rest.slice(fold.index + fold[0].length);
        if (fold[0] === '\r' || !/^[ \t]/.test(next)) {
            return out + rest;
        }
        out += `${trimmedEnd(rest.slice(0, fold.index), SPACE)} `;
        // The value's end holds no space, so this trims the start of what follows the fold.
        rest = trimmed(next, SPACE);
    }
}

/**
 * The `Signature` header of a signature by `keyId` named `algorithm`, covering `covered`, up to its
 * bytes, which `signed` adds once they are made: so a key id that cannot be written in a header is
 * refused before anything is signed.
 */
export function header(keyId: string, algorithm: Named, covered: readonly string[]): string {
    if (!/^[ -!#-~]+$/.test(keyId)) {
        throw refusal('key_id', messages.draftKeyId());
    }
    return [`keyId="${keyId}"`, `algorithm="${algorithm}"`, `headers="${covered.join(' ')}"`].join(
        ',',
    );
}

/** The `Signature` header `header` begins, ended by the bytes `signature`. */
export function signed(header: string, signature: Bytes): string {
    return `${header},signature="${base64(signature)}"`;
}
