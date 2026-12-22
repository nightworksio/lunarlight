import type { SecretText } from '../../secret/src/index.ts';
/**
 * A subscription's URL as the browser handed it out: where its pushes are posted.
 *
 * It is a URL from a stranger that the application posts to on its own, so it is read within
 * {@link MOST_ENDPOINT_BYTES} and taken only over `https`, with a host and no login or fragment, as
 * `@nightworksio/lunarlight-http` reads an endpoint. Which push services a caller trusts is the
 * caller's to say, by the {@link Endpoint.host}. Its JSON is its origin alone: the rest is a
 * capability to push to one person's browser.
 */
export declare class Endpoint {
    #private;
    private constructor();
    /**
     * The endpoint `text`. It throws a {@link WebPushError} of `endpoint` where it is longer than
     * {@link MOST_ENDPOINT_BYTES} bytes of UTF-8, or not an `https` URL with a host and no login or
     * fragment.
     */
    static of(text: string): Endpoint;
    /**
     * Its origin, as a VAPID token's `aud` names it: `https://`, the host in lower case, and a port
     * that is not 443.
     */
    origin(): string;
    /**
     * Its host in lower case, without its port, an IPv6 literal in its brackets: what a caller
     * checks against the push services it trusts.
     */
    host(): string;
    /** The endpoint as it was given, for the client that posts to it. */
    expose(): string;
    /**
     * @internal The URL a request is sent to, as it was given: its origin plain and the rest a
     * secret where it starts with its origin as the origin is written, and the whole a secret where
     * it does not, as where its host is written in capitals. The secret is named `SHOWN`.
     */
    url(): SecretText;
    /** Its origin, and not the rest. */
    toJSON(): {
        readonly origin: string;
    };
}
