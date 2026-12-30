// What a server says of the limits it holds a client to, in the `RateLimit-Policy` and `RateLimit`
// fields of the IETF draft that `RATE_LIMIT_DRAFT` names, written as the Rust crate's `quota` module
// writes them. The draft is no standard yet and its versions name their parameters differently, so
// the version is named in one place.

import { lower } from '@nightworksio/lunarlight-shared';

/** The version of the draft the fields are written by. */
export const RATE_LIMIT_DRAFT = 'draft-ietf-httpapi-ratelimit-headers-12';

/** The field that says what each limit allows. */
export const RATE_LIMIT_POLICY = 'ratelimit-policy';

/** The field that says what is left of a limit. */
export const RATE_LIMIT = 'ratelimit';

/** The largest number a structured field holds (RFC 9651). */
const MOST_INTEGER = 999_999_999_999_999;

/** What a limit allows: so many requests, in a window of milliseconds where it has one. */
export interface QuotaPolicy {
    readonly name: string;
    readonly quota: number;
    readonly window?: number;
}

/** What a client has left of a limit, for a window of milliseconds where it has one. */
export interface QuotaStanding {
    readonly name: string;
    readonly left: number;
    readonly window?: number;
}

/** A limit as either field writes it: its name, its count and its window in seconds. */
type Limit = readonly [name: string, count: number, window: number | undefined];

/**
 * The value of `RateLimit-Policy` that says `policies`, in their order: nothing where there are
 * none, or where one cannot be written, a name that is not printable ASCII or a number that is not
 * whole or is past the 15 digits a structured field holds. A window is written in whole seconds,
 * rounded up, and a second at least. Of two limits of one name, whatever its case, the first is
 * written, as the draft names a limit once.
 */
export function quotaPolicies(policies: readonly QuotaPolicy[]): string | undefined {
    return written(
        'q',
        policies.map(({ name, quota, window }) => [
            name,
            quota,
            window === undefined ? undefined : Math.max(seconds(window), 1),
        ]),
    );
}

/** The value of `RateLimit` that says `standings`, as {@link quotaPolicies} writes its own. */
export function quotaStandings(standings: readonly QuotaStanding[]): string | undefined {
    return written(
        'a',
        standings.map(({ name, left, window }) => [
            name,
            left,
            window === undefined ? undefined : seconds(window),
        ]),
    );
}

/** The list of `limits`, each count under `key`. */
function written(key: string, limits: readonly Limit[]): string | undefined {
    const names = new Set<string>();
    const list: string[] = [];
    for (const [name, count, window] of limits) {
        const folded = lower(name);
        if (names.has(folded)) {
            continue;
        }
        names.add(folded);
        if (/[^ -~]/.test(name) || !holds(count) || !holds(window ?? 0)) {
            return undefined;
        }
        const quoted = name.replaceAll(/["\\]/g, String.raw`\$&`);
        const within = window === undefined ? '' : `;w=${window}`;
        list.push(`"${quoted}";${key}=${count}${within}`);
    }
    return list.length === 0 ? undefined : list.join(', ');
}

/** Whether a structured field holds `count`, a count of something. */
function holds(count: number): boolean {
    return Number.isInteger(count) && count >= 0 && count <= MOST_INTEGER;
}

/** `window`, in milliseconds, in whole seconds, a part of one a whole one. */
function seconds(window: number): number {
    return Math.ceil(window / 1000);
}
