// An OpenID Connect ID token, checked against the rules a caller states: who may issue it, who it is
// for, when it holds, and what its claims have to say. Its signature is checked before anything it
// says is believed, and then the claims are held to the rules in the order of the OpenID Connect
// Core 1.0 checks (3.1.3.7). The `jwt` profile holds a bearer token of RFC 7519 instead, which need
// not name `sub` or `iat`. `screenIdToken` holds a token to its form, algorithm, issuer, audience
// and times with no key, for a caller that fetches keys for each token, and tells whoever presents
// a forged token which of those it passes, so it is asked for and never done by `checkIdToken`.

import {
    byBytes,
    hex,
    LATEST_TIMESTAMP_MILLIS,
    sha256,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Algorithm,
    type Compact,
    type DigestHash,
    base64url,
    digestBy,
    hashOf,
} from '@nightworksio/lunarlight-crypto';
import { REDACTED, type Secret } from '@nightworksio/lunarlight-secret';

import { secondAt } from './clock.ts';
import { field, held } from './delivery.ts';
import {
    FEWEST_RSA_BITS,
    SCHEME,
    asked,
    instant,
    read,
    setOf,
    signed,
    time,
} from './openid.ts';
import { Refused, outside } from './refused.ts';
import { uniqueValue } from './unique.ts';
import type { Verified } from './verified.ts';

/**
 * Every algorithm an ID token is checked with, as the crypto package names it: each signature JWS
 * names that the crypto package checks. RSASSA-PKCS1-v1_5 with SHA-256, the one every issuer signs
 * with, and with SHA-384 and SHA-512; RSASSA-PSS with each of the three; ECDSA on P-256 with
 * SHA-256 and on P-384 with SHA-384; and Ed25519. Each is asymmetric: a token signed with a shared
 * secret could have been made by anyone the secret was shared with.
 */
export const TOKEN_ALGORITHMS: readonly Algorithm[] = [
    'RsaPkcs1Sha256',
    'RsaPkcs1Sha384',
    'RsaPkcs1Sha512',
    'RsaPssSha256',
    'RsaPssSha384',
    'RsaPssSha512',
    'EcdsaP256Sha256',
    'EcdsaP384Sha384',
    'Ed25519',
];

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
    /**
     * What tells the time the token's times are judged against: read once its signature holds, and
     * by a screen once its form, its algorithm, its issuer and its audience pass.
     */
    readonly clock: Clock;
    /** The names the issuer is known by, one or more. Each is compared as it is written. */
    readonly issuers: readonly string[];
    /**
     * `id_token`, unless given: an ID token of OpenID Connect Core, which names whom it is about,
     * `sub`, and when it was issued, `iat`. `jwt`: a bearer token of RFC 7519 that a service
     * presents, which need name neither; `iat` is still asked for once a lifetime is given.
     */
    readonly profile?: 'id_token' | 'jwt' | undefined;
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
    /**
     * The access token issued with the token, which its `at_hash` has to name where it carries one:
     * the left half of its hash by the hash of the token's algorithm, SHA-512 for Ed25519, in
     * base64url. A token that carries none is accepted, as one from the token endpoint may, unless
     * {@link IdTokenCheck.requireHashes} is `true`.
     */
    readonly accessToken?: Secret | undefined;
    /** The authorization code issued with the token, which its `c_hash` has to name, likewise. */
    readonly code?: Secret | undefined;
    /**
     * `true` where a token has to carry the hash of what is named as issued with it: its `at_hash`
     * where an access token is given, and its `c_hash` where a code is. Core asks for each of a
     * token from the authorization endpoint (3.2.2.10 and 3.3.2.11), and a caller that knows its
     * tokens come from there takes none that lacks one. A token without the hash of what is named
     * is `wrong_claim` of that hash; a hash of what is not named is still not asked. `false`
     * unless given.
     */
    readonly requireHashes?: boolean | undefined;
    /**
     * The algorithms a token may be signed with, of {@link TOKEN_ALGORITHMS}, as the crypto package
     * names them: every one, unless fewer are named.
     */
    readonly algorithms?: readonly Algorithm[] | undefined;
    /** How far the issuer's clock and this one may differ, in whole seconds: 60 unless given. */
    readonly leeway?: number | undefined;
    /** How long ago, in whole seconds, the user may have signed in, by the token's `auth_time`. */
    readonly maxAge?: number | undefined;
    /** The longest, in whole seconds, a token may be valid for, from its `iat` to its `exp`. */
    readonly lifetime?: number | undefined;
    /**
     * The fewest bits an RSA key may have to be checked with, where that is more than 2041. It only
     * raises the floor: a smaller number leaves 2041. A key above 2041 bits and below this is
     * `unfit_key`.
     */
    readonly fewestRsaBits?: number | undefined;
    /**
     * A pattern for each claim that has to match one, by the claim's name. The pattern and the
     * claim are cut at each `/` into as many parts as each other, and each part matches its own,
     * where `*` stands for any run of characters and `?` for any one, and case counts. A claim is
     * matched as text: a string as it is, a whole number in decimal, and `true` or `false`.
     */
    readonly claims?: Readonly<Record<string, string>> | undefined;
}

/** An ID token and the rules it is held to with no key: those of a check, but its keys. */
export type IdTokenScreen = Omit<IdTokenCheck, 'jwks'>;

/** A token that passed {@link screenIdToken}: which keys check it. */
export interface ScreenedIdToken {
    /** Who issued it, as the rules name it: whose keys check it. */
    readonly issuer: string;
    /** The key its header names, its `kid`, or `undefined`: the only key of the issuer's set. */
    readonly keyId: string | undefined;
}

/** The rules of a check, read and found sound. */
export interface Rules {
    readonly profile: 'id_token' | 'jwt';
    readonly issuers: readonly string[];
    readonly audiences: readonly string[];
    readonly party: string | undefined;
    readonly nonce: string | undefined;
    readonly accessToken: Secret | undefined;
    readonly code: Secret | undefined;
    readonly requireHashes: boolean;
    readonly algorithms: readonly Algorithm[];
    readonly leeway: number;
    readonly maxAge: number | undefined;
    readonly lifetime: number | undefined;
    readonly fewestRsaBits: number;
    /** Each claim and its pattern, in the order of their names' bytes. */
    readonly claims: readonly (readonly [string, string])[];
}

/** What a refusal of a token that is not in its form names. */
const WHAT = 'id_token';
export const LEEWAY = 60;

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
    readonly #subject: string | undefined;
    readonly #claim: (name: string) => string | undefined;

    /** @internal {@link checkIdToken} answers it. */
    constructor(
        issuer: string,
        subject: string | undefined,
        claim: (name: string) => string | undefined,
        verified: Verified,
    ) {
        this.issuer = issuer;
        this.#subject = subject;
        this.#claim = claim;
        this.verified = verified;
    }

    /**
     * Whom it is about: its `sub`, unique within its issuer. An ID token always names one; a bearer
     * token of the `jwt` profile may not.
     */
    subject(): string | undefined {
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
export function rulesOf(check: IdTokenScreen): Rules {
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
    const algorithms = check.algorithms ?? TOKEN_ALGORITHMS;
    if (!algorithms.every((one) => TOKEN_ALGORITHMS.includes(one))) {
        throw new TypeError(`a token is signed with ${TOKEN_ALGORITHMS.join(' or ')}`);
    }
    const claims = Object.entries(check.claims ?? {});
    if (!claims.every(([, pattern]) => isText(pattern))) {
        throw new TypeError('a claim is held to a pattern that is a text');
    }
    const bits = (given: number | undefined) => {
        if (given !== undefined && !(Number.isSafeInteger(given) && given >= 0)) {
            throw new TypeError('a number of bits is a whole number, from zero');
        }
        return given ?? 0;
    };
    // Read as what it is, since a caller in JavaScript may hand over any value.
    const profile: unknown = check.profile ?? 'id_token';
    if (profile !== 'id_token' && profile !== 'jwt') {
        throw new TypeError('a token is held to the profile id_token or jwt');
    }
    const requireHashes: unknown = check.requireHashes ?? false;
    if (typeof requireHashes !== 'boolean') {
        throw new TypeError('whether a token carries its hashes is true or false');
    }
    return {
        profile,
        issuers: named(check.issuers, 'issuer'),
        audiences: named(check.audiences, 'audience'),
        party: check.party,
        nonce: check.nonce,
        accessToken: secretOf(check.accessToken, 'an access token'),
        code: secretOf(check.code, 'an authorization code'),
        requireHashes,
        algorithms,
        leeway: seconds(check.leeway) ?? LEEWAY,
        maxAge: seconds(check.maxAge),
        lifetime: seconds(check.lifetime),
        fewestRsaBits: Math.max(FEWEST_RSA_BITS, bits(check.fewestRsaBits)),
        claims: claims.toSorted(([one], [other]) => byBytes(one, other)),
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
    const keys = setOf(check.jwks);
    const { token, claims, algorithm } = readToken(check, rules);
    await signed(token, keys, algorithm, WHAT, rules.fewestRsaBits);
    const input = utf8(token.signingInput());
    const until = await believed(claims, rules, algorithm, secondAt(check.clock.now()));
    // Past the last instant there is, it is accepted for as long as there is time.
    const at = Math.min(until * 1000, LATEST_TIMESTAMP_MILLIS);
    return new IdToken(
        String(field(claims, 'iss')),
        field(claims, 'sub'),
        (name) => claimed(claims, name),
        {
            scheme: SCHEME,
            proof: 'presented',
            id: `${SCHEME}:${hex(sha256(input))}`,
            until: new Date(at),
        },
    );
}

/**
 * The token `screen` presents held to its rules with no key: its form, a critical member of its
 * header, its algorithm, its issuer, its audience and authorized party, and its times. It answers
 * which keys check it, and {@link checkIdToken} then checks the whole token, its signature first.
 *
 * Nothing here is proven. It refuses a token that cannot pass before keys are fetched or a store
 * is read for it, and so it tells whoever presents a token which of these rules it passes, forged
 * or not. It never asks the nonce, which it would tell, how long ago the user signed in, or the
 * claims' patterns.
 *
 * @throws {@link Refused}, in the order `checkIdToken` asks the same, and `TypeError` where its
 * rules cannot be read.
 */
export function screenIdToken(screen: IdTokenScreen): ScreenedIdToken {
    const rules = rulesOf(screen);
    const { token, claims } = readToken(screen, rules);
    issuedBy(claims, rules);
    meant(claims, rules);
    timely(claims, rules, secondAt(screen.clock.now()));
    return { issuer: String(field(claims, 'iss')), keyId: token.keyId() };
}

/**
 * The token `given` presents, read within its bound, its claims, which are a JSON object, and the
 * algorithm its header names, of those `rules` accept. The algorithm is asked before a key is
 * looked for, so no token can choose how it is checked.
 */
function readToken(
    given: IdTokenScreen,
    rules: Rules,
): {
    readonly token: Compact;
    readonly claims: Readonly<Record<string, unknown>>;
    readonly algorithm: Algorithm;
} {
    const token = read(given.token.expose(), WHAT);
    const claims = uniqueValue(token.payload());
    if (!isObject(claims)) {
        malformed();
    }
    const algorithm = asked(() => token.algorithm(rules.algorithms), WHAT);
    return { token, claims, algorithm };
}

function malformed(): never {
    throw new Refused('malformed', WHAT);
}

/** Refuses a token none of the issuers named in `rules` issued. */
function issuedBy(claims: Readonly<Record<string, unknown>>, rules: Rules): void {
    const issuer = field(claims, 'iss');
    if (issuer === undefined || !rules.issuers.includes(issuer)) {
        throw new Refused('wrong_issuer');
    }
}

/**
 * When the token stops being accepted, in seconds, where what it says is what `rules` ask at
 * `now`.
 */
async function believed(
    claims: Readonly<Record<string, unknown>>,
    rules: Rules,
    algorithm: Algorithm,
    now: number,
): Promise<number> {
    issuedBy(claims, rules);
    // Every ID token names who it is about, and one that does not is not one; a bearer token need
    // not, and one that does names it as an ID token does.
    const about = Object.hasOwn(claims, 'sub')
        ? Boolean(field(claims, 'sub'))
        : rules.profile === 'jwt';
    if (!about) {
        malformed();
    }
    meant(claims, rules);
    const until = timely(claims, rules, now);
    if (rules.maxAge !== undefined) {
        const signedIn = instant(held(claims, 'auth_time')) ?? Number.NaN;
        // Asked this way around, what is no number is too long ago.
        if (!(now <= signedIn + rules.maxAge + rules.leeway)) {
            throw new Refused('stale_sign_in');
        }
    }
    if (rules.nonce !== undefined) {
        const presented = field(claims, 'nonce');
        if (presented === undefined || !same(rules.nonce, presented)) {
            throw new Refused('wrong_nonce');
        }
    }
    for (const [name, issued] of [
        ['at_hash', rules.accessToken],
        ['c_hash', rules.code],
    ] as const) {
        const carried = held(claims, name);
        if (issued === undefined || (carried === undefined && !rules.requireHashes)) {
            continue;
        }
        if (
            typeof carried !== 'string' ||
            !same(await halfHash(algorithm, issued.expose()), carried)
        ) {
            throw new Refused('wrong_claim', name);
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
 * When the token stops being accepted, where it is valid `now`, give or take the leeway: it says
 * each time it has to as a time, its `exp` is still ahead, any `nbf` and its `iat` are not, it
 * expires after it was issued, and it lives no longer than it may. Each is asked in that order, and
 * the first that fails is the timing.
 */
function timely(claims: Readonly<Record<string, unknown>>, rules: Rules, now: number): number {
    const expires = time(claims, 'exp', 'no_expiry');
    const issued =
        !Object.hasOwn(claims, 'iat') && rules.profile === 'jwt' && rules.lifetime === undefined
            ? undefined
            : time(claims, 'iat', 'no_issue');
    const valid = Object.hasOwn(claims, 'nbf') ? time(claims, 'nbf', 'not_whole') : undefined;
    const until = expires + rules.leeway;
    const latest = now + rules.leeway;
    if (now >= until) {
        throw outside('expired');
    }
    if (valid !== undefined && valid > latest) {
        throw outside('not_yet');
    }
    if (issued !== undefined && issued > latest) {
        throw outside('issued_ahead');
    }
    if (issued !== undefined && expires < issued) {
        throw outside('backward');
    }
    if (issued !== undefined && rules.lifetime !== undefined && expires - issued > rules.lifetime) {
        throw outside('too_long');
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
 * The most bytes of UTF-8 a claim's pattern holds, as the Rust crate reads a pattern as a glob:
 * glob's `MOST_BYTES`.
 */
export const MOST_PATTERN_BYTES = 4096;

/**
 * Whether the whole of `claim` matches `pattern`: cut at each `/` into as many parts as each
 * other, each part of the claim matching its part of the pattern, where `*` stands for any run of
 * characters and `?` for any one, neither of which reaches past a `/`. A pattern longer than
 * {@link MOST_PATTERN_BYTES} matches no claim, so a rule that cannot be read lets nothing through.
 */
export function matches(pattern: string, claim: string): boolean {
    if (utf8(pattern).length > MOST_PATTERN_BYTES) {
        return false;
    }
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

/**
 * The left half of the hash of `issued`, in base64url without padding, as a token signed under
 * `algorithm` names it in `at_hash` or `c_hash`: by the hash of the algorithm, which is SHA-512 for
 * Ed25519 (the OpenID Connect Token Hash Algorithm Implementer's Guide).
 */
async function halfHash(algorithm: Algorithm, issued: string): Promise<string> {
    // Every algorithm a token is checked with signs over a hash of SHA-2.
    const hash = await digestBy(hashOf(algorithm) as DigestHash, utf8(issued));
    return base64url(hash.subarray(0, hash.length / 2));
}

/**
 * `given`, where it is a `Secret` or nothing. A caller without types may hand over anything, and a
 * credential that can be printed is not taken as one.
 */
function secretOf(given: Secret | undefined, what: string): Secret | undefined {
    const held = given as { readonly expose?: unknown } | null | undefined;
    if (given !== undefined && typeof held?.expose !== 'function') {
        throw new TypeError(`${what} is held as a Secret`);
    }
    return given;
}

/** Whether two texts are the same, in time that says nothing of where they differ. */
function same(one: string, other: string): boolean {
    const [left, right] = [sha256(utf8(one)), sha256(utf8(other))];
    let differs = 0;
    for (const [at, byte] of left.entries()) {
        // Both are digests of one length.
        differs |= byte ^ Number(right[at]);
    }
    return differs === 0;
}

function isText(value: unknown): value is string {
    return typeof value === 'string';
}

function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}
