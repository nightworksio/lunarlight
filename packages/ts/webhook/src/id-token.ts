// An OpenID Connect ID token, checked against the rules a caller states: who may issue it, who it is
// for, when it holds, and what its claims have to say. Its signature is checked before anything it
// says is believed, and then the claims are held to the rules in the order of the OpenID Connect
// Core 1.0 checks (3.1.3.7).

import { type Bytes, utf8 } from '@nightworksio/lunarlight-bytes';
import { PublicKey, fromBase64url } from '@nightworksio/lunarlight-crypto';
import { ed25519Verifies } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { hex, json } from './bytes.ts';
import { LAST, secondsOf } from './clock.ts';
import { field, held } from './delivery.ts';
import { RSA, type TokenAlgorithm, ed25519, rsa, typed } from './openid.ts';
import { Refused } from './refused.ts';
import { sha256 } from './signature.ts';
import type { Verified } from './verified.ts';

export type { TokenAlgorithm } from './openid.ts';

/** An ID token, and the rules it is held to. */
export interface IdTokenCheck {
    /**
     * The token, as it was presented. It is a bearer's credential, so it is held as a secret, and a
     * check that is printed shows its redaction.
     */
    readonly token: Secret;
    /**
     * The issuer's public keys, as it publishes them, parsed. They are yours to fetch and keep:
     * `unknown_key` is the sign to fetch them again, and not more than once in a while.
     */
    readonly jwks: unknown;
    /** When it was presented. */
    readonly now: Date;
    /** The names the issuer is known by, one or more. Each is compared as it is written. */
    readonly issuers: readonly string[];
    /**
     * The audiences a token may be for, one or more. A token for several is accepted only where
     * every one of them is here, and it names the party it was issued to.
     */
    readonly audiences: readonly string[];
    /**
     * The party the token has to be issued to, its `azp`. Without it, a token that names a party
     * is accepted where the party is one of the audiences.
     */
    readonly party?: string | undefined;
    /** The nonce the sign-in was started with, which the token has to carry. */
    readonly nonce?: string | undefined;
    /** The algorithms a token may be signed with: both, unless fewer are named. */
    readonly algorithms?: readonly TokenAlgorithm[] | undefined;
    /** How far the issuer's clock and this one may differ, in whole seconds: 60 unless given. */
    readonly leeway?: number | undefined;
    /** How long ago, in whole seconds, the user may have signed in, by the token's `auth_time`. */
    readonly maxAge?: number | undefined;
    /** The longest, in whole seconds, a token may be valid for, from its `iat` to its `exp`. */
    readonly lifetime?: number | undefined;
    /**
     * A pattern for each claim that has to match one, by the claim's name. The pattern and the
     * claim are cut at each `/` into as many parts as each other, and each part matches its own,
     * where `*` stands for any run of characters and `?` for any one, and case counts. A claim is
     * matched as text: a string as it is, a whole number in decimal, and `true` or `false`.
     */
    readonly claims?: Readonly<Record<string, string>> | undefined;
}

/** The rules of a check, read and found sound. */
export interface Rules {
    readonly issuers: readonly string[];
    readonly audiences: readonly string[];
    readonly party: string | undefined;
    readonly nonce: string | undefined;
    readonly algorithms: readonly TokenAlgorithm[];
    readonly leeway: number;
    readonly maxAge: number | undefined;
    readonly lifetime: number | undefined;
    /** Each claim and its pattern, in the order of their names' bytes. */
    readonly claims: readonly (readonly [string, string])[];
}

/** What a refusal of a token that is not in its form names. */
const WHAT = 'id_token';
/** The most bytes a token is read from. */
const MOST = 16 * 1024;
const ALGORITHMS: readonly TokenAlgorithm[] = ['RS256', 'EdDSA'];
const LEEWAY = 60;
const REDACTED = '[REDACTED]';

/**
 * An ID token that was checked, and what it says.
 *
 * Its claims are credentials, and personal ones: its string, its JSON and what Node's inspector
 * prints show its issuer, and nothing it says of whom. What it says is held in private fields, so
 * nothing that walks an object's properties reaches it.
 */
export class IdToken {
    /** Who issued it, as the rules name it. */
    readonly issuer: string;
    /**
     * What was proven: that the token was presented, which token it is, and until when it is
     * accepted. Hand it to `once` to refuse the token a second time.
     */
    readonly verified: Verified;
    readonly #subject: string;
    readonly #claim: (name: string) => string | undefined;

    /** @internal {@link checkIdToken} answers it. */
    constructor(
        issuer: string,
        subject: string,
        claim: (name: string) => string | undefined,
        verified: Verified,
    ) {
        this.issuer = issuer;
        this.#subject = subject;
        this.#claim = claim;
        this.verified = verified;
    }

    /** Whom it is about: its `sub`, unique within its issuer. */
    subject(): string {
        return this.#subject;
    }

    /**
     * Its claim `name`, as text the way a pattern reads it, or `undefined` where it carries none,
     * or one of another value.
     */
    claim(name: string): string | undefined {
        return this.#claim(name);
    }

    toJSON(): object {
        return {
            issuer: this.issuer,
            subject: REDACTED,
            claims: REDACTED,
            verified: this.verified,
        };
    }

    toString(): string {
        return `IdToken(${this.issuer})`;
    }
}

/**
 * The rules `check` states, read.
 *
 * @throws `TypeError` where it names no issuer or no audience, an algorithm no token is checked
 * with, or a duration that is not a whole number of seconds.
 */
export function rulesOf(check: IdTokenCheck): Rules {
    const named = (given: readonly string[], what: string) => {
        if (!Array.isArray(given) || given.length === 0 || !given.every(isText)) {
            throw new TypeError(`an ID token is held to one ${what} at least, each a text`);
        }
        return given;
    };
    const seconds = (given: number | undefined) => {
        if (given !== undefined && !(Number.isSafeInteger(given) && given >= 0)) {
            throw new TypeError('a duration is a whole number of seconds, from zero');
        }
        return given;
    };
    const algorithms = check.algorithms ?? ALGORITHMS;
    if (!algorithms.every((one) => ALGORITHMS.includes(one))) {
        throw new TypeError(`a token is signed with ${ALGORITHMS.join(' or ')}`);
    }
    const claims = Object.entries(check.claims ?? {});
    if (!claims.every(([, pattern]) => isText(pattern))) {
        throw new TypeError('a claim is held to a pattern that is a text');
    }
    return {
        issuers: named(check.issuers, 'issuer'),
        audiences: named(check.audiences, 'audience'),
        party: check.party,
        nonce: check.nonce,
        algorithms,
        leeway: seconds(check.leeway) ?? LEEWAY,
        maxAge: seconds(check.maxAge),
        lifetime: seconds(check.lifetime),
        claims: claims.toSorted(([one], [other]) => bytewise(utf8(one), utf8(other))),
    };
}

/**
 * The ID token `check` presents, where one of its keys signed it and it says what its rules ask.
 *
 * The proof is `presented`: a token says who presented it, and nothing of what came with it. Its
 * id is `openid:` and the SHA-256 of what it signs, in hex, so that `once` can refuse it a second
 * time.
 *
 * @throws {@link Refused}, which says why the token is refused, and `TypeError` where its rules
 * cannot be read.
 */
export async function checkIdToken(check: IdTokenCheck): Promise<IdToken> {
    const rules = rulesOf(check);
    const keys = (check.jwks as { keys?: unknown } | null | undefined)?.keys;
    if (!Array.isArray(keys)) {
        throw new Refused('unusable_key');
    }
    const token = check.token.expose();
    if (utf8(token).length > MOST) {
        malformed();
    }
    const parts = token.split('.');
    const [head, claims] = parts.slice(0, 2).map((part) => json(fromBase64url(part)));
    if (parts.length !== 3 || !isObject(head) || !isObject(claims)) {
        malformed();
    }
    // Before the key is looked for, so no token can choose how it is checked.
    const algorithm = rules.algorithms.find((one) => one === field(head, 'alg'));
    if (algorithm === undefined || held(head, 'crit') !== undefined) {
        throw new Refused('algorithm');
    }
    const key = typed(keys, field(head, 'kid'), algorithm);
    const checking = algorithm === 'RS256' ? await rsa(key) : ed25519(key);
    // A token is three parts.
    const signature = fromBase64url(String(parts[2])) ?? malformed();
    const signed = utf8(token.slice(0, token.lastIndexOf('.')));
    if (!(await verified(checking, signed, signature))) {
        throw new Refused('wrong_signature');
    }
    const until = await believed(claims, rules, secondsOf(check.now));
    // Past the last instant there is, it is accepted for as long as there is time.
    const at = Math.min(until * 1000, LAST);
    return new IdToken(
        String(field(claims, 'iss')),
        String(field(claims, 'sub')),
        (name) => claimed(claims, name),
        {
            proof: 'presented',
            id: `openid:${hex(await sha256(signed))}`,
            until: new Date(at),
        },
    );
}

function malformed(): never {
    throw new Refused('malformed', WHAT);
}

/** Whether `signature` is the key's over `signed`. */
async function verified(
    key: CryptoKey | PublicKey,
    signed: Bytes,
    signature: Bytes,
): Promise<boolean> {
    if (key instanceof PublicKey) {
        return ed25519Verifies(key, signed, signature);
    }
    try {
        return await crypto.subtle.verify(RSA.name, key, signature, signed);
    } catch {
        // A signature of another length is no signature of the key's, wherever a runtime throws.
        return false;
    }
}

/**
 * When the token stops being accepted, in seconds, where what it says is what `rules` ask at
 * `now`.
 */
async function believed(
    claims: Readonly<Record<string, unknown>>,
    rules: Rules,
    now: number,
): Promise<number> {
    const issuer = field(claims, 'iss');
    if (issuer === undefined || !rules.issuers.includes(issuer)) {
        throw new Refused('wrong_issuer');
    }
    // Every ID token names who it is about, and one that does not is not one.
    if (!field(claims, 'sub')) {
        malformed();
    }
    meant(claims, rules);
    const until = timely(claims, rules, now);
    if (rules.maxAge !== undefined) {
        const signedIn = whole(held(claims, 'auth_time'));
        // Asked this way around, what is no number is too long ago.
        if (!(now <= signedIn + rules.maxAge + rules.leeway)) {
            throw new Refused('stale_sign_in');
        }
    }
    if (rules.nonce !== undefined) {
        const presented = field(claims, 'nonce');
        if (presented === undefined || !(await same(rules.nonce, presented))) {
            throw new Refused('wrong_nonce');
        }
    }
    const wrong = rules.claims.find(([name, pattern]) => {
        const claim = claimed(claims, name);
        return claim === undefined || !matches(pattern, claim);
    });
    if (wrong !== undefined) {
        throw new Refused('wrong_claim', wrong[0]);
    }
    return until;
}

/**
 * Refuses a token that is meant for an audience not accepted here, or for none, or issued to
 * another party than the one wanted.
 */
function meant(claims: Readonly<Record<string, unknown>>, rules: Rules): void {
    const audience = held(claims, 'aud');
    const named = typeof audience === 'string' ? [audience] : audience;
    const accepted = (one: unknown) => typeof one === 'string' && rules.audiences.includes(one);
    if (!Array.isArray(named) || named.length === 0 || !named.every(accepted)) {
        throw new Refused('wrong_audience');
    }
    // A token for several audiences says which of them asked for it, and a party that is wanted
    // has to be the one that did.
    const party = held(claims, 'azp');
    let issuedTo: boolean;
    if (party === undefined) {
        issuedTo = rules.party === undefined && named.length === 1;
    } else {
        issuedTo =
            typeof party === 'string' &&
            (rules.party === undefined ? accepted(party) : party === rules.party);
    }
    if (!issuedTo) {
        throw new Refused('wrong_audience');
    }
}

/**
 * When the token stops being accepted, where it is valid `now`, give or take the leeway: its `exp`
 * is still ahead, its `iat` and any `nbf` are not, it expires after it was issued, and it lives no
 * longer than it may. Each is asked so that what is no number is outside the tolerance.
 */
function timely(claims: Readonly<Record<string, unknown>>, rules: Rules, now: number): number {
    const expires = whole(held(claims, 'exp'));
    const issued = whole(held(claims, 'iat'));
    const valid = held(claims, 'nbf');
    const until = expires + rules.leeway;
    const latest = now + rules.leeway;
    if (
        !(now < until) ||
        (valid !== undefined && !(whole(valid) <= latest)) ||
        !(issued <= latest) ||
        !(expires >= issued) ||
        !(rules.lifetime === undefined || expires - issued <= rules.lifetime)
    ) {
        throw new Refused('outside_tolerance');
    }
    return until;
}

/**
 * The whole number `value` is, judged by its value, as `1.0` and `-0` are whole, and only as far as
 * every language reads a number exactly. Not a number otherwise.
 */
function whole(value: unknown): number {
    return Number.isSafeInteger(value) ? Number(value) : Number.NaN;
}

/** The claim `name` of `claims`, as text the way a pattern reads it. */
function claimed(claims: Readonly<Record<string, unknown>>, name: string): string | undefined {
    const value = Object.hasOwn(claims, name) ? claims[name] : undefined;
    if (typeof value === 'string') {
        return value;
    }
    if (typeof value === 'boolean') {
        return String(value);
    }
    const number = whole(value);
    return Number.isNaN(number) ? undefined : String(number);
}

/**
 * Whether the whole of `claim` matches `pattern`: cut at each `/` into as many parts as each
 * other, each part of the claim matching its part of the pattern, where `*` stands for any run of
 * characters and `?` for any one, neither of which reaches past a `/`.
 */
export function matches(pattern: string, claim: string): boolean {
    const wanted = pattern.split('/');
    const parts = claim.split('/');
    return (
        wanted.length === parts.length &&
        wanted.every((part, at) => wildcards(part, String(parts[at])))
    );
}

/**
 * Whether the whole of `text` matches `pattern`, one character at a time. It walks the pattern
 * once, keeping for every place in the text whether the pattern so far can end there, so it takes
 * time in proportion to the two lengths multiplied, whatever the pattern holds.
 */
function wildcards(pattern: string, text: string): boolean {
    const characters = Array.from(text);
    let matched = characters.map(() => false);
    matched.unshift(true);
    for (const wanted of pattern) {
        if (wanted === '*') {
            let reached = false;
            matched = matched.map((before) => (reached ||= before));
        } else {
            matched = [
                false,
                ...characters.map(
                    (character, at) =>
                        matched[at] === true && (wanted === '?' || wanted === character),
                ),
            ];
        }
    }
    return matched.at(-1) === true;
}

/** Whether two texts are the same, in time that says nothing of where they differ. */
async function same(one: string, other: string): Promise<boolean> {
    const [left, right] = await Promise.all([sha256(utf8(one)), sha256(utf8(other))]);
    let differs = 0;
    for (const [at, byte] of left.entries()) {
        // Both are digests of one length.
        differs |= byte ^ Number(right[at]);
    }
    return differs === 0;
}

/** The order of `one` and `other` by their bytes, which is the order of their characters. */
function bytewise(one: Uint8Array, other: Uint8Array): number {
    const at = one.findIndex((byte, index) => byte !== other[index]);
    if (at < 0) {
        return one.length - other.length;
    }
    // The first that differs is a byte of `one`, and past the end of `other` where that is shorter.
    return Number(one[at]) - (other[at] ?? -1);
}

function isText(value: unknown): value is string {
    return typeof value === 'string';
}

function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}
