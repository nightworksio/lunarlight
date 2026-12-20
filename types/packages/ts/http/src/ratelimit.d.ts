import { type Headers } from './retry.ts';
/**
 * How long until the service's rate limit lets another request through, in nanoseconds, as the
 * rate-limit fields of `headers` say: the first of `RateLimit-Reset`, `X-RateLimit-Reset-After`,
 * which names the seconds to wait, and `X-RateLimit-Reset` that can be read.
 *
 * A reset is the seconds to wait, the moment the limit resets as seconds since 1970, or that
 * moment as an RFC 3339 timestamp or an HTTP date. The moment is measured from the response's
 * `Date`. Nothing where none is sent or none can be read, and nothing for a moment where the
 * response has no `Date` or the moment is before it.
 */
export declare function rateLimitReset(headers: Headers): bigint | undefined;
/**
 * How many more requests the service's rate limit lets through before it resets, as
 * `RateLimit-Remaining` or else `X-RateLimit-Remaining` counts them: the first of the two that is a
 * count, and nothing where neither is.
 */
export declare function remaining(headers: Headers): bigint | undefined;
/** Whether the service's rate limit says no request is left, as {@link remaining} counts them. */
export declare function noneLeft(headers: Headers): boolean;
/**
 * The count `text` names, `0` or `4999`: digits alone, between spaces and tabs, of at most what 64
 * bits hold, as HTTP writes a count of requests or a length.
 */
export declare function count(text: string | undefined): bigint | undefined;
