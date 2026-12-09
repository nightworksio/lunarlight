// What each refusal says, word for word as the Rust crate says it, with `{what}` where the part of
// the delivery it is about, or what the store said, goes.
const MESSAGES = {
    missing: 'the delivery carries no {what}',
    repeated: 'the delivery carries {what} more than once',
    malformed: "the delivery's {what} is not in its form",
    wrong_signature: 'no key verifies the delivery',
    outside_tolerance:
        'the delivery was signed too long ago or too far ahead; check that this clock is right',
    replayed: 'the delivery was accepted before',
    unidentified: 'nothing signed in the delivery says which delivery it is',
    unkept: 'whether the delivery was accepted before could not be kept: {what}',
    no_key: 'there is no key to verify the delivery with',
    unusable_key: 'a key is not written the way this vendor writes its keys',
    unknown_key: 'the delivery names a key that is not known here',
    unaddressed: 'the vendor signs the address it sends to, which was not given',
    algorithm: 'the token is signed with an algorithm that is not accepted',
    wrong_issuer: 'the token was issued by someone else',
    wrong_audience: 'the token was issued for someone else',
    wrong_account: 'the token was issued to another account',
    wrong_nonce: 'the token was issued for another sign-in',
    stale_sign_in: 'the token says the user signed in longer ago than is accepted',
    wrong_claim: 'the token carries no accepted value of the claim {what}',
} as const;

/** The kind of a refusal: the name it has in every language. */
export type Kind = keyof typeof MESSAGES;

/** Every kind of refusal. */
export const KINDS: readonly Kind[] = Object.keys(MESSAGES) as Kind[];

/** The kinds of refusal that name what they are about. */
export const NAMING: readonly Kind[] = KINDS.filter((kind) => MESSAGES[kind].includes('{what}'));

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

    constructor(kind: Kind, what = '') {
        super(MESSAGES[kind].replace('{what}', () => what));
        this.kind = kind;
    }
}
