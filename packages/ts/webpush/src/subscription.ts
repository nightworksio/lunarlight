// What a browser hands its application when it subscribes to pushes.

import {
    AgreementPublicKey,
    AuthSecret,
    KeyError,
    Subscription as Keys,
} from '@nightworksio/lunarlight-crypto';
import { JsonError, Limits, parse } from '@nightworksio/lunarlight-json';
import { Secret } from '@nightworksio/lunarlight-secret';

import { MOST_SUBSCRIPTION_BYTES } from './bounds.ts';
import { Endpoint } from './endpoint.ts';
import { WebPushError } from './error.ts';

/**
 * How many arrays and objects may be open at once in a subscription's JSON, as the Rust crate's
 * reader reads it: 127, and no more.
 */
const DEPTH = 127;

/** The name the auth secret is held under, where the caller gives none. */
const AUTH = 'auth';

/**
 * What a browser hands its application when it subscribes to pushes: the push service's URL for
 * the subscription, and the two keys a payload is sealed for, `p256dh` and the `auth` secret.
 */
export class Subscription {
    /** Where its pushes are posted. */
    readonly endpoint: Endpoint;
    /** The keys a payload is sealed for. */
    readonly keys: Keys;

    constructor(endpoint: Endpoint, keys: Keys) {
        this.endpoint = endpoint;
        this.keys = keys;
    }

    /**
     * The subscription of the three values a browser writes: the endpoint, and the keys in
     * base64url, the `auth` secret a secret. A key written with base64's padding is the same key.
     * It throws a {@link WebPushError} of `endpoint`, which is asked first, and of `keys` where
     * `p256dh` or then `auth` cannot be read, with the key's refusal, which names the secret.
     */
    static fromBase64url(endpoint: string, p256dh: string, auth: Secret): Subscription {
        const read = Endpoint.of(endpoint);
        try {
            const point = AgreementPublicKey.fromBase64url(unpadded(p256dh));
            const bare = unpadded(auth.expose());
            const secret = AuthSecret.fromBase64url(
                auth.name === undefined ? Secret.of(bare) : Secret.named(auth.name, bare),
            );
            return new Subscription(read, new Keys(point, secret));
        } catch (error) {
            throw error instanceof KeyError ? new WebPushError('keys', { key: error }) : error;
        }
    }

    /**
     * The subscription of the JSON a browser's `PushSubscription.toJSON()` writes: an object with
     * the `endpoint` and the `keys` `p256dh` and `auth` as text. Other members, such as
     * `expirationTime`, are passed over, and of a member written twice the last is read, as the
     * Rust crate reads it. The auth secret is named `auth`. It throws a {@link WebPushError} of
     * `subscription` where the JSON is longer than {@link MOST_SUBSCRIPTION_BYTES} bytes, nested
     * deeper than is read, or not that shape, and as {@link Subscription.fromBase64url} refuses the
     * values.
     */
    static fromJson(json: string): Subscription {
        // The text is held to the bounds and the grammar first, by the reader that keeps to Rust's;
        // what it says is then read as `JSON.parse` keeps a member written twice, the last.
        try {
            parse(json, new Limits().bytes(MOST_SUBSCRIPTION_BYTES).depth(DEPTH));
        } catch (error) {
            throw error instanceof JsonError ? new WebPushError('subscription') : error;
        }
        const object = member(JSON.parse(json) as unknown, undefined);
        const keys = member(object, 'keys');
        const endpoint = member(object, 'endpoint');
        const p256dh = member(keys, 'p256dh');
        const auth = member(keys, AUTH);
        if (
            typeof endpoint !== 'string' ||
            typeof p256dh !== 'string' ||
            typeof auth !== 'string'
        ) {
            throw new WebPushError('subscription');
        }
        return Subscription.fromBase64url(endpoint, p256dh, Secret.named(AUTH, auth));
    }
}

/** The member `name` of `value` where it is an object, or `value` itself where no name is given. */
function member(value: unknown, name: string | undefined): unknown {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
        return undefined;
    }
    return name === undefined
        ? value
        : Object.hasOwn(value, name)
          ? (value as Record<string, unknown>)[name]
          : undefined;
}

/** `text` without the `=` base64 pads it with. */
function unpadded(text: string): string {
    let end = text.length;
    while (end > 0 && text[end - 1] === '=') {
        end -= 1;
    }
    return text.slice(0, end);
}
