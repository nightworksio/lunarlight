// Why a push request was not written, by the same kinds as in Rust.

import { type CryptoError, type KeyError, MOST_PUSH_BYTES } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    type Message,
    type Said,
    type Says,
    type Sentence,
    messageOf,
} from '@nightworksio/lunarlight-said';

import {
    MOST_ENDPOINT_BYTES,
    MOST_SUBSCRIPTION_BYTES,
    MOST_TOPIC_CHARS,
    MOST_TTL,
} from './bounds.ts';
import * as messages from './messages.ts';

/** What went wrong, by the name it has in every language. */
export type Kind =
    | 'endpoint'
    | 'service'
    | 'subscription'
    | 'keys'
    | 'topic'
    | 'ttl'
    | 'too_long'
    | 'lifetime'
    | 'sealing'
    | 'signing';

/** What each kind means, as the crate's catalog says it. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    endpoint: () => messages.kindEndpoint(MOST_ENDPOINT_BYTES),
    service: messages.kindService,
    subscription: () => messages.kindSubscription(MOST_SUBSCRIPTION_BYTES),
    keys: messages.kindKeys,
    topic: () => messages.kindTopic(MOST_TOPIC_CHARS),
    ttl: () => messages.kindTtl(MOST_TTL),
    too_long: () => messages.kindTooLong(MOST_PUSH_BYTES),
    lifetime: messages.kindLifetime,
    sealing: messages.kindSealing,
    signing: messages.kindSigning,
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What happened and what to do, for each kind. */
const EXPLAINED: Readonly<Record<Kind, () => readonly [Sentence, Sentence]>> = {
    endpoint: () => [messages.explainedEndpointWhat(), messages.explainedEndpointTodo()],
    service: () => [messages.explainedServiceWhat(), messages.explainedServiceTodo()],
    subscription: () => [
        messages.explainedSubscriptionWhat(),
        messages.explainedSubscriptionTodo(),
    ],
    keys: () => [messages.explainedKeysWhat(), messages.explainedKeysTodo()],
    topic: () => [messages.explainedTopicWhat(), messages.explainedTopicTodo()],
    ttl: () => [messages.explainedTtlWhat(), messages.explainedTtlTodo()],
    too_long: () => [messages.explainedTooLongWhat(), messages.explainedTooLongTodo()],
    lifetime: () => [messages.explainedLifetimeWhat(), messages.explainedLifetimeTodo()],
    sealing: () => [messages.explainedSealingWhat(), messages.explainedSealingTodo()],
    signing: () => [messages.explainedSigningWhat(), messages.explainedSigningTodo()],
};

/** What `kind` means, as the crate says it. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Why a push request was not written: what was wrong, and the refusal of a key or of the
 * implementation of the ports beneath it where that is why. Nothing was sent to the push service.
 *
 * It never holds what was refused: an endpoint and a subscription's keys are a capability to push
 * to one person's browser, so it names what kind of thing was wrong, as the Rust crate's does.
 */
export class WebPushError extends Error implements Explain, Says {
    override readonly name = 'WebPushError';
    /** What it says, in no language. */
    readonly said: Said;
    readonly #message: Message;
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** The refusal of a browser's key, where that is why. */
    readonly key: KeyError | undefined;
    /** The refusal of the implementation of the ports, where that is why. */
    readonly crypto: CryptoError | undefined;

    /** @internal */
    constructor(
        kind: Kind,
        refusal: { readonly key?: KeyError; readonly crypto?: CryptoError } = {},
    ) {
        const cause = refusal.key ?? refusal.crypto;
        const what = SAID[kind]();
        const message = cause === undefined ? what : messages.because(what, messageOf(cause));
        super(message.english, { cause });
        this.said = message.said;
        this.#message = message;
        this.kind = kind;
        this.key = refusal.key;
        this.crypto = refusal.crypto;
    }

    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind]();
        return Problem.saying(code, what, messages.explainedUnsent(), todo).withDetail(
            this.#message,
        );
    }
}
