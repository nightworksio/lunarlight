// What each refusal says, word for word as the Rust crate says it, with `{what}` where the part of
// the delivery it is about, or what the store said, goes, and `{timing}` where the end of the
// sentence of the time that is not accepted goes.
const MESSAGES = {
    missing: 'the delivery carries no {what}',
    repeated: 'the delivery carries {what} more than once',
    malformed: "the delivery's {what} is not in its form",
    wrong_signature: 'no key verifies the delivery',
    outside_tolerance: "the delivery's time is not accepted: it {timing}",
    replayed: 'the delivery was accepted before',
    unidentified: 'nothing signed in the delivery says which delivery it is',
    unkept: 'whether the delivery was accepted before could not be kept: {what}',
    no_key: 'there is no key to verify the delivery with',
    unusable_key: 'a key is not written the way this vendor writes its keys',
    unknown_key: 'the delivery names a key that is not known here',
    unaddressed: 'the vendor signs the address it sends to, which was not given',
    algorithm: 'the token is signed with an algorithm that is not accepted',
    critical:
        'the token marks a member of its header as critical, an extension that is not understood',
    unfit_key:
        'the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take',
    wrong_issuer: 'the token was issued by someone else',
    wrong_audience: 'the token was issued for someone else',
    wrong_account: 'the token was issued to another account',
    wrong_nonce: 'the token was issued for another sign-in',
    stale_sign_in: 'the token says the user signed in longer ago than is accepted',
    wrong_claim: 'the token carries no accepted value of the claim {what}',
} as const;

/**
 * Which of a delivery's times is not accepted, and the end of the sentence it is, as the Rust crate
 * says it. A scheme that signs a time is `expired` or `issued_ahead`; a token's times are refused in
 * the order they are asked: what it lacks or does not write as a time, then its expiry, its `nbf`,
 * its `iat`, and last how they stand to each other.
 */
const TIMINGS = {
    expired: 'was signed too long ago, or has expired',
    not_yet: 'is not valid yet',
    issued_ahead: 'was signed or issued ahead of this clock',
    backward: 'expires before it was issued',
    too_long: 'is valid for longer than is accepted',
    no_expiry: 'says no time it expires',
    no_issue: 'says no time it was issued',
    not_whole: 'says a time that is not a whole number of seconds from 1970',
} as const;

/** The kind of a refusal: the name it has in every language. */
export type Kind = keyof typeof MESSAGES;

/** Which of a delivery's times is not accepted: the name it has in every language. */
export type Timing = keyof typeof TIMINGS;

/** Every kind of refusal. */
export const KINDS: readonly Kind[] = Object.keys(MESSAGES) as Kind[];

/** Every timing, in the order the Rust crate declares them. */
export const TIMING_NAMES: readonly Timing[] = Object.keys(TIMINGS) as Timing[];

/** The kinds of refusal that name what they are about. */
export const NAMING: readonly Kind[] = KINDS.filter((kind) => MESSAGES[kind].includes('{what}'));

/** The end of the sentence `timing` is. */
export function timingSays(timing: Timing): string {
    return TIMINGS[timing];
}

/**
 * Why a delivery is refused.
 *
 * It says what is wrong in words an operator can act on, and nothing an attacker can: never
 * which byte of a signature differed, and never a value that was presented. A header is
 * named, because its name is in the vendor's documentation.
 *
 * Answer every one of these the same way, such as with a 401, and keep the reason for your
 * own log.
 */
export class Refused extends Error {
    override readonly name = 'Refused';
    readonly kind: Kind;
    /** Where the delivery's time is not accepted, which of its times. */
    readonly timing: Timing | undefined;

    constructor(kind: Kind, what = '', timing?: Timing) {
        // Only the refusal of a time says `{timing}`, and one that does not say which has expired.
        const said = timing ?? 'expired';
        super(
            MESSAGES[kind].replace('{what}', () => what).replace('{timing}', () => TIMINGS[said]),
        );
        this.kind = kind;
        this.timing = kind === 'outside_tolerance' ? said : undefined;
    }
}

/** The refusal of a time that is not accepted, for the reason `timing` names. */
export function outside(timing: Timing): Refused {
    return new Refused('outside_tolerance', undefined, timing);
}
