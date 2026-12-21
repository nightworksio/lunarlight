import type { Clock } from '../../clock/src/index.ts';
import { type Algorithm } from '../../crypto/src/index.ts';
import { type Secret } from '../../secret/src/index.ts';
import type { Verified } from './verified.ts';
/**
 * Every algorithm an ID token is checked with, as the crypto package names it: each signature JWS
 * names that the crypto package checks. RSASSA-PKCS1-v1_5 with SHA-256, the one every issuer signs
 * with, and with SHA-384 and SHA-512; RSASSA-PSS with each of the three; ECDSA on P-256 with
 * SHA-256 and on P-384 with SHA-384; and Ed25519. Each is asymmetric: a token signed with a shared
 * secret could have been made by anyone the secret was shared with.
 */
export declare const TOKEN_ALGORITHMS: readonly Algorithm[];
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
export declare const LEEWAY = 60;
/**
 * An ID token that was checked, and what it says.
 *
 * Its claims are credentials, and personal ones: its string, its JSON and what Node's inspector
 * prints show its issuer, and nothing it says of whom. What it says is held in private fields, so
 * nothing that walks an object's properties reaches it.
 */
export declare class IdToken {
    #private;
    /** Who issued it, as the rules name it. */
    readonly issuer: string;
    /**
     * What was proven: that the token was presented, which token it is, and until when it is
     * accepted. Hand it to `once` to refuse the token a second time.
     */
    readonly verified: Verified;
    /** @internal {@link checkIdToken} answers it. */
    constructor(issuer: string, subject: string | undefined, claim: (name: string) => string | undefined, verified: Verified);
    /**
     * Whom it is about: its `sub`, unique within its issuer. An ID token always names one; a bearer
     * token of the `jwt` profile may not.
     */
    subject(): string | undefined;
    /**
     * Its claim `name`, as text the way a pattern reads it, or `undefined` where it carries none,
     * or one of another value.
     */
    claim(name: string): string | undefined;
    toJSON(): object;
    toString(): string;
}
/**
 * The rules `check` states, read.
 *
 * @throws `TypeError` where it names no issuer or no audience, an algorithm no token is checked
 * with, or a duration that is not a whole number of seconds.
 */
export declare function rulesOf(check: IdTokenScreen): Rules;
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
export declare function checkIdToken(check: IdTokenCheck): Promise<IdToken>;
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
export declare function screenIdToken(screen: IdTokenScreen): ScreenedIdToken;
/**
 * The most bytes of UTF-8 a claim's pattern holds, as the Rust crate reads a pattern as a glob:
 * glob's `MOST_BYTES`.
 */
export declare const MOST_PATTERN_BYTES = 4096;
/**
 * Whether the whole of `claim` matches `pattern`: cut at each `/` into as many parts as each
 * other, each part of the claim matching its part of the pattern, where `*` stands for any run of
 * characters and `?` for any one, neither of which reaches past a `/`. A pattern longer than
 * {@link MOST_PATTERN_BYTES} matches no claim, so a rule that cannot be read lets nothing through.
 */
export declare function matches(pattern: string, claim: string): boolean;
