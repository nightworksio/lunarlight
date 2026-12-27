// Why a token is refused, or could not be made, by the same kinds as in Rust.

import { CryptoError } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    type Message,
    type Said,
    type Says,
    type Sentence,
    messageOf,
} from '@nightworksio/lunarlight-said';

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
import * as messages from './messages.ts';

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

/** What the host's means threw: its words, or an error of this kit, which says it by its id. */
type Thrown = string | (Error & Says);

/** What a key that could not sign or check says, `because` what was thrown. */
function unsigned(because: Thrown): Message {
    return typeof because === 'string'
        ? messages.thrownCrypto(because)
        : messages.thrownCryptoNamed(because.name, messageOf(because));
}

/** What each kind says, `because` what the host's means threw, where one failed. */
const SAID: Readonly<Record<Kind, (because?: Thrown) => Message>> = {
    malformed: () => messages.refusedMalformed(),
    unknown_key: () => messages.refusedUnknownKey(),
    wrong_algorithm: () => messages.refusedWrongAlgorithm(),
    bad_signature: () => messages.refusedBadSignature(),
    wrong_purpose: () => messages.refusedWrongPurpose(),
    wrong_issuer: () => messages.refusedWrongIssuer(),
    wrong_audience: () => messages.refusedWrongAudience(),
    not_yet_valid: () => messages.refusedNotYetValid(),
    expired: () => messages.refusedExpired(),
    already_used: () => messages.refusedAlreadyUsed(),
    bad_key_id: () => messages.unmadeBadKeyId(MOST_NAME_BYTES),
    weak_key: () => messages.unmadeWeakKey(FEWEST_KEY_BYTES),
    wrong_key: () => messages.unmadeWrongKey(),
    bad_purpose: () => messages.unmadeBadPurpose(MOST_NAME_BYTES),
    bad_lasts: () => messages.unmadeBadLasts(MOST_LIFE),
    bad_subject: () => messages.unmadeBadSubject(MOST_SUBJECT_BYTES),
    bad_issuer: () => messages.unmadeBadIssuer(MOST_SUBJECT_BYTES),
    bad_audience: () => messages.unmadeBadAudience(MOST_SUBJECT_BYTES),
    bad_time: () => messages.unmadeBadTime(),
    bad_hash: () => messages.unmadeBadHash(),
    bad_digits: () =>
        messages.unmadeBadDigits(FEWEST_DIGITS, MOST_DIGITS, TOTP_DIGITS, TOTP_MOST_DIGITS),
    bad_code: () => messages.unmadeBadCode(),
    bad_kept: () => messages.unmadeBadKept(),
    bad_secret: () => messages.unmadeBadSecret(TOTP_FEWEST_SECRET_BYTES, TOTP_MOST_SECRET_BYTES),
    bad_step: () => messages.unmadeBadStep(TOTP_MOST_STEP),
    bad_label: () => messages.unmadeBadLabel(MOST_SUBJECT_BYTES),
    crypto: (because) => (because === undefined ? messages.unmadeCrypto() : unsigned(because)),
    unrandom: (because) =>
        because === undefined
            ? messages.unmadeUnrandom()
            : messages.thrownUnrandom(String(because)),
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** The kinds that refuse a presented token, which its holder is told of. */
const REFUSALS: ReadonlySet<Kind> = new Set(KINDS.slice(0, 10));

/**
 * What happened and what to do, for each kind. Every refusal of a presented token is one sentence:
 * an answer that tells an expired token from a forged one tells whoever stole one that it was good.
 * Which it was is the problem's detail, for the log.
 */
function explained(kind: Kind): readonly [what: Sentence, todo: Sentence] {
    if (refused(kind)) {
        return [messages.explainedRefusedWhat(), messages.explainedRefusedTodo()];
    }
    switch (kind) {
        case 'bad_key_id':
        case 'weak_key':
        case 'wrong_key':
            return [messages.explainedKeyWhat(), messages.explainedKeyTodo()];
        case 'bad_purpose':
        case 'bad_lasts':
        case 'bad_subject':
        case 'bad_issuer':
        case 'bad_audience':
            return [messages.explainedCarriedWhat(), messages.explainedCarriedTodo()];
        case 'bad_time':
            return [messages.explainedTimeWhat(), messages.explainedTimeTodo()];
        case 'bad_hash':
            return [messages.explainedHashWhat(), messages.explainedHashTodo()];
        case 'bad_digits':
        case 'bad_code':
        case 'bad_kept':
            return [messages.explainedCodeWhat(), messages.explainedCodeTodo()];
        case 'bad_secret':
            return [messages.explainedSecretWhat(), messages.explainedSecretTodo()];
        case 'bad_step':
            return [messages.explainedStepWhat(), messages.explainedStepTodo()];
        case 'bad_label':
            return [messages.explainedLabelWhat(), messages.explainedLabelTodo()];
        case 'crypto':
            return [messages.explainedCryptoWhat(), messages.explainedCryptoTodo()];
        default:
            return [messages.explainedUnrandomWhat(), messages.explainedUnrandomTodo()];
    }
}

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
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
export class TokenError extends Error implements Explain, Says {
    override readonly name = 'TokenError';
    /** What went wrong, the same in every language. */
    readonly kind: Kind;

    /** What it says in no language, what the host's means said private in it. */
    readonly said: Said;
    readonly #message: Message;

    /** @internal */
    constructor(kind: Kind, cause?: Thrown) {
        const message = SAID[kind](cause);
        super(message.english);
        this.kind = kind;
        this.said = message.said;
        this.#message = message;
    }

    explain(code: Code): Problem {
        const [what, todo] = explained(this.kind);
        const means = refused(this.kind)
            ? messages.explainedRefusedMeans()
            : messages.explainedUnmade();
        return Problem.saying(code, what, means, todo).withDetail(this.#message);
    }
}

/** The refusal of a key that could not sign or check, as the means to that threw `error`. */
export function unsignable(error: unknown): TokenError {
    return new TokenError('crypto', error instanceof CryptoError ? error : String(error));
}
