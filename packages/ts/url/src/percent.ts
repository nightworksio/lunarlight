// The percent-encode sets of the URL Standard (section 1.3), and a character written through one.
//
// Each set holds every byte past ASCII and every C0 control, so a character outside ASCII is
// always written as the percent-escapes of its UTF-8 bytes, and an ASCII one as itself unless its
// set holds it. An escape is written, and a text decoded, by `encoding`, as every component writes
// and reads one: the sets are this package's, since the URL Standard's are its own.

import { percentEscape } from '@nightworksio/lunarlight-encoding';
import { utf8 } from '@nightworksio/lunarlight-shared';

/**
 * A percent-encode set. `control` is the C0 controls and every byte past `~`; `fragment` adds the
 * space, `"`, `<`, `>` and `` ` ``; `query` the space, `"`, `#`, `<` and `>`; `special_query` a
 * query's and `'`; `path` a query's and `?`, `^`, `` ` ``, `{` and `}`; and `userinfo` a path's
 * and `/`, `:`, `;`, `=`, `@`, `[` to `^` and `|`.
 */
export type EncodeSet = 'control' | 'fragment' | 'query' | 'special_query' | 'path' | 'userinfo';

/** The printable ASCII each set holds, besides the controls and what is past `~`. */
const HELD: Readonly<Record<EncodeSet, string>> = {
    control: '',
    fragment: ' "<>`',
    query: ' "#<>',
    special_query: ' "#<>\'',
    path: ' "#<>?^`{}',
    userinfo: ' "#<>?^`{}/:;=@[\\]|',
};

/** Whether `set` holds the code point `code`. */
export function holds(set: EncodeSet, code: number): boolean {
    return code < 0x20 || code > 0x7e || HELD[set].includes(String.fromCodePoint(code));
}

/**
 * `character`, one code point, as `set` writes it: as itself where it is ASCII and the set does
 * not hold it, and otherwise as `%` and two upper-case hex digits for each byte of its UTF-8, half
 * a character written as U+FFFD is.
 */
export function encoded(character: string, set: EncodeSet): string {
    if (!holds(set, Number(character.codePointAt(0)))) {
        return character;
    }
    let written = '';
    for (const byte of utf8(character)) {
        written += percentEscape(byte);
    }
    return written;
}
