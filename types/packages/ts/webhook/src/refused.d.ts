declare const MESSAGES: {
    readonly missing: "the delivery carries no {what}";
    readonly repeated: "the delivery carries {what} more than once";
    readonly malformed: "the delivery's {what} is not in its form";
    readonly wrong_signature: "no key verifies the delivery";
    readonly outside_tolerance: "the delivery's time is not accepted: it {timing}";
    readonly replayed: "the delivery was accepted before";
    readonly unidentified: "nothing signed in the delivery says which delivery it is";
    readonly unkept: "whether the delivery was accepted before could not be kept: {what}";
    readonly no_key: "there is no key to verify the delivery with";
    readonly unusable_key: "a key is not written the way this vendor writes its keys";
    readonly unknown_key: "the delivery names a key that is not known here";
    readonly unaddressed: "the vendor signs the address it sends to, which was not given";
    readonly algorithm: "the token is signed with an algorithm that is not accepted";
    readonly critical: "the token marks a member of its header as critical, an extension that is not understood";
    readonly unfit_key: "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take";
    readonly wrong_issuer: "the token was issued by someone else";
    readonly wrong_audience: "the token was issued for someone else";
    readonly wrong_account: "the token was issued to another account";
    readonly wrong_nonce: "the token was issued for another sign-in";
    readonly stale_sign_in: "the token says the user signed in longer ago than is accepted";
    readonly wrong_claim: "the token carries no accepted value of the claim {what}";
};
/**
 * Which of a delivery's times is not accepted, and the end of the sentence it is, as the Rust crate
 * says it. A scheme that signs a time is `expired` or `issued_ahead`; a token's times are refused in
 * the order they are asked: what it lacks or does not write as a time, then its expiry, its `nbf`,
 * its `iat`, and last how they stand to each other.
 */
declare const TIMINGS: {
    readonly expired: "was signed too long ago, or has expired";
    readonly not_yet: "is not valid yet";
    readonly issued_ahead: "was signed or issued ahead of this clock";
    readonly backward: "expires before it was issued";
    readonly too_long: "is valid for longer than is accepted";
    readonly no_expiry: "says no time it expires";
    readonly no_issue: "says no time it was issued";
    readonly not_whole: "says a time that is not a whole number of seconds from 1970";
};
/** The kind of a refusal: the name it has in every language. */
export type Kind = keyof typeof MESSAGES;
/** Which of a delivery's times is not accepted: the name it has in every language. */
export type Timing = keyof typeof TIMINGS;
/** Every kind of refusal. */
export declare const KINDS: readonly Kind[];
/** Every timing, in the order the Rust crate declares them. */
export declare const TIMING_NAMES: readonly Timing[];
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
export declare class Refused extends Error {
    readonly name = "Refused";
    readonly kind: Kind;
    /** Where the delivery's time is not accepted, which of its times. */
    readonly timing: Timing | undefined;
    constructor(kind: Kind, what?: string, timing?: Timing);
}
/** The refusal of a time that is not accepted, for the reason `timing` names. */
export declare function outside(timing: Timing): Refused;
export {};
