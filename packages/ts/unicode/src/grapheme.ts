// Where a grapheme cluster ends in a text: what a reader takes for one character, as UAX #29 says,
// at the version every table is of.
//
// A limit set in characters as a person counts them is a limit in extended grapheme clusters: `é`
// written as a letter and an accent, a flag, a family of emoji joined into one, a syllable of
// Hangul written as its jamo and a conjunct of Devanagari are each one. `Intl.Segmenter` counts
// them by the Unicode of the runtime's ICU, so two runtimes count one text apart, and apart from
// the Rust crate. These count by the crate's `graphemes.txt`, which holds what the rules read of
// each character.
//
// A text is read once from its start, a character at a time, and what the rules ask of the
// characters before one is kept as the cluster is read: the character before, whether the flags so
// far are an odd number, how far a sequence of emoji has come and how far a conjunct has. Nothing
// is read twice. The rules are GB1 to GB999 of UAX #29, for extended clusters, GB9c among them, and
// the crate's `grapheme-break-test.txt` holds every test Unicode publishes of them, which the tests
// here run each.

import { GRAPHEMES } from './data.ts';
import { Kinds } from './runs.ts';

/**
 * What the rules read of a character: its `Grapheme_Cluster_Break`, told further apart by its
 * `Indic_Conjunct_Break` and by whether it is `Extended_Pictographic`, which no character has two
 * of. `Other` is a character no line of the table holds, and `LV` and `LVT` the syllables of Hangul
 * without a trailing consonant and with one.
 */
export type Break =
    | 'Other'
    | 'CR'
    | 'LF'
    | 'Control'
    | 'Extend'
    | 'Linker'
    | 'Extend_Alone'
    | 'ZWJ'
    | 'Regional_Indicator'
    | 'Prepend'
    | 'SpacingMark'
    | 'L'
    | 'V'
    | 'T'
    | 'LV'
    | 'LVT'
    | 'Consonant'
    | 'Extended_Pictographic';

/**
 * Each line of the table, by its name. A syllable of Hangul is on one line, and which of the two it
 * is is counted.
 */
const LINES: readonly (readonly [string, Break])[] = [
    ['CR', 'CR'],
    ['LF', 'LF'],
    ['Control', 'Control'],
    ['Extend', 'Extend'],
    ['Linker', 'Linker'],
    ['Extend_Alone', 'Extend_Alone'],
    ['ZWJ', 'ZWJ'],
    ['Regional_Indicator', 'Regional_Indicator'],
    ['Prepend', 'Prepend'],
    ['SpacingMark', 'SpacingMark'],
    ['L', 'L'],
    ['V', 'V'],
    ['T', 'T'],
    ['Syllable', 'LVT'],
    ['Consonant', 'Consonant'],
    ['Extended_Pictographic', 'Extended_Pictographic'],
];

/**
 * The first syllable of Hangul, and how many of them begin with one leading consonant and one
 * vowel: the first of each such run has no trailing consonant (the Unicode Standard, section 3.12).
 */
const SYLLABLES = 0xac00;
const TRAILING = 28;

/** The table once it is read, the first time a character is asked of it. */
const READ: { kinds?: Kinds<Break> } = {};

/** What `code` is, by the table. */
export function breakOf(code: number): Break {
    READ.kinds ??= Kinds.lines(GRAPHEMES, LINES);
    const found = READ.kinds.of(code);
    if (found === 'LVT' && (code - SYLLABLES) % TRAILING === 0) {
        return 'LV';
    }
    return found ?? 'Other';
}

/** Whether a cluster ends on both sides of a character, but between a CR and its LF (GB4, GB5). */
function standsAlone(kind: Break): boolean {
    return kind === 'CR' || kind === 'LF' || kind === 'Control';
}

/**
 * How far a sequence of emoji joined by U+200D has come (GB11): none, an emoji and any characters
 * that extend it, or those and U+200D last, after which an emoji is of the cluster.
 */
type Emoji = 'no' | 'begun' | 'joined';

/**
 * How far a conjunct has come (GB9c): none, a consonant and any characters that extend it, none a
 * linker, or those with a linker among them, after which a consonant is of the cluster.
 */
type Conjunct = 'no' | 'begun' | 'linked';

/** What the rules ask of a cluster as far as it has been read. */
class Cluster {
    #last: Break;
    /** Whether the cluster ends in an odd number of regional indicators (GB12, GB13). */
    #odd = false;
    #emoji: Emoji = 'no';
    #conjunct: Conjunct = 'no';

    /** A cluster of its first character. */
    constructor(first: Break) {
        this.#last = first;
        this.#take(first);
    }

    /**
     * Whether `next`, which is its last character from here on, is of the cluster. One it is not of
     * has ended the cluster, which is asked nothing more.
     */
    takes(next: Break): boolean {
        const joined = this.#joins(next);
        this.#take(next);
        return joined;
    }

    /** Whether no cluster ends between the cluster's last character and `next`. */
    #joins(next: Break): boolean {
        const last = this.#last;
        // GB3.
        if (last === 'CR' && next === 'LF') {
            return true;
        }
        // GB4 and GB5.
        if (standsAlone(last) || standsAlone(next)) {
            return false;
        }
        // GB9b, and GB999 where nothing joins them.
        return this.#joined(next) || last === 'Prepend';
    }

    /** Whether a rule from GB6 to GB13 joins `next` to the cluster. */
    #joined(next: Break): boolean {
        const last = this.#last;
        switch (next) {
            // GB9 and GB9a.
            case 'Extend':
            case 'Linker':
            case 'Extend_Alone':
            case 'ZWJ':
            case 'SpacingMark':
                return true;
            // GB6.
            case 'L':
            case 'LV':
            case 'LVT':
                return last === 'L';
            // GB6 and GB7.
            case 'V':
                return last === 'L' || last === 'LV' || last === 'V';
            // GB7 and GB8.
            case 'T':
                return last === 'LV' || last === 'V' || last === 'LVT' || last === 'T';
            // GB9c.
            case 'Consonant':
                return this.#conjunct === 'linked';
            // GB11.
            case 'Extended_Pictographic':
                return this.#emoji === 'joined';
            // GB12 and GB13.
            case 'Regional_Indicator':
                return this.#odd;
            default:
                return false;
        }
    }

    /** Holds `next` as the cluster's last character. */
    #take(next: Break): void {
        this.#odd = next === 'Regional_Indicator' && !this.#odd;
        this.#emoji = emojiAfter(next, this.#emoji);
        this.#conjunct = conjunctAfter(next, this.#conjunct);
        this.#last = next;
    }
}

/** How far a sequence of emoji has come once `next` follows where it had come to `before`. */
function emojiAfter(next: Break, before: Emoji): Emoji {
    if (next === 'Extended_Pictographic') {
        return 'begun';
    }
    if (before !== 'begun') {
        return 'no';
    }
    if (next === 'Extend' || next === 'Linker' || next === 'Extend_Alone') {
        return 'begun';
    }
    return next === 'ZWJ' ? 'joined' : 'no';
}

/** How far a conjunct has come once `next` follows where it had come to `before`. */
function conjunctAfter(next: Break, before: Conjunct): Conjunct {
    switch (next) {
        case 'Consonant':
            return 'begun';
        case 'Linker':
            return before === 'no' ? 'no' : 'linked';
        case 'Extend':
        case 'ZWJ':
            return before;
        default:
            return 'no';
    }
}

/**
 * Where each extended grapheme cluster of `text` ends: the number of its UTF-16 code units up to
 * and with the cluster, as `slice` counts them. Each is more than the one before and never between
 * the two halves of a character, and the last is the text's length. An empty text has none. Half
 * of a character, which no text of Rust's holds, is of no kind the rules name.
 *
 * ```ts
 * [...ends('e\u0301\r\n🇳🇱')]; // [2, 4, 8]
 * ```
 */
export function* ends(text: string): Generator<number, void, undefined> {
    let cluster: Cluster | undefined;
    let at = 0;
    for (const character of text) {
        const next = breakOf(Number(character.codePointAt(0)));
        if (cluster === undefined) {
            cluster = new Cluster(next);
        } else if (!cluster.takes(next)) {
            yield at;
            cluster = new Cluster(next);
        }
        at += character.length;
    }
    if (cluster !== undefined) {
        yield at;
    }
}

/**
 * The extended grapheme clusters of `text`, in its order, which together are the whole of it.
 *
 * ```ts
 * [...clusters('각👩\u200d💻!')]; // ['각', '👩\u200d💻', '!']
 * ```
 */
export function* clusters(text: string): Generator<string, void, undefined> {
    let from = 0;
    for (const end of ends(text)) {
        yield text.slice(from, end);
        from = end;
    }
}

/**
 * How many extended grapheme clusters `text` holds.
 *
 * ```ts
 * count('क्षि 🇳🇱'); // 3
 * ```
 */
export function count(text: string): number {
    const read = ends(text);
    let counted = 0;
    while (read.next().done !== true) {
        counted += 1;
    }
    return counted;
}

/**
 * Where the first `many` extended grapheme clusters of `text` end, in UTF-16 code units, or nothing
 * where the text holds fewer. No cluster ends at 0, so that is the answer for none of them, of any
 * text. The text is read as far as the answer and no further.
 *
 * ```ts
 * endOf('e\u0301🇳🇱!', 2); // 6
 * endOf('e\u0301🇳🇱!', 4); // undefined
 * ```
 */
export function endOf(text: string, many: number): number | undefined {
    if (many <= 0) {
        return 0;
    }
    let left = many;
    for (const end of ends(text)) {
        left -= 1;
        if (left === 0) {
            return end;
        }
    }
    return undefined;
}
