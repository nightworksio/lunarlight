// A path and a rule's pattern, written as RFC 9309 compares them, and the matcher that sets one
// against the other within a bound of work.
//
// A rule is a stranger's text, matched against every path a crawler asks about. A regular
// expression built from it could be made to try every way of placing its wildcards, which grows
// without end in the number of them. The matcher here keeps one place to go back to, the last `*`
// it passed, which is the usual way to match a wildcard: each step moves along the path or along
// the rule, or goes back once to the byte after the place it last went back to, so a rule costs at
// most its length times the path's, and the caller's count of steps stops it sooner. The steps are
// counted as the Rust crate counts them, so that a question is spent at the same step in every
// language.

import { utf8 } from '@nightworksio/lunarlight-bytes';

/** The steps a question has left, which each step of the matcher takes one of. */
export interface Steps {
    left: number;
}

/**
 * Whether `byte`, written as a percent-encoding, means itself: the unreserved characters of RFC
 * 3986, which RFC 9309 has decoded before a path and a rule are compared.
 */
function unreserved(byte: number): boolean {
    return (
        (byte >= 0x30 && byte <= 0x39) ||
        (byte >= 0x41 && byte <= 0x5a) ||
        (byte >= 0x61 && byte <= 0x7a) ||
        byte === 0x2d ||
        byte === 0x2e ||
        byte === 0x5f ||
        byte === 0x7e
    );
}

/**
 * The byte the two hexadecimal digits at `at` of `bytes` write, or nothing where they are none: the
 * pair is two characters at most, so two digits are all of it.
 */
function hexAt(bytes: string, at: number): number | undefined {
    const pair = bytes.slice(at, at + 2);
    return /[0-9A-Fa-f]{2}/.test(pair) ? Number.parseInt(pair, 16) : undefined;
}

/** `byte` as `%` and two hexadecimal digits in capitals. */
function percent(byte: number): string {
    return `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
}

/**
 * `text` as RFC 9309 compares it: each byte of its UTF-8 outside ASCII percent-encoded, a
 * percent-encoding of an unreserved character decoded, and every other percent-encoding written
 * with capitals, so that `/café`, `/caf%C3%A9` and `/caf%c3%a9` are one path and `/%62az` is
 * `/baz`. A `%` that starts no percent-encoding is a `%`.
 *
 * In a `path`, a `*` and a `$` are written `%2A` and `%24`, as RFC 9309's section 2.2.3 has a rule
 * write them to match them as they are: in a rule a `*` is a wildcard, and a `$` the end of the
 * path where it ends the rule, and itself, so `%24`, anywhere else.
 *
 * It stops once it has written more than `most` bytes, and answers what it has written: a start of
 * the whole encoding, longer than `most`. A caller that refuses what is longer than `most` so
 * refuses it without encoding the rest of a stranger's text, which may be far longer.
 */
export function encoded(text: string, path: boolean, most: number): string {
    // Each byte of the text's UTF-8 as the character of its value, so that a byte is read as a
    // number wherever it is. Each turn of the loop writes a character or more and moves three
    // bytes at most, reading the byte it is at and the two after it, so a turn starts within the
    // first `3 * most` bytes and reads none past the first `3 * (most + 1)`: the bytes after them
    // are never made characters.
    const bytes = Array.from(utf8(text).subarray(0, 3 * (most + 1)), (byte) =>
        String.fromCharCode(byte),
    ).join('');
    let written = '';
    let at = 0;
    while (written.length <= most && at < bytes.length) {
        const byte = bytes.charCodeAt(at);
        const next = at + 1;
        const value = byte === 0x25 ? hexAt(bytes, next) : undefined;
        if (value !== undefined) {
            written += unreserved(value) ? String.fromCharCode(value) : percent(value);
            at += 3;
            continue;
        }
        let special: boolean;
        if (byte === 0x2a) {
            special = path;
        } else if (byte === 0x24) {
            special = path || next < bytes.length;
        } else {
            special = byte >= 0x80;
        }
        written += special ? percent(byte) : String.fromCharCode(byte);
        at = next;
    }
    return written;
}

/** Takes one step from what `steps` has left, or says that none is left. */
function spend(steps: Steps): boolean {
    if (steps.left === 0) {
        return false;
    }
    steps.left--;
    return true;
}

/**
 * Whether the rule `pattern`, written as `encoded` writes it, matches `path`, also written so, from
 * its start, or nothing where the steps `steps` has left run out first.
 *
 * A `*` matches any run of bytes, the empty one too, and a `$` that ends the pattern matches the
 * end of the path; anywhere else a `$` is itself. Without that `$`, the pattern matches a path it
 * is a start of. Each turn of either loop is a step.
 */
export function matches(pattern: string, path: string, steps: Steps): boolean | undefined {
    const anchored = pattern.endsWith('$');
    const body = anchored ? pattern.slice(0, -1) : pattern;
    let on = 0;
    let at = 0;
    // The last `*` passed, and the byte of the path it was last tried from.
    let star: number | undefined;
    let from = 0;
    while (at < path.length) {
        if (!spend(steps)) {
            return undefined;
        }
        // Past the end of the pattern, nothing: no byte of a path is that.
        const wanted = body.charAt(on);
        if (wanted === '*') {
            star = on;
            on++;
            from = at;
        } else if (wanted === path.charAt(at)) {
            on++;
            at++;
        } else if (wanted === '' && !anchored) {
            return true;
        } else if (star === undefined) {
            // With no `*` to go back to, the path is not matched.
            return false;
        } else {
            on = star + 1;
            from++;
            at = from;
        }
    }
    while (body.charAt(on) === '*') {
        if (!spend(steps)) {
            return undefined;
        }
        on++;
    }
    return on === body.length;
}
