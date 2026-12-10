// What a browser hands its application when it subscribes to pushes.

import { jsonObject, longerThan } from '@nightworksio/lunarlight-bytes';
import {
    AgreementPublicKey,
    AuthSecret,
    KeyError,
    Subscription as Keys,
} from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';

import { MOST_SUBSCRIPTION_BYTES } from './bounds.ts';
import { Endpoint } from './endpoint.ts';
import { WebPushError } from './error.ts';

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
        // Read as the Rust crate reads it, with serde_json: within its depth, with half a character
        // escaped and a number past the largest there is refused, and the last of a member
        // written twice kept.
        if (longerThan(json, MOST_SUBSCRIPTION_BYTES)) {
            throw new WebPushError('subscription');
        }
        const object = jsonObject(json);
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

/** The member `name` of `value` where it is an object that has one of its own. */
function member(value: unknown, name: string): unknown {
    return typeof value === 'object' &&
        value !== null &&
        !Array.isArray(value) &&
        Object.hasOwn(value, name)
        ? (value as Record<string, unknown>)[name]
        : undefined;
}

/**
 * `text` without the one or two `=` base64 pads it with. Base64 pads with no more, so a third is no
 * padding, and is left for the key to be refused by.
 */
function unpadded(text: string): string {
    const once = text.endsWith('=') ? text.slice(0, -1) : text;
    return once.endsWith('=') ? once.slice(0, -1) : once;
}
