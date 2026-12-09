// The whole request a push service takes for a message to a subscription.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    Claims,
    CryptoError,
    MOST_PUSH_BYTES,
    type Sign,
    type Subject,
    type Subscription as Keys,
    VAPID_LIFETIME,
    VapidError,
    type VapidKey,
    vapidAuthorization,
    vapidToken,
} from '@nightworksio/lunarlight-crypto';
import { sealPush, sign } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { MOST_ANSWER_BYTES, MOST_TTL } from './bounds.ts';
import { WebPushError } from './error.ts';
import type { Message } from './message.ts';
import type { Subscription } from './subscription.ts';

/**
 * The payload and its padding sealed for a browser, as RFC 8291 has it: `sealPush` of
 * `@nightworksio/lunarlight-crypto-rustcrypto`, or a caller's own.
 */
export type Seal = (to: Keys, plain: Uint8Array, padding: number) => Promise<Uint8Array>;

/**
 * A push, as the caller's client sends it: a `POST` to the URL, which is the endpoint with all but
 * its origin held as a secret, with the headers in order, and the sealed body, where there is one,
 * as bytes. It reads at most `mostBytes` of the answer.
 */
export interface PushRequest {
    readonly method: 'POST';
    readonly url: SecretText;
    readonly headers: readonly (readonly [string, SecretText])[];
    readonly body: Uint8Array | undefined;
    readonly mostBytes: number;
}

/** What a sender is made with beside its clock, key and contact. */
export interface Options {
    /** How long each token lasts, in seconds: {@link VAPID_LIFETIME} where none is given. */
    readonly lifetime?: number;
    /** What signs the token: `sign` of `@nightworksio/lunarlight-crypto-rustcrypto` where none is given. */
    readonly sign?: Sign;
    /** What seals the payload: `sealPush` of `@nightworksio/lunarlight-crypto-rustcrypto` where none is given. */
    readonly seal?: Seal;
}

const sealed: Seal = (to, plain, padding) => sealPush(to, plain, padding);

/**
 * The application server: its VAPID key and contact, with what signs, seals and tells the time,
 * which writes the whole request a push service takes for a message to a subscription.
 *
 * A push is one `POST` to the endpoint, and every part of it has to be right for the push service
 * to take it and the browser to read it, so it is written here whole, and nothing is sent: the
 * caller sends it through whatever client it has, and reads the answer with `Answer.read`. The
 * payload is sealed under a key pair made for each message, so no two requests are the same.
 */
export class Sender {
    readonly #clock: Clock;
    readonly #key: VapidKey;
    readonly #contact: Subject;
    readonly #lifetime: number;
    readonly #sign: Sign;
    readonly #seal: Seal;

    /** The sender with `key` and `contact`, whose tokens are counted from the time `clock` gives. */
    constructor(clock: Clock, key: VapidKey, contact: Subject, options: Options = {}) {
        this.#clock = clock;
        this.#key = key;
        this.#contact = contact;
        this.#lifetime = options.lifetime ?? VAPID_LIFETIME;
        this.#sign = options.sign ?? sign;
        this.#seal = options.seal ?? sealed;
    }

    /** The same sender, its tokens lasting `seconds`. */
    lasting(seconds: number): Sender {
        return new Sender(this.#clock, this.#key, this.#contact, {
            lifetime: seconds,
            sign: this.#sign,
            seal: this.#seal,
        });
    }

    /** The key it signs with, whose public half a browser subscribes with. */
    key(): VapidKey {
        return this.#key;
    }

    /**
     * The request that pushes `message` to `to`: a `POST` to its endpoint with the `TTL` in whole
     * seconds, the `Urgency`, the `Topic` where there is one, and with a payload the body sealed in
     * `aes128gcm` with its `Content-Encoding`, and the VAPID `Authorization`. It reads at most
     * {@link MOST_ANSWER_BYTES} of the answer. What the caller asked is checked before anything is
     * sealed or signed.
     *
     * It throws a {@link WebPushError} of `ttl`, `too_long`, `endpoint` where the endpoint's origin
     * is longer than a token names, `lifetime`, `sealing` and `signing`, in that order.
     */
    async request(to: Subscription, message: Message): Promise<PushRequest> {
        const ttl = message.ttl();
        if (!Number.isFinite(ttl) || ttl < 0 || Math.floor(ttl) > MOST_TTL) {
            throw new WebPushError('ttl');
        }
        const payload = message.payload();
        const padding = message.padding();
        if (
            payload !== undefined &&
            (!Number.isSafeInteger(padding) ||
                padding < 0 ||
                payload.length > MOST_PUSH_BYTES - padding)
        ) {
            throw new WebPushError('too_long');
        }
        let claims: Claims;
        try {
            claims = Claims.of(
                to.endpoint.origin(),
                this.#contact,
                this.#clock.now(),
                this.#lifetime,
            );
        } catch (error) {
            if (error instanceof VapidError) {
                throw new WebPushError(error.kind === 'lifetime' ? 'lifetime' : 'endpoint');
            }
            throw error;
        }
        let body: Uint8Array | undefined;
        try {
            body = payload === undefined ? undefined : await this.#seal(to.keys, payload, padding);
        } catch (error) {
            throw refused('sealing', error);
        }
        let token;
        try {
            token = await vapidToken(this.#sign, this.#key, claims);
        } catch (error) {
            throw refused('signing', error);
        }
        const headers: (readonly [string, SecretText])[] = [
            ['TTL', SecretText.of(String(Math.floor(ttl)))],
            ['Urgency', SecretText.of(message.urgency())],
        ];
        const topic = message.topic();
        if (topic !== undefined) {
            headers.push(['Topic', SecretText.of(topic.text())]);
        }
        if (body !== undefined) {
            headers.push(['Content-Encoding', SecretText.of('aes128gcm')]);
            headers.push(['Content-Type', SecretText.of('application/octet-stream')]);
        }
        headers.push(['Authorization', SecretText.of(vapidAuthorization(token, this.#key))]);
        return {
            method: 'POST',
            url: to.endpoint.url(),
            headers,
            body,
            mostBytes: MOST_ANSWER_BYTES,
        };
    }

    /** The key by its public half, the contact and the lifetime, and never the private half. */
    toJSON(): { readonly key: string; readonly contact: string; readonly lifetime: number } {
        return {
            key: this.#key.applicationServerKey(),
            contact: this.#contact.text(),
            lifetime: this.#lifetime,
        };
    }
}

/** The refusal `error` of a port, as the kind `kind`; what is no port's refusal is thrown as it is. */
function refused(kind: 'sealing' | 'signing', error: unknown): unknown {
    return error instanceof CryptoError ? new WebPushError(kind, { crypto: error }) : error;
}
