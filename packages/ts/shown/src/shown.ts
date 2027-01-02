// Text from elsewhere, written so that a terminal or a log shows what it is.

import { isControl } from '@nightworksio/lunarlight-shared';

/**
 * The format characters of Unicode 16 (general category Cf), which show as nothing or shape the
 * characters around them, by their first and last code points. The list is written out, and not
 * asked of a table of Unicode, so that every implementation counts exactly the same ones; the Rust
 * crate holds the same list, and a test holds this one to it. Two code points in it are not
 * assigned yet, U+2065 among the isolates and those of the tag block around its characters. A font
 * shows each as nothing, and what a later Unicode assigns there belongs with the characters beside
 * it.
 */
export const FORMAT: readonly (readonly [number, number])[] = [
    // The soft hyphen.
    [0xad, 0xad],
    // The Arabic number signs and marks, which stretch beneath or above the digits after them, so
    // that the digits read as part of the sign.
    [0x600, 0x605],
    // The Arabic letter mark, which turns the direction of text.
    [0x61c, 0x61c],
    // The Arabic ends of ayah, the Syriac abbreviation mark and the Arabic pound and piastre marks,
    // which each span the digits or the letters after them.
    [0x6dd, 0x6dd],
    [0x70f, 0x70f],
    [0x890, 0x891],
    [0x8e2, 0x8e2],
    // The Mongolian vowel separator.
    [0x180e, 0x180e],
    // Zero-width spaces and joiners, and the left-to-right and right-to-left marks.
    [0x200b, 0x200f],
    // The embeddings and overrides that turn the direction of the text after them.
    [0x202a, 0x202e],
    // The word joiner, the invisible operators and the isolates.
    [0x2060, 0x206f],
    // The byte order mark, a zero-width space anywhere but first.
    [0xfeff, 0xfeff],
    // The interlinear annotation marks.
    [0xfff9, 0xfffb],
    // The Kaithi number signs, which span the digits after them.
    [0x110bd, 0x110bd],
    [0x110cd, 0x110cd],
    // The format controls of Egyptian hieroglyphs.
    [0x13430, 0x1343f],
    // The format controls of shorthand.
    [0x1bca0, 0x1bca3],
    // The format controls of musical notation.
    [0x1d173, 0x1d17a],
    // The tag characters, which spell text nobody sees.
    [0xe0000, 0xe007f],
];

/**
 * The line and paragraph separators, which end a line without being a line feed: an editor or a
 * browser breaks the line there, and a terminal shows nothing.
 */
export const LINE_SEPARATORS: readonly [number, number] = [0x2028, 0x2029];

/**
 * The characters that show as nothing and are no format characters of Unicode, by their first and
 * last code points. Each is a mark, a letter or a selector to Unicode, and a font draws it as
 * nothing, so one can make two names look the same, or carry text after another character that
 * nobody sees, as the tag characters do. The Rust crate holds the same list.
 */
export const BLANK: readonly (readonly [number, number])[] = [
    // The combining grapheme joiner, which joins nothing a reader sees.
    [0x34f, 0x34f],
    // The Hangul choseong and jungseong fillers, which stand in for a letter of a syllable and show
    // as nothing alone.
    [0x115f, 0x1160],
    // The Mongolian free variation selectors, which choose a letter's form and show as nothing of
    // their own.
    [0x180b, 0x180d],
    [0x180f, 0x180f],
    // The Hangul filler, a blank letter wide as a syllable.
    [0x3164, 0x3164],
    // The variation selectors but the last, which choose the form of the character before them.
    // U+FE0F, which asks for an emoji's picture, is left out: the emoji around it is what the
    // reader sees.
    [0xfe00, 0xfe0e],
    // The halfwidth Hangul filler.
    [0xffa0, 0xffa0],
    // The variation selectors supplement: 240 more that show as nothing and, one after another
    // behind any character, can spell bytes nobody sees.
    [0xe0100, 0xe01ef],
];

/**
 * The characters Unicode gives the property `Default_Ignorable_Code_Point` (Unicode 16), by their
 * first and last code points: a reader of text may pass over each, and a font that has no glyph for
 * one draws nothing in its place. It is written out, and not asked of the regular expressions of the
 * JavaScript it runs in, whose Unicode is another version in each. The Rust crate holds the same
 * list.
 */
export const DEFAULT_IGNORABLE: readonly (readonly [number, number])[] = [
    // The soft hyphen.
    [0xad, 0xad],
    // The combining grapheme joiner.
    [0x34f, 0x34f],
    // The Arabic letter mark.
    [0x61c, 0x61c],
    // The Hangul choseong and jungseong fillers.
    [0x115f, 0x1160],
    // The Khmer inherent vowels, which are in the text and never drawn.
    [0x17b4, 0x17b5],
    // The Mongolian free variation selectors and vowel separator.
    [0x180b, 0x180f],
    // Zero-width spaces and joiners, and the two marks of direction.
    [0x200b, 0x200f],
    // The embeddings and overrides of direction.
    [0x202a, 0x202e],
    // The word joiner, the invisible operators and the isolates.
    [0x2060, 0x206f],
    // The Hangul filler.
    [0x3164, 0x3164],
    // The variation selectors, the one that asks for a picture among them.
    [0xfe00, 0xfe0f],
    // The byte order mark.
    [0xfeff, 0xfeff],
    // The halfwidth Hangul filler.
    [0xffa0, 0xffa0],
    // Nine code points that no character has yet.
    [0xfff0, 0xfff8],
    // The format controls of shorthand.
    [0x1bca0, 0x1bca3],
    // The format controls of musical notation.
    [0x1d173, 0x1d17a],
    // The tag characters, the variation selectors supplement, and the rest
    // of their plane's first block, which no character has yet.
    [0xe0000, 0xe0fff],
];

/** The code point of the backslash, which every escape begins with. */
const BACKSLASH = 0x5c;

/** Whether the code point `point` is one of {@link FORMAT}. */
function format(point: number): boolean {
    return FORMAT.some(([first, last]) => point >= first && point <= last);
}

/** Whether `point` is in {@link FORMAT}, {@link LINE_SEPARATORS} or {@link BLANK}. */
function invisible(point: number): boolean {
    return (
        format(point) ||
        (point >= LINE_SEPARATORS[0] && point <= LINE_SEPARATORS[1]) ||
        BLANK.some(([first, last]) => point >= first && point <= last)
    );
}

/** One code point, which an unpaired surrogate is too, as a text matches it whole. */
const ONE = /^.$/su;

/** The code point of `character`, where it is one character, or none, which is no character's. */
function one(character: string): number {
    return ONE.test(character) ? Number(character.codePointAt(0)) : Number.NaN;
}

/**
 * Whether `character`, one character, is a format character of Unicode: one that shows as
 * nothing, such as a zero-width space, a bidirectional control or a tag, or that shapes the
 * characters after it, such as an Arabic number sign.
 *
 * This is the one list every component reads, so that what one escapes another does not let
 * through. A log that drops what would make a line read otherwise than it is drops these, and
 * keeps the line separators, which a runner reads as white space; {@link isInvisible} adds them.
 *
 * ```ts
 * isFormat('\u202e'); // true
 * isFormat('\u2028'); // false
 * ```
 */
export function isFormat(character: string): boolean {
    return format(one(character));
}

/**
 * Whether `character`, one character, changes what a reader sees without a mark of its own: a
 * format character ({@link isFormat}), one of the two separators that end a line without being a
 * line feed (U+2028 and U+2029), or a blank that is no format character ({@link BLANK}), such as a
 * variation selector or a Hangul filler. These are what {@link shown} writes as their escapes,
 * besides the control characters and the backslash.
 */
export function isInvisible(character: string): boolean {
    return invisible(one(character));
}

/**
 * Whether Unicode lets a reader pass over `character`, one character, as if it were not there, by its
 * property `Default_Ignorable_Code_Point`: for a caller that refuses a name in which two readers
 * could see two different texts.
 *
 * It is no wider form of {@link isInvisible} and no narrower one, and nothing here escapes a
 * character by it: it holds every variation selector, U+FE0F in an ordinary emoji among them.
 *
 * ```ts
 * isDefaultIgnorable('\ufe0f'); // true
 * isDefaultIgnorable('\u2028'); // false
 * ```
 */
export function isDefaultIgnorable(character: string): boolean {
    const point = one(character);
    return DEFAULT_IGNORABLE.some(([first, last]) => point >= first && point <= last);
}

/** Whether the character `point` is the backslash, a control character or an invisible one. */
export function escaped(point: number): boolean {
    return point === BACKSLASH || isControl(point) || invisible(point);
}

/** The escape of an escaped character, as Rust's `char::escape_default` writes it. */
function escape(character: string, point: number): string {
    switch (character) {
        case '\t':
            return String.raw`\t`;
        case '\n':
            return String.raw`\n`;
        case '\r':
            return String.raw`\r`;
        case '\\':
            return String.raw`\\`;
        default:
            return String.raw`\u{${point.toString(16)}}`;
    }
}

/**
 * One value, such as a name or a path, written so that nothing in it acts on the terminal or
 * hides from the reader.
 *
 * A name read from somewhere else, such as a directory in a repository that was scanned, is
 * whatever its author chose. Printed as it came, a line break in it starts a line that reads as the
 * tool's own, an escape sequence moves the cursor, clears the screen or recolours what follows, and
 * a carriage return lets the rest of the name write over the start of the line. So every control
 * character is written as its escape: `\n`, `\r` and `\t` for those three, and `\u{1b}` and the
 * like for the rest.
 *
 * A character that shows as nothing can still change what is read. A right-to-left override
 * (U+202E) shows the text after it backwards, so a value can read as another than it is, and a
 * zero-width space makes two different names look the same. Each of these is written as its escape
 * too, such as `\u{202e}`: every character {@link isInvisible} holds. U+FE0F, which asks for an
 * emoji's picture, is the one selector left as it is. The cost is that a value
 * which uses one honestly, an emoji joined from several or a word in a script that needs a joiner,
 * shows its parts and the escape between them. Every other character, a combining mark or an emoji
 * among them, is written as itself.
 *
 * A backslash is written as two, `\\`. Were it written as itself, a name that spells `\n` with a
 * backslash and an `n` would read the same as one that holds a line feed, so two values that differ
 * would be written the same. Every backslash that is written begins an escape, and a Windows path
 * shows each of its backslashes doubled.
 *
 * The escapes are those of Rust's `char::escape_default`, and the Rust crate writes the same text
 * the same way. A refusal that quotes what it refuses uses `debugQuoted` of
 * `@nightworksio/lunarlight-shared` instead, which is Rust's `{:?}`, quoted, by other rules.
 *
 * ```ts
 * shown('invoice\u202efdp.exe\n'); // 'invoice\\u{202e}fdp.exe\\n'
 * shown('C:\\work'); // 'C:\\\\work'
 * ```
 */
export function shown(value: string): string {
    let written = '';
    for (const character of value) {
        const point = Number(character.codePointAt(0));
        written += escaped(point) ? escape(character, point) : character;
    }
    return written;
}

/**
 * Text of several lines, such as the output of a command, written so that it keeps its lines and
 * nothing in any of them acts on the terminal or hides from the reader.
 *
 * Each line is written as {@link shown} writes a value, and the lines are joined by `\n`. A line
 * ends at `\n`, and a `\r` before it belongs to the ending, so text written with `\r\n` comes out
 * with `\n` alone. A `\r` that ends the text belongs to the ending too, and is left out. A `\r`
 * anywhere else would send the cursor back over what the line said, and is escaped. So the line
 * breaks of what this returns are the text's own and nothing else.
 *
 * ```ts
 * shownLines('first\r\nsecond\rthird\u200b\n'); // 'first\nsecond\\rthird\\u{200b}\n'
 * ```
 */
export function shownLines(text: string): string {
    return text
        .split('\n')
        .map((line) => shown(line.endsWith('\r') ? line.slice(0, -1) : line))
        .join('\n');
}
