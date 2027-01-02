// A name split into its words, and the words joined again in a case.

import { lower, upper } from '@nightworksio/lunarlight-shared';

/**
 * How the words of a name are joined: `snake` (`user_id`), `screaming_snake` (`USER_ID`), `kebab`
 * (`user-id`, which few languages take as a name of code; it is for files, packages and addresses),
 * `camel` (`userId`) or `pascal` (`UserId`, an acronym among them: `HttpServer`). Each joins the
 * words {@link words} finds, and upper and lower case are those of ASCII, which is all a word holds.
 */
export type Casing = 'snake' | 'screaming_snake' | 'kebab' | 'camel' | 'pascal';

/** Every casing, in the order of their names. */
export const CASINGS: readonly Casing[] = ['camel', 'kebab', 'pascal', 'screaming_snake', 'snake'];

/** Whether the code unit `code` is an ASCII digit, an upper-case letter or a lower-case one. */
const digit = (code: number): boolean => code >= 0x30 && code <= 0x39;
const capital = (code: number): boolean => code >= 0x41 && code <= 0x5a;
const small = (code: number): boolean => code >= 0x61 && code <= 0x7a;

/**
 * Whether the code unit `code`, which follows `before` in a run of letters and digits and comes
 * before `next`, starts a word of its own: after a lower-case letter, and otherwise, after an
 * upper-case one or a digit, where a lower-case one follows. Past the end of the text `next` is
 * `NaN`, which is no letter.
 */
function startsWord(before: number, code: number, next: number): boolean {
    return capital(code) && (small(before) || small(next));
}

/**
 * The words of `text`, each as it is written there.
 *
 * A word is a run of ASCII letters and digits. Every other character, beyond ASCII among them,
 * parts two words and belongs to neither: the names of one language are not the names of another
 * beyond ASCII, and a name from a stranger's description may hold a letter that looks like another.
 * A caller who must keep such a name maps it to ASCII first.
 *
 * Within a run a word starts at an upper-case letter that follows a lower-case one (`userId`), or
 * that follows an upper-case letter or a digit and comes before a lower-case one (`HTTPServer`,
 * `Int32Array`). A digit carries on the word it follows (`utf8`, `HTTP2`), and digits at the start
 * of a word stay with the letters after them (`2fa`, `2FA`). A word that mixes cases as a brand
 * does, `OAuth` or `IPv4`, is split where its case changes.
 *
 * ```ts
 * words('XMLHttpRequest'); // ['XML', 'Http', 'Request']
 * ```
 */
export function words(text: string): string[] {
    const found: string[] = [];
    let start: number | undefined;
    let previous = 0;
    // Past the end of the text there is no letter or digit, which ends the word that runs to it.
    for (let at = 0; at <= text.length; at++) {
        const code = Number(text.codePointAt(at));
        if (!(digit(code) || capital(code) || small(code))) {
            if (start !== undefined) {
                found.push(text.slice(start, at));
                start = undefined;
            }
        } else if (start === undefined) {
            start = at;
        } else if (startsWord(previous, code, Number(text.codePointAt(at + 1)))) {
            found.push(text.slice(start, at));
            start = at;
        }
        previous = code;
    }
    return found;
}

/**
 * `text` in `casing`: its {@link words}, joined.
 *
 * In camel and Pascal case nothing parts the words but the case of a letter, so a word that starts
 * with a digit runs into the one before it (`user`, `2fa` is `user2fa`), and a word of one letter
 * into an upper-case neighbour (`x`, `y` is `XY` in Pascal case). Where a word ends in a digit and
 * the next starts with one, `_` stands between them, so that `v1.2` is `v1_2` and not the number
 * `v12`.
 *
 * ```ts
 * cased('HTTPServer', 'snake'); // 'http_server'
 * ```
 */
export function cased(text: string, casing: Casing): string {
    let written = '';
    let before: string | undefined;
    for (const word of words(text)) {
        if (before !== undefined) {
            written += between(casing, before, word);
        }
        const lowered = lower(word);
        if (casing === 'screaming_snake') {
            written += upper(word);
        } else if (casing === 'pascal' || (casing === 'camel' && before !== undefined)) {
            written += upper(lowered.charAt(0)) + lowered.slice(1);
        } else {
            written += lowered;
        }
        before = word;
    }
    return written;
}

/**
 * What stands between the word `before` and the word `after`. A caller that adds a word to a name
 * that is cased joins it by this, as a number is joined to a name that is taken.
 */
export function between(casing: Casing, before: string, after: string): string {
    switch (casing) {
        case 'snake':
        case 'screaming_snake':
            return '_';
        case 'kebab':
            return '-';
        default:
            return digit(Number(before.codePointAt(before.length - 1))) &&
                digit(Number(after.codePointAt(0)))
                ? '_'
                : '';
    }
}
