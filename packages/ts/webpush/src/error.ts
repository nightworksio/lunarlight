// Why a push request was not written, by the same kinds as in Rust.

import { type CryptoError, type KeyError, MOST_PUSH_BYTES } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

import {
    MOST_ENDPOINT_BYTES,
    MOST_SUBSCRIPTION_BYTES,
    MOST_TOPIC_CHARS,
    MOST_TTL,
} from './bounds.ts';

/** What went wrong, by the name it has in every language. */
export type Kind =
    | 'endpoint'
    | 'subscription'
    | 'keys'
    | 'topic'
    | 'ttl'
    | 'too_long'
    | 'lifetime'
    | 'sealing'
    | 'signing';

/** What each kind means, word for word what the crate says. */
const SAYS: Readonly<Record<Kind, string>> = {
    endpoint: `the endpoint is not an https URL with a host, no login and no fragment, of at most ${MOST_ENDPOINT_BYTES} bytes`,
    subscription: `the subscription is not a JSON object of at most ${MOST_SUBSCRIPTION_BYTES} bytes with an endpoint and the keys p256dh and auth as text`,
    keys: "the browser's p256dh or auth cannot be read",
    topic: `a topic is 1 to ${MOST_TOPIC_CHARS} letters, digits, - and _`,
    ttl: `a push service keeps a message for at most ${MOST_TTL} seconds`,
    too_long: `the payload and its padding are longer than the ${MOST_PUSH_BYTES} bytes a push message holds`,
    lifetime: 'a VAPID token is good for at least a second and at most 24 hours',
    sealing: 'the payload could not be sealed for the browser',
    signing: 'the VAPID token could not be signed with the key',
};

/** Every kind, in the order Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** What every refusal means: nothing went to the push service. */
const UNSENT = 'Nothing was sent to the push service.';

/** What happened and what to do, for each kind. */
const EXPLAINED: Readonly<Record<Kind, readonly [string, string]>> = {
    endpoint: [
        "The subscription's endpoint is not a push service's URL.",
        "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login.",
    ],
    subscription: [
        'The subscription is not one a browser writes.',
        "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth.",
    ],
    keys: [
        "The subscription's keys cannot be read.",
        'Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url.',
    ],
    topic: [
        'The topic is not one a push service takes.',
        'Name the topic with 1 to 32 letters, digits, - and _.',
    ],
    ttl: [
        'The message is asked to be kept longer than a push service reads.',
        'Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked.',
    ],
    too_long: [
        'The message is too long for one push.',
        'Send less in the message, or less padding, and have the service worker fetch the rest when it arrives.',
    ],
    lifetime: [
        'The VAPID token would not last as long as a push service allows.',
        'Have each token last at least a second and at most 24 hours; 12 hours is usual.',
    ],
    sealing: [
        'The message could not be sealed for the browser.',
        'Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes.',
    ],
    signing: [
        "The VAPID token could not be signed with the application server's key.",
        'Give the key with its own public half, as the Web Push library that made it wrote the pair.',
    ],
};

/** What `kind` means, as the crate says it. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/**
 * Why a push request was not written: what was wrong, and the refusal of a key or of the
 * implementation of the ports beneath it where that is why. Nothing was sent to the push service.
 *
 * It never holds what was refused: an endpoint and a subscription's keys are a capability to push
 * to one person's browser, so it names what kind of thing was wrong, as the Rust crate's does.
 */
export class WebPushError extends Error implements Explain {
    override readonly name = 'WebPushError';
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
        super(cause === undefined ? SAYS[kind] : `${SAYS[kind]}: ${cause.message}`, { cause });
        this.kind = kind;
        this.key = refusal.key;
        this.crypto = refusal.crypto;
    }

    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind];
        return new Problem(code, what, UNSENT, todo, this.message);
    }
}
