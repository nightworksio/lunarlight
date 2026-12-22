import type { Clock } from '../../clock/src/index.ts';
import { type Sign, type Subject, type Subscription as Keys, type VapidKey } from '../../crypto/src/index.ts';
import type { Bytes } from '../../bytes/src/index.ts';
import { type HttpRequest } from '../../http/src/index.ts';
import type { Message } from './message.ts';
import type { Subscription } from './subscription.ts';
/**
 * The payload and its padding sealed for a browser, as RFC 8291 has it: `sealPush` of
 * `@nightworksio/lunarlight-crypto-rustcrypto`, or a caller's own.
 */
export type Seal = (to: Keys, plain: Uint8Array, padding: number) => Promise<Bytes>;
/** What a sender is made with beside its clock, key and contact. */
export interface Options {
    /** How long each token lasts, in seconds: {@link VAPID_LIFETIME} where none is given. */
    readonly lifetime?: number;
    /** What signs the token: `sign` of `@nightworksio/lunarlight-crypto-rustcrypto` where none is given. */
    readonly sign?: Sign;
    /** What seals the payload: `sealPush` of `@nightworksio/lunarlight-crypto-rustcrypto` where none is given. */
    readonly seal?: Seal;
}
/**
 * The application server: its VAPID key and contact, with what signs, seals and tells the time,
 * which writes the whole request a push service takes for a message to a subscription.
 *
 * A push is one `POST` to the endpoint, and every part of it has to be right for the push service
 * to take it and the browser to read it, so it is written here whole, and nothing is sent: the
 * caller sends it through whatever client it has, and reads the answer with `Answer.read`. The
 * payload is sealed under a key pair made for each message, so no two requests are the same.
 */
export declare class Sender {
    #private;
    /** The sender with `key` and `contact`, whose tokens are counted from the time `clock` gives. */
    constructor(clock: Clock, key: VapidKey, contact: Subject, options?: Options);
    /** The same sender, its tokens lasting `seconds`. */
    lasting(seconds: number): Sender;
    /** The key it signs with, whose public half a browser subscribes with. */
    key(): VapidKey;
    /**
     * The request that pushes `message` to `to`, which the caller's client sends: a `POST` to its
     * endpoint, all of it but its origin held as a secret, with the `TTL` in whole
     * seconds, the `Urgency`, the `Topic` where there is one, and with a payload the body sealed in
     * `aes128gcm` with its `Content-Encoding`, and the VAPID `Authorization`. It reads at most
     * {@link MOST_ANSWER_BYTES} of the answer. What the caller asked is checked before anything is
     * sealed or signed.
     *
     * It throws a {@link WebPushError} of `ttl`, `too_long`, `endpoint` where the endpoint's origin
     * is longer than a token names, `lifetime`, `sealing` and `signing`, in that order.
     */
    request(to: Subscription, message: Message): Promise<HttpRequest>;
    /** The key by its public half, the contact and the lifetime, and never the private half. */
    toJSON(): {
        readonly key: string;
        readonly contact: string;
        readonly lifetime: number;
    };
}
