// The `Signature` header of the draft RFC 9421 came of, `draft-cavage-http-signatures`, read,
// demanded of and written as `lunarlight-signature`'s `cavage` does: one header of `keyId`,
// `algorithm`, `headers`, `signature`, `created` and `expires`, made over a signing string of the
// request's method and path and the headers it names.

import {
    base64,
    type Bytes,
    fromBase64,
    longerThan,
    lower,
    LATEST_TIMESTAMP,
    trimmed,
    trimmedEnd,
    trimmedWhite,
} from '@nightworksio/lunarlight-bytes';
import { type Headers, headerValues, split } from '@nightworksio/lunarlight-http';
import { Url } from '@nightworksio/lunarlight-url';

import { rfc2822 } from './date.ts';
import { ActivityPubError } from './error.ts';

const SENTENCES = {
    unsigned: 'the request carries no Signature header',
    too_long: 'the Signature header holds more than the bytes read',
    malformed: 'a header is not in its form',
    algorithm: 'the signature names an algorithm that is not read',
    too_many: 'the signature covers more than the names read',
    component: 'the signature covers a name in parentheses that is not known',
    nothing: 'the signature covers nothing',
    key_id: "the key's id cannot be written in a header",
    missing: 'the request has no value that the signature covers',
    broken: 'a value the signature covers holds a line break, so it cannot be signed',
    target: "the request's target is not an absolute URI with a host and no user information",
    legacy: 'the signature covers its own times under an algorithm name older than them',
    uncovered: 'the signature does not cover a name the receiver demands',
    undated: 'the signature covers no time it was made at',
    early: 'the signature was made later than now',
    expired: 'the signature has expired',
    stale: "the signature was made too long ago, so it is taken for a replay; check that the sender's clock and the receiver's are set right",
} as const;

/** Why a signature shown with a request is refused before, or instead of, its bytes being checked. */
export type Refusal = keyof typeof SENTENCES;

/** The error of a signature refused for `kind`. */
export function refusal(kind: Refusal): ActivityPubError {
    return ActivityPubError.signature(kind, SENTENCES[kind]);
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
            throw refusal('unsigned');
        }
        if (lines.length > 1) {
            throw refusal('malformed');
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
     * Whether it meets what is demanded of it for `request` at `now`, in milliseconds since 1970: it
     * covers `covered`, was not made later than now and has not expired, within `skew`, and was
     * signed no longer ago than `skew` and `longest`. When it was signed is its `created` where it
     * covers `(created)`, and the request's `Date` where it covers that.
     */
    meets(
        covered: readonly string[],
        skew: number,
        longest: number,
        request: Target,
        now: number,
    ): void {
        const left = covered.find((name) => !this.covers(name));
        if (left !== undefined) {
            throw refusal('uncovered');
        }
        const created = this.#created?.at;
        const expires = this.#expires?.at;
        if (created !== undefined && created > now + skew) {
            throw refusal('early');
        }
        if (expires !== undefined && expires < now - skew) {
            throw refusal('expired');
        }
        let signed: number | undefined;
        if (this.covers('(created)')) {
            signed = created;
        } else if (this.covers('date')) {
            signed = dated(request.headers);
        }
        if (signed === undefined) {
            throw refusal('undated');
        }
        if (signed > now + skew) {
            throw refusal('early');
        }
        if (Math.max(now - signed - skew, 0) > longest) {
            throw refusal('stale');
        }
    }
}

/** When the `Date` header of `headers` says the request was made. */
function dated(headers: Headers): number {
    const [written] = headerValues(headers, 'date');
    if (written === undefined) {
        throw refusal('missing');
    }
    const at = rfc2822(trimmedWhite(written));
    if (at === undefined) {
        throw refusal('malformed');
    }
    return at;
}

/** The white space around a parameter and a header's value. */
const SPACE = ' \t';

/** The signature `value` writes, read within `bounds`. */
function read(value: string, bounds: Bounds): Presented {
    if (longerThan(value, bounds.most)) {
        throw refusal('too_long');
    }
    const parameters = parametersOf(value);
    if (parameters === undefined) {
        throw refusal('malformed');
    }
    const keyId = parameters.get('keyId');
    const written = parameters.get('signature');
    const signature = written === undefined ? undefined : fromBase64(written);
    if (keyId === undefined || keyId === '' || signature === undefined || signature.length === 0) {
        throw refusal('malformed');
    }
    const name = parameters.get('algorithm');
    if (name !== undefined && !Object.hasOwn(NAMED, name)) {
        throw refusal('algorithm');
    }
    const created = stamp(parameters.get('created'));
    const expires = stamp(parameters.get('expires'));
    const unnamed = created === undefined ? 'date' : '(created)';
    const names = (parameters.get('headers') ?? unnamed).split(' ').filter((one) => one !== '');
    if (names.length > bounds.covered) {
        throw refusal('too_many');
    }
    const covered = names.map((one) => lower(one));
    if (covered.length === 0) {
        throw refusal('nothing');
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
        throw refusal('malformed');
    }
    const seconds = Number.parseInt(written, 10);
    // The range of a moment, as the Rust crate holds one.
    if (seconds > LATEST_TIMESTAMP) {
        throw refusal('malformed');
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
        throw refusal('component');
    }
    if (!/^[a-z0-9!#$%&'*+\-.^_`|~]+$/.test(name)) {
        throw refusal('malformed');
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
        throw refusal('nothing');
    }
    const legacy = algorithm !== undefined && NAMED[algorithm];
    const lines = covered.map((name) => {
        const stamped = (given: Stamp | undefined): string => {
            if (legacy) {
                throw refusal('legacy');
            }
            if (given === undefined) {
                throw refusal('missing');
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
            throw refusal('broken');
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
        authority.includes('@')
    ) {
        throw refusal('target');
    }
    // The port follows the last colon, where it is after the brackets of an IPv6 host.
    const colon = authority.lastIndexOf(':');
    const [host, port] =
        colon > authority.lastIndexOf(']')
            ? [authority.slice(0, colon), authority.slice(colon + 1)]
            : [authority, ''];
    if (
        host === '' ||
        !/^\d*$/.test(port) ||
        Number(port) > LARGEST_PORT ||
        !isHost(scheme, host)
    ) {
        throw refusal('target');
    }
    const path = parts.path === '' ? '/' : parts.path;
    const query = parts.query === undefined ? '' : `?${parts.query}`;
    return `${lower(request.method)} ${path}${query}`;
}

/** The largest number a port is. */
const LARGEST_PORT = 65_535;

/**
 * Whether `host`, a target's host without its port, is one the URL Standard reads where the scheme
 * is `scheme`, as the crate reads it by `lunarlight-url`: a domain or an address where the scheme is
 * special, and an opaque host where it is not. `https://not a host/` names none.
 */
function isHost(scheme: string, host: string): boolean {
    // The platform drops a tab or a line break anywhere in a URL, where the host parser refuses one.
    if (/[\t\n\r]/.test(host)) {
        return false;
    }
    try {
        // A `\` ends a special URL's host as a `/` does, so a host that holds one leaves a path behind.
        return Url.parse(`${scheme}://${host}/`).path() === '/';
    } catch {
        // `Url.parse` throws a `UrlError` alone, for what is no URL.
        return false;
    }
}

/** Every value of the header `name`, each trimmed and with its folded lines made one, joined by `, `. */
function joined(headers: Headers, name: string): string {
    const values = headerValues(headers, name).map((value) => unfolded(trimmed(value, SPACE)));
    if (values.length === 0) {
        throw refusal('missing');
    }
    return values.join(', ');
}

/** `value` with each line break that space follows, and the space around it, made one space. */
function unfolded(value: string): string {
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
        throw refusal('key_id');
    }
    return [`keyId="${keyId}"`, `algorithm="${algorithm}"`, `headers="${covered.join(' ')}"`].join(
        ',',
    );
}

/** The `Signature` header `header` begins, ended by the bytes `signature`. */
export function signed(header: string, signature: Bytes): string {
    return `${header},signature="${base64(signature)}"`;
}
