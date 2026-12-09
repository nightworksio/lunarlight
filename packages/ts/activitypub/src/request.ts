// The headers a request carries, read: every value of one, and text trimmed as Rust trims it.
//
// Nothing here sends a request. A request reaches a host a stranger named, so send it through a
// client that reaches only public addresses.

import { lower } from '@nightworksio/lunarlight-bytes';
import type { Headers } from '@nightworksio/lunarlight-http';

/** Every value of the header `name`, in any case, in the order they were sent. */
export function all(headers: Headers, name: string): string[] {
    const wanted = lower(name);
    return headers.filter(([held]) => lower(held) === wanted).map(([, value]) => value);
}

/**
 * `text` without the white space around it, as Unicode's `White_Space` names it: what Rust's
 * `trim` takes away, which is not what JavaScript's does.
 */
export function trim(text: string): string {
    return trimmed(text, /\p{White_Space}/u);
}

/**
 * `text` without the characters `one` matches at either end. `one` matches a single character,
 * and is neither global nor sticky. Each end is read a character at a time, where a pattern
 * anchored at the end would be tried again from every character of a long run.
 */
export function trimmed(text: string, one: RegExp): string {
    let start = 0;
    while (one.test(text.charAt(start))) {
        start += 1;
    }
    return trimmedEnd(text.slice(start), one);
}

/** `text` without the characters `one` matches at its end, read as {@link trimmed} reads them. */
export function trimmedEnd(text: string, one: RegExp): string {
    let end = text.length;
    while (one.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(0, end);
}
