// What the IANA language subtag registry says, from the two files in `data.ts`. Everything here but
// a code of ISO 639-1 is asked in lower case.
import { lower } from '@nightworksio/lunarlight-shared';

import { find, line } from './cldr.ts';
import { CANONICAL, SUBTAGS } from './data.ts';

/**
 * The words on the line of `data` that is about `kind`. A kind the data has no line of has one
 * empty word, which is no code, tag or subtag.
 */
function words(data: string, kind: string): string[] {
    return line(data, kind).split(' ');
}

/** The codes of ISO 639-1, and the tags that were registered whole. */
const ISO_639_1: readonly string[] = words(CANONICAL, 'iso-639-1');
const GRANDFATHERED: readonly string[] = words(CANONICAL, 'grandfathered');

/** What a deprecated subtag is one of, or a whole `tag`. */
type Replaceable = 'language' | 'region' | 'variant' | 'tag';

/**
 * What replaces each deprecated subtag of a kind, or a whole `tag`: sorted `old=new` words, each
 * line found once, when the module is loaded, since every tag that is made canonical asks each.
 */
const REPLACED: Readonly<Record<Replaceable, string>> = {
    language: line(CANONICAL, 'language'),
    region: line(CANONICAL, 'region'),
    variant: line(CANONICAL, 'variant'),
    tag: line(CANONICAL, 'tag'),
};

/**
 * Whether `code` is a code of ISO 639-1, the two-letter codes of languages, in any case: `nl` and
 * `NL` are, and `nld` and `nl-BE` are not.
 *
 * The deprecated codes `iw`, `in`, `ji`, `jw` and `mo` are not, though `Tag.canonical` reads
 * each as its successor (`he`, `id`, `yi`, `jv` and `ro`), nor is `bh`, which the registry replaces
 * with a collection, nor `sh`, which ISO 639-1 withdrew and the registry keeps without marking it.
 */
export function isIso6391(code: string): boolean {
    return ISO_639_1.includes(lower(code));
}

/** Whether `tag` was registered whole, before there were subtags. */
export function isGrandfathered(tag: string): boolean {
    return GRANDFATHERED.includes(tag);
}

/** Whether `extlang` is an extended language of `language`. */
export function extendsWith(language: string, extlang: string): boolean {
    return words(CANONICAL, `extlang-${language}`).includes(extlang);
}

/** What replaces a deprecated `subtag` of this kind, or a whole `tag`. */
export function replacement(kind: Replaceable, subtag: string): string | undefined {
    return find(REPLACED[kind], subtag);
}

/** Whether there is a `subtag` of this kind. */
export function isRegistered(kind: string, subtag: string): boolean {
    if (kind === 'language' && subtag.length === 3) {
        return holds(line(SUBTAGS, 'language-3'), subtag);
    }
    return words(SUBTAGS, kind).includes(subtag);
}

/**
 * Whether the bit of a word of three letters is set in `bitmap`: one bit for each such word in
 * alphabetical order, four to a hexadecimal digit, the first in its highest bit.
 */
function holds(bitmap: string, word: string): boolean {
    let at = 0;
    for (const letter of word) {
        at = at * 26 + Number(letter.codePointAt(0)) - 97;
    }
    const digit = Number.parseInt(bitmap.charAt(at >> 2), 16);
    return (digit & (8 >> (at & 3))) !== 0;
}
