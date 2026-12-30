// A subscription's URL, read as a URL from a stranger that is posted to.

import { longerThan } from '@nightworksio/lunarlight-shared';
import { Base, BaseError, led } from '@nightworksio/lunarlight-http';
import type { SecretText } from '@nightworksio/lunarlight-secret';

import { MOST_ENDPOINT_BYTES } from './bounds.ts';
import { WebPushError } from './error.ts';
import { type PushService, serviceAt } from './service.ts';

const HTTPS = 'https://';

/**
 * What the path of an endpoint is named where it is redacted: a browser handed it over, and it
 * names that browser to its push service.
 */
const SHOWN = "a push endpoint's path";

/**
 * A subscription's URL as the browser handed it out: where its pushes are posted.
 *
 * It is a URL from a stranger that the application posts to on its own, so it is read within
 * {@link MOST_ENDPOINT_BYTES} and taken only over `https`, with a host and no login or fragment, as
 * `@nightworksio/lunarlight-http` reads an endpoint. {@link Endpoint.service} says which of the
 * push services browsers subscribe through it is at, if any, and `Subscription.known` refuses
 * one at none of them, so that a stranger cannot have the application post to a host of their
 * choosing. Its JSON is its origin alone: the rest is a capability to push to one person's
 * browser.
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
        // An IPv6 literal is in brackets, and its colons are no port's: the port's is the first
        // after them.
        const colon = authority.indexOf(':', authority.indexOf(']') + 1);
        return colon === -1 ? authority : authority.slice(0, colon);
    }

    /**
     * The push service it is at, by its host, at the port of `https`: one of `PUSH_SERVICES`, or
     * none.
     */
    service(): PushService | undefined {
        const host = this.host();
        // A service's endpoint names no port of its own.
        return this.origin() === HTTPS + host ? serviceAt(host) : undefined;
    }

    /** The endpoint as it was given, for the client that posts to it. */
    expose(): string {
        return this.#base.asStr();
    }

    /**
     * @internal The URL a request is sent to, as it was given: its origin plain and the rest a
     * secret where it starts with its origin as the origin is written, and the whole a secret where
     * it does not, as where its host is written in capitals. The secret is named `SHOWN`.
     */
    url(): SecretText {
        return led(this.expose(), SHOWN);
    }

    /** Its origin, and not the rest. */
    toJSON(): { readonly origin: string } {
        return { origin: this.origin() };
    }
}
