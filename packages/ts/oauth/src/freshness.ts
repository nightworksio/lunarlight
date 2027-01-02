// How long an answer may be kept, as its `Cache-Control` says (RFC 9111).

import { lower, trimmed } from '@nightworksio/lunarlight-shared';
import { type Headers, header, headerValues } from '@nightworksio/lunarlight-http';

/** What a list's part and a number may have around them. */
const SPACE = ' \t';

/**
 * How long an answer with `headers` is fresh for whoever keeps it for itself, in seconds: its
 * `max-age` (RFC 9111, section 5.2.2.1), less the `Age` it spent in a cache on the way (section
 * 5.1).
 *
 * None at all where it says nothing, `no-cache` or `no-store`, or a `max-age` that is no number. Of
 * two that differ the least is taken, as section 4.2.1 has an answer that contradicts itself be read
 * as stale. An `s-maxage` is for a cache many share, and is not read.
 *
 * The field is cut at every `,`, one inside a quoted argument among them. An argument may so be read
 * as a directive of its own, which the caller's least and most hold as they hold any other.
 */
export function freshness(headers: Headers): number {
    let fresh: number | undefined;
    for (const field of headerValues(headers, 'cache-control')) {
        for (const written of field.split(',')) {
            const said = directive(written);
            fresh = said === undefined ? fresh : Math.min(fresh ?? said, said);
        }
    }
    const age = header(headers, 'age');
    return Math.max((fresh ?? 0) - (age === undefined ? 0 : seconds(age)), 0);
}

/**
 * How many seconds the directive `written` lets an answer be kept, or nothing where it says nothing
 * of it.
 */
function directive(written: string): number | undefined {
    const at = written.indexOf('=');
    const name = lower(trimmed(at === -1 ? written : written.slice(0, at), SPACE));
    if (name === 'no-cache' || name === 'no-store') {
        return 0;
    }
    if (name !== 'max-age') {
        return undefined;
    }
    // With no `=` it is the name that is read, which is no number.
    return seconds(written.slice(at + 1));
}

/**
 * The seconds `text` writes in digits, in quotes or without, as a recipient takes either (RFC 9111,
 * section 5.2); none where it writes no number, and the largest number held exactly for one past it
 * (section 1.2.2).
 */
function seconds(text: string): number {
    const found = /^(?:"(\d+)"|(\d+))$/.exec(trimmed(text, SPACE));
    return Math.min(Number(found?.[1] ?? found?.[2] ?? 0), Number.MAX_SAFE_INTEGER);
}
