import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Which of a token's times is not accepted, and the end of the sentence it is, as the Rust crate
 * says it. They are asked in this order: what it lacks or does not write as a time, then its
 * expiry, its `nbf`, its `iat`, and last how they stand to each other.
 */
const TIMINGS = {
    expired: (): Message => messages.timingExpired(),
    not_yet: (): Message => messages.timingNotYet(),
    issued_ahead: (): Message => messages.timingIssuedAhead(),
    backward: (): Message => messages.timingBackward(),
    too_long: (): Message => messages.timingTooLong(),
    no_expiry: (): Message => messages.timingNoExpiry(),
    no_issue: (): Message => messages.timingNoIssue(),
    not_whole: (): Message => messages.timingNotWhole(),
} as const;

// What each refusal says of what it is about, the token's form or a claim, and of the time that is
// not accepted.
const SAID = {
    malformed: (what: string): Message => messages.refusedMalformed(what),
    wrong_signature: (): Message => messages.refusedWrongSignature(),
    outside_tolerance: (_: string, timing: Timing): Message =>
        messages.refusedOutsideTolerance(TIMINGS[timing]()),
    unusable_key: (): Message => messages.refusedUnusableKey(),
    unknown_key: (): Message => messages.refusedUnknownKey(),
    algorithm: (): Message => messages.refusedAlgorithm(),
    critical: (): Message => messages.refusedCritical(),
    unfit_key: (): Message => messages.refusedUnfitKey(),
    wrong_issuer: (): Message => messages.refusedWrongIssuer(),
    wrong_audience: (): Message => messages.refusedWrongAudience(),
    wrong_nonce: (): Message => messages.refusedWrongNonce(),
    stale_sign_in: (): Message => messages.refusedStaleSignIn(),
    wrong_claim: (what: string): Message => messages.refusedWrongClaim(what),
} as const;

/** The kind of a refusal: the name it has in every language. */
export type Kind = keyof typeof SAID;

/** Which of a token's times is not accepted: the name it has in every language. */
export type Timing = keyof typeof TIMINGS;

/** Every kind of refusal, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** Every timing, in the order the Rust crate declares them. */
export const TIMING_NAMES: readonly Timing[] = Object.keys(TIMINGS) as Timing[];

/** The kinds that name what they are about: the token's form, or a claim. */
const NAMING: ReadonlySet<Kind> = new Set<Kind>(['malformed', 'wrong_claim']);

/**
 * Why a token is refused.
 *
 * It says what is wrong in words an operator can act on, and nothing an attacker can: never which
 * byte of a signature differed, and never a value a token says. A claim is named only by the name
 * the caller gave it a pattern under.
 *
 * Answer every one of these the same way, such as with a 401, and keep the reason for your own log.
 */
export class Refused extends Error implements Says {
    override readonly name = 'Refused';
    readonly kind: Kind;
    /**
     * What a refusal of the token's form, or of a claim, is about: the token by its name in the
     * protocol, such as `id_token`, or the claim by the name its pattern was given under, `at_hash`
     * or `c_hash`. Every other refusal names nothing.
     */
    readonly what: string | undefined;
    /** Where the token's time is not accepted, which of its times. */
    readonly timing: Timing | undefined;
    /** What it says in no language. */
    readonly said: Said;

    // Only the refusal of a time says which, and one that does not has expired.
    constructor(kind: Kind, what = '', timing: Timing = 'expired') {
        const message = SAID[kind](what, timing);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.what = NAMING.has(kind) ? what : undefined;
        this.timing = kind === 'outside_tolerance' ? timing : undefined;
    }
}
