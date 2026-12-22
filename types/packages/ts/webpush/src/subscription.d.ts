import { Subscription as Keys } from '../../crypto/src/index.ts';
import { Secret } from '../../secret/src/index.ts';
import { Endpoint } from './endpoint.ts';
/**
 * What a browser hands its application when it subscribes to pushes: the push service's URL for
 * the subscription, and the two keys a payload is sealed for, `p256dh` and the `auth` secret.
 */
export declare class Subscription {
    /** Where its pushes are posted. */
    readonly endpoint: Endpoint;
    /** The keys a payload is sealed for. */
    readonly keys: Keys;
    constructor(endpoint: Endpoint, keys: Keys);
    /**
     * The subscription of the three values a browser writes: the endpoint, and the keys in
     * base64url, the `auth` secret a secret. A key written with base64's padding is the same key.
     * It throws a {@link WebPushError} of `endpoint`, which is asked first, and of `keys` where
     * `p256dh` or then `auth` cannot be read, with the key's refusal, which names the secret.
     */
    static fromBase64url(endpoint: string, p256dh: string, auth: Secret): Subscription;
    /**
     * The subscription of the JSON a browser's `PushSubscription.toJSON()` writes: an object with
     * the `endpoint` and the `keys` `p256dh` and `auth` as text. Other members, such as
     * `expirationTime`, are passed over, and of a member written twice the last is read, as the
     * Rust crate reads it. The auth secret is named `auth`. It throws a {@link WebPushError} of
     * `subscription` where the JSON is longer than {@link MOST_SUBSCRIPTION_BYTES} bytes, nested
     * deeper than is read, or not that shape, and as {@link Subscription.fromBase64url} refuses the
     * values.
     */
    static fromJson(json: string): Subscription;
}
