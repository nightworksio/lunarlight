// The `Signature` header of the draft RFC 9421 came of, `draft-cavage-http-signatures`, read,
// demanded of and written as `lunarlight-signature`'s `cavage` does: one header of `keyId`,
// `algorithm`, `headers`, `signature`, `created` and `expires`, made over a signing string of the
// request's method and path and the headers it names.

import { type Bytes, base64, fromBase64, lower } from '@nightworksio/lunarlight-bytes';

import { rfc2822 } from './date.ts';
import { ActivityPubError } from './error.ts';
import { type Headers, all, trim } from './request.ts';
import { split } from '@nightworksio/lunarlight-http';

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
        const lines = all(headers, 'signature');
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
        const signed = this.covers('(created)')
            ? created
            : this.covers('date')
              ? dated(request.headers)
              : undefined;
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
    const [written] = all(headers, 'date');
    if (written === undefined) {
        throw refusal('missing');
    }
    const at = rfc2822(trim(written));
    if (at === undefined) {
        throw refusal('malformed');
    }
    return at;
}

const SPACE = /^[ \t]+|[ \t]+$/g;

/** The signature `value` writes, read within `bounds`. */
function read(value: string, bounds: Bounds): Presented {
    if (new TextEncoder().encode(value).length > bounds.most) {
        throw refusal('too_long');
    }
    const parameters = parametersOf(value);
    if (parameters === undefined) {
        throw refusal('malformed');
    }
    const keyId = parameters.get('keyId');
    const signature = fromBase64(parameters.get('signature') ?? '');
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
    const covered = names.map(lower);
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
    if (seconds > 253_402_207_200) {
        throw refusal('malformed');
    }
    return { written, at: seconds * 1000 };
}

/** The parameters of `header`, each a name and its value without its quotes; nothing where it is not a list of them, or names one twice. */
function parametersOf(header: string): Map<string, string> | undefined {
    const found = new Map<string, string>();
    let rest = header.replace(SPACE, '');
    while (rest !== '') {
        const at = rest.indexOf('=');
        const key = rest.slice(0, Math.max(at, 0)).replace(/[ \t]+$/, '');
        if (at < 0 || !/^[a-zA-Z0-9]+$/.test(key) || found.has(key)) {
            return undefined;
        }
        let after = rest.slice(at + 1).replace(/^[ \t]+/, '');
        let value: string;
        if (after.startsWith('"')) {
            const close = after.indexOf('"', 1);
            if (close < 0) {
                return undefined;
            }
            value = after.slice(1, close);
            after = after.slice(close + 1);
        } else {
            const end = after.includes(',') ? after.indexOf(',') : after.length;
            value = after.slice(0, end).replace(/[ \t]+$/, '');
            after = after.slice(end);
            if (value === '' || /["= \t]/.test(value)) {
                return undefined;
            }
        }
        found.set(key, value);
        rest = after.replace(/^[ \t]+/, '');
        if (rest.startsWith(',')) {
            rest = rest.slice(1).replace(/^[ \t]+/, '');
        } else if (rest !== '') {
            return undefined;
        }
    }
    return found.size === 0 ? undefined : found;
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
        const value =
            name === '(request-target)'
                ? requestTarget(request)
                : name === '(created)'
                  ? stamped(created)
                  : name === '(expires)'
                    ? stamped(expires)
                    : joined(request.headers, name);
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
    const scheme = parts.scheme ?? '';
    const authority = parts.authority ?? '';
    const colon = authority.lastIndexOf(':');
    const bracket = authority.lastIndexOf(']');
    const host = colon > bracket ? authority.slice(0, colon) : authority;
    const port = colon > bracket ? authority.slice(colon + 1) : '';
    const sound =
        /^[a-zA-Z][a-zA-Z0-9+\-.]*$/.test(scheme) &&
        parts.authority !== undefined &&
        !authority.includes('@') &&
        host !== '' &&
        /^\d*$/.test(port);
    if (!sound) {
        throw refusal('target');
    }
    const path = parts.path === '' ? '/' : parts.path;
    const query = parts.query === undefined ? '' : `?${parts.query}`;
    return `${lower(request.method)} ${path}${query}`;
}

/** Every value of the header `name`, each trimmed and with its folded lines made one, joined by `, `. */
function joined(headers: Headers, name: string): string {
    const values = all(headers, name).map((value) => unfolded(value.replace(SPACE, '')));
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
        out += `${rest.slice(0, fold.index).replace(/[ \t]+$/, '')} `;
        rest = next.replace(/^[ \t]+/, '');
    }
}

/**
 * The `Signature` header of a signature by `keyId` named `algorithm`, covering `covered`, up to its
 * bytes, which `signed` adds once they are made: so a key id that cannot be written in a header is
 * refused before anything is signed.
 */
export function header(keyId: string, algorithm: Named, covered: readonly string[]): string {
    if (keyId === '' || !/^[ -!#-~]+$/.test(keyId)) {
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
