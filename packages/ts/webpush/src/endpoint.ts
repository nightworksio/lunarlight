// A subscription's URL, read as a URL from a stranger that is posted to.

import { longerThan } from '@nightworksio/lunarlight-bytes';
import { Base, BaseError } from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { MOST_ENDPOINT_BYTES } from './bounds.ts';
import { WebPushError } from './error.ts';

const HTTPS = 'https://';

/**
 * A subscription's URL as the browser handed it out: where its pushes are posted.
 *
 * It is a URL from a stranger that the application posts to on its own, so it is read within
 * {@link MOST_ENDPOINT_BYTES} and taken only over `https`, with a host and no login or fragment, as
 * `@nightworksio/lunarlight-http` reads an endpoint. Which push services a caller trusts is the
 * caller's to say, by the {@link Endpoint.host}. Its JSON is its origin alone: the rest is a
 * capability to push to one person's browser.
 */
export class Endpoint {
    readonly #base: Base;

    private constructor(base: Base) {
        this.#base = base;
    }

    /**
     * The endpoint `text`. It throws a {@link WebPushError} of `endpoint` where it is longer than
     * {@link MOST_ENDPOINT_BYTES} bytes of UTF-8, or not an `https` URL with a host and no login or
     * fragment.
     */
    static of(text: string): Endpoint {
        if (longerThan(text, MOST_ENDPOINT_BYTES)) {
            throw new WebPushError('endpoint');
        }
        try {
            return new Endpoint(Base.endpoint(text, 'refused'));
        } catch (error) {
            throw error instanceof BaseError ? new WebPushError('endpoint') : error;
        }
    }

    /**
     * Its origin, as a VAPID token's `aud` names it: `https://`, the host in lower case, and a port
     * that is not 443.
     */
    origin(): string {
        return this.#base.origin();
    }

    /**
     * Its host in lower case, without its port, an IPv6 literal in its brackets: what a caller
     * checks against the push services it trusts.
     */
    host(): string {
        const authority = this.origin().slice(HTTPS.length);
        // An IPv6 literal is in brackets, and its colons are no port's.
        const bracket = authority.indexOf(']');
        return bracket === -1 ? (authority.split(':')[0] ?? '') : authority.slice(0, bracket + 1);
    }

    /** The endpoint as it was given, for the client that posts to it. */
    expose(): string {
        return this.#base.asStr();
    }

    /**
     * @internal The URL a request is sent to, as it was given: its origin plain and the rest a
     * secret where it starts with its origin as the origin is written, and the whole a secret where
     * it does not, as where its host is written in capitals.
     */
    url(): SecretText {
        const text = this.expose();
        const origin = this.origin();
        return text.startsWith(origin)
            ? SecretText.of(origin).thenSecret(Secret.of(text.slice(origin.length)))
            : SecretText.of(Secret.of(text));
    }

    /** Its origin, and not the rest. */
    toJSON(): { readonly origin: string } {
        return { origin: this.origin() };
    }
}
