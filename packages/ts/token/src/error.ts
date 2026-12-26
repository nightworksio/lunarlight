// Why a token is refused, or could not be made, by the same kinds as in Rust.

import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

import {
    FEWEST_DIGITS,
    FEWEST_KEY_BYTES,
    MOST_DIGITS,
    MOST_LIFE,
    MOST_NAME_BYTES,
    MOST_SUBJECT_BYTES,
    TOTP_DIGITS,
    TOTP_FEWEST_SECRET_BYTES,
    TOTP_MOST_DIGITS,
    TOTP_MOST_SECRET_BYTES,
    TOTP_MOST_STEP,
} from './bounds.ts';

/**
 * What went wrong, by the name it has in every language. The first ten are refusals of a
 * presented token, in the order `Keys.read` asks; the rest are the caller's own input and the
 * host's means.
 */
export type Kind =
    | 'malformed'
    | 'unknown_key'
    | 'wrong_algorithm'
    | 'bad_signature'
    | 'wrong_purpose'
    | 'wrong_issuer'
    | 'wrong_audience'
    | 'not_yet_valid'
    | 'expired'
    | 'already_used'
    | 'bad_key_id'
    | 'weak_key'
    | 'wrong_key'
    | 'bad_purpose'
    | 'bad_lasts'
    | 'bad_subject'
    | 'bad_issuer'
    | 'bad_audience'
    | 'bad_time'
    | 'bad_hash'
    | 'bad_digits'
    | 'bad_code'
    | 'bad_kept'
    | 'bad_secret'
    | 'bad_step'
    | 'bad_label'
    | 'crypto'
    | 'unrandom';

/** What each kind means, as a sentence without its full stop, word for word what the crate says. */
const SAYS: Readonly<Record<Kind, string>> = {
    malformed: 'the token is not written as a token is',
    unknown_key: 'the token names a key that is not held',
    wrong_algorithm: 'the token asks to be checked otherwise than its key is',
    bad_signature: "the token's signature does not hold",
    wrong_purpose: 'the token was made for another purpose',
    wrong_issuer: 'the token was made by another issuer',
    wrong_audience: 'the token is for another audience',
    not_yet_valid: 'the token is not valid yet',
    expired: 'the token has expired',
    already_used: 'the token was used before',
    bad_key_id: `a key id is not 1 to ${MOST_NAME_BYTES} ASCII letters, digits, \`-\` and \`_\`, or names two keys`,
    weak_key: `a shared key is shorter than the ${FEWEST_KEY_BYTES} bytes a token is signed with`,
    wrong_key: 'the key is not an Ed25519 key',
    bad_purpose: `the purpose is not 1 to ${MOST_NAME_BYTES} ASCII letters, digits, \`-\` and \`_\`, or is a standard type of JWT`,
    bad_lasts: `a token lasts from a second to ${MOST_LIFE} seconds`,
    bad_subject: `the subject is empty, or longer than ${MOST_SUBJECT_BYTES} bytes`,
    bad_issuer: `the issuer is empty, or longer than ${MOST_SUBJECT_BYTES} bytes`,
    bad_audience: `the audience is empty, or longer than ${MOST_SUBJECT_BYTES} bytes`,
    bad_time: 'the clock reads a time no token is written at',
    bad_hash: 'a kept hash is not `sha256:` and 64 lowercase hex digits',
    bad_digits: `a code has ${FEWEST_DIGITS} to ${MOST_DIGITS} digits, and a TOTP code ${TOTP_DIGITS} to ${TOTP_MOST_DIGITS}`,
    bad_code: 'the code is not as many ASCII digits as the codes have',
    bad_kept: 'a kept code is not `hmac-sha256:` and 64 lowercase hex digits',
    bad_secret: `a TOTP secret is not base32 of ${TOTP_FEWEST_SECRET_BYTES} to ${TOTP_MOST_SECRET_BYTES} bytes`,
    bad_step: `a TOTP step is not a whole number from 0 to ${TOTP_MOST_STEP}`,
    bad_label: `an authenticator app's issuer or account is empty, longer than ${MOST_SUBJECT_BYTES} bytes, or holds a \`:\``,
    crypto: 'the key could not sign or check the token',
    unrandom: 'no random bytes could be drawn',
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** The kinds that refuse a presented token, which its holder is told of. */
const REFUSALS: ReadonlySet<Kind> = new Set(KINDS.slice(0, 10));

/** What it means that a presented token is refused. */
const REFUSED = 'Whoever presented it is not let in, and nothing it opens was done.';

/** What to do about a refused token: it is no fault of the application. */
const ASK_AGAIN = 'Ask for a new link or token, and use it before it expires.';

/** What it means that the caller's own input was refused. */
const UNMADE = 'No token was made or read.';

/** What happened, what it means and what to do, for each kind. */
function explained(kind: Kind): readonly [string, string, string] {
    switch (kind) {
        case 'malformed':
        case 'unknown_key':
        case 'wrong_algorithm':
        case 'bad_signature':
            return [
                'The token is not one this application made.',
                REFUSED,
                'Use the link or the token as it was sent, whole; a link made under a key since retired opens nothing.',
            ];
        case 'wrong_purpose':
            return [
                'The token was made for something else.',
                REFUSED,
                'Use the link that was sent for this.',
            ];
        case 'wrong_issuer':
        case 'wrong_audience':
            return [
                'The token was made by, or for, somebody else.',
                REFUSED,
                'Present it to the application it was made for, and check the issuer and the audience this one names.',
            ];
        case 'not_yet_valid':
            return [
                'The token is not valid yet.',
                REFUSED,
                'Check that the clocks of the host that made it and of this one are set.',
            ];
        case 'expired':
            return ['The token has expired.', REFUSED, ASK_AGAIN];
        case 'already_used':
            return ['The token was used before, and is used once.', REFUSED, ASK_AGAIN];
        case 'bad_key_id':
        case 'weak_key':
        case 'wrong_key':
            return [
                'A key is not one tokens are signed or read with.',
                UNMADE,
                'Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key.',
            ];
        case 'bad_purpose':
        case 'bad_lasts':
        case 'bad_subject':
        case 'bad_issuer':
        case 'bad_audience':
            return [
                'What a token was asked to carry is outside what a token carries.',
                UNMADE,
                'Name the purpose by 1 to 64 letters, digits, `-` and `_`, and not as a standard type of JWT such as `at`, let it last from a second to 400 days, and keep a subject, an issuer and an audience from 1 to 128 bytes.',
            ];
        case 'bad_time':
            return [
                'The clock reads a time no token is written at.',
                UNMADE,
                "Check the host's clock.",
            ];
        case 'bad_hash':
            return [
                'A kept hash of a token is not written as one.',
                UNMADE,
                "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.",
            ];
        case 'bad_digits':
        case 'bad_code':
        case 'bad_kept':
            return [
                'A one-time code is not written as one.',
                UNMADE,
                'Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote.',
            ];
        case 'bad_secret':
            return [
                'A TOTP secret is not written as one.',
                UNMADE,
                'Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes.',
            ];
        case 'bad_step':
            return [
                'A TOTP step is not one a code is worked out at.',
                UNMADE,
                'Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered.',
            ];
        case 'bad_label':
            return [
                'An authenticator app cannot list a code under the name it was given.',
                UNMADE,
                'Name the application and the account by 1 to 128 bytes each, with no `:` in either.',
            ];
        case 'crypto':
            return [
                'The key could not sign or check a token here.',
                UNMADE,
                'Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.',
            ];
        default:
            return [
                'No random bytes could be drawn.',
                UNMADE,
                'Check that the host has a source of random bytes; no token is made from a weaker one.',
            ];
    }
}

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/**
 * Whether `kind` refuses a presented token, which its holder is told of, rather than the caller's
 * own input or a means of the host that failed, which is the application's to fix.
 */
export function refused(kind: Kind): boolean {
    return REFUSALS.has(kind);
}

/**
 * Why a token is refused, or could not be made. It never holds the token, nor says which part of
 * a forged one was wrong beyond its kind.
 */
export class TokenError extends Error implements Explain {
    override readonly name = 'TokenError';
    /** What went wrong, the same in every language. */
    readonly kind: Kind;

    /** @internal */
    constructor(kind: Kind, cause?: string) {
        super(cause === undefined ? SAYS[kind] : `${SAYS[kind]}: ${cause}`);
        this.kind = kind;
    }

    explain(code: Code): Problem {
        const [what, means, todo] = explained(this.kind);
        return new Problem(code, what, means, todo, this.message);
    }
}
