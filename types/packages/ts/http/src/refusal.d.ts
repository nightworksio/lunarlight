import { type HttpResponse } from './response.ts';
/**
 * The kind of refusal a service's answer is, by the names every language gives them:
 *
 * - `unauthorized`: `401`, or a `403` that asks for no wait and leaves requests;
 * - `quota`: `402`, an account that has spent what it may, which a wait does not cure;
 * - `rate_limited`: `429`, or a `403` that asks for a wait or says no request is left, as
 *   {@link rateLimited} reads one;
 * - `overloaded`: `503`, a service that cannot answer now;
 * - `too_large`: `413`;
 * - `gone`: `404` or `410`;
 * - `server_error`: `408`, or a status from `500` on but `501` and `503`;
 * - `rejected`: any other status that is no success, a `501` and a redirection not followed among
 *   them.
 */
export type Refusal = 'unauthorized' | 'quota' | 'rate_limited' | 'overloaded' | 'too_large' | 'gone' | 'server_error' | 'rejected';
/**
 * The kind of refusal `response` is, by its status and headers alone, or nothing where it
 * succeeded: what a client of a service falls back on where the service's own words name no kind
 * it knows.
 */
export declare function refusalOf(response: HttpResponse): Refusal | undefined;
/** Whether a wait may cure `refusal`: a rate limit, a service that cannot answer now, or one that failed on its side. */
export declare function passes(refusal: Refusal): boolean;
