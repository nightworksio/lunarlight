// Why a session's id is not drawn, its key not read, or a request refused, by the same kinds as in
// Rust.

import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Message, Said, Says, Sentence } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * What went wrong, by the name it has in every language. The first two refuse a request, which its
 * sender is told of; the rest are the caller's own input and the host's source of random bytes.
 */
export type Kind = 'cross_origin' | 'form_token' | 'bad_key' | 'bad_origin' | 'unrandom';

/** What each kind says, `because` what the source of random bytes said, where it said why. */
const SAID: Readonly<Record<Kind, (because?: string) => Message>> = {
    cross_origin: () => messages.refusedCrossOrigin(),
    form_token: () => messages.refusedFormToken(),
    bad_key: () => messages.unmadeBadKey(),
    bad_origin: () => messages.unmadeBadOrigin(),
    unrandom: (because) =>
        because === undefined ? messages.unmadeUnrandom() : messages.unmadeUnrandomBecause(because),
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What happened and what to do, for each kind. */
const EXPLAINED: Readonly<Record<Kind, () => readonly [what: Sentence, todo: Sentence]>> = {
    cross_origin: () => [messages.explainedCrossOriginWhat(), messages.explainedCrossOriginTodo()],
    form_token: () => [messages.explainedFormTokenWhat(), messages.explainedFormTokenTodo()],
    bad_key: () => [messages.explainedBadKeyWhat(), messages.explainedBadKeyTodo()],
    bad_origin: () => [messages.explainedBadOriginWhat(), messages.explainedBadOriginTodo()],
    unrandom: () => [messages.explainedUnrandomWhat(), messages.explainedUnrandomTodo()],
};

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Whether `kind` refuses a request, which its sender is told of, rather than the caller's own input
 * or a means of the host that failed, which is the application's to fix.
 */
export function refused(kind: Kind): boolean {
    return kind === 'cross_origin' || kind === 'form_token';
}

/** Why a session's id is not drawn, its key not read, or a request refused. */
export class SessionError extends Error implements Explain, Says {
    override readonly name = 'SessionError';
    /** What went wrong, the same in every language. */
    readonly kind: Kind;

    /** What it says in no language, what the source of random bytes said private in it. */
    readonly said: Said;
    readonly #message: Message;

    /** @internal */
    constructor(kind: Kind, cause?: string) {
        const message = SAID[kind](cause);
        super(message.english);
        this.kind = kind;
        this.said = message.said;
        this.#message = message;
    }

    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind]();
        const means = refused(this.kind) ? messages.explainedRefused() : messages.explainedUnmade();
        return Problem.saying(code, what, means, todo).withDetail(this.#message);
    }
}
