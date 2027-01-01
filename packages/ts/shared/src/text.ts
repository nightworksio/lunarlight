import { ESCAPED } from './escaped.ts';

/**
 * Bytes in memory of their own, which is what WebCrypto takes: never memory another thread can
 * change.
 */
export type Bytes = Uint8Array<ArrayBuffer>;

const ENCODER = new TextEncoder();
// Without `ignoreBOM` a mark in front is dropped, and the text is another.
const STRICT = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const LOSSY = new TextDecoder('utf-8', { ignoreBOM: true });

/** The strict decoders made, by their encoding, or `null` for one the runtime does not have. */
const DECODERS = new Map<string, TextDecoder | null>();

/**
 * The runtime's decoder of `encoding`, as WHATWG names it, that refuses what is not text in it and
 * keeps a byte order mark in front as the character it is, or nothing where the runtime has none,
 * so that a package walks the bytes itself there.
 */
export function decoderOf(encoding: string): TextDecoder | undefined {
    if (!DECODERS.has(encoding)) {
        let made: TextDecoder | null = null;
        try {
            made = new TextDecoder(encoding, { fatal: true, ignoreBOM: true });
        } catch {
            // This runtime reads no such encoding.
        }
        DECODERS.set(encoding, made);
    }
    return DECODERS.get(encoding) ?? undefined;
}

/** `text` as UTF-8. Half a character is written as U+FFFD, which is what a string of Rust holds. */
export function utf8(text: string): Bytes {
    return ENCODER.encode(text);
}

/** The code points of `text`, half a character as its own code unit. */
export function points(text: string): number[] {
    return Array.from(text, (character) => Number(character.codePointAt(0)));
}

/**
 * How many characters `text` is, as Rust's `chars` counts them: code points, and not the units of
 * UTF-16 a string of JavaScript counts.
 */
export function characters(text: string): number {
    return Array.from(text).length;
}

/** How many bytes of UTF-8 `text` is, half a character as the three of U+FFFD. */
export function byteLength(text: string): number {
    return utf8(text).length;
}

/**
 * Whether `text` is longer than `most` bytes of UTF-8. Each UTF-16 code unit is at least one byte,
 * so no more than its first `most + 1` units are encoded: a reader holds a stranger's text to its
 * bound before it spends more than the bound on it.
 */
export function longerThan(text: string, most: number): boolean {
    return utf8(text.slice(0, most + 1)).length > most;
}

/** Every half of a character a text holds, which the other half does not follow or precede. */
const HALVES = /[\uD800-\uDFFF]/gu;

/**
 * `text` as its UTF-8 reads: each half of a character, which no UTF-8 can hold, as U+FFFD, as Rust
 * holds a string and every implementation here reads a text.
 */
export function wellFormed(text: string): string {
    return text.replace(HALVES, '\uFFFD');
}

/** Each of `steps`, a path into a document, as its UTF-8 reads, as {@link wellFormed} reads one. */
export function wellFormedSteps(steps: readonly string[]): string[] {
    return steps.map(wellFormed);
}

/** Every half of a character, for a test that keeps no place between calls. */
const HALF = /[\uD800-\uDFFF]/u;

/**
 * Whether `text` holds no half of a character, which no UTF-8 can hold: whether {@link wellFormed}
 * leaves it as it is.
 */
export function isWellFormed(text: string): boolean {
    return !HALF.test(text);
}

/**
 * Where the run at the end of `text` of the code units `taken` takes starts, read one at a time
 * from the end: a pattern anchored at the end would read a long run again from each of its
 * characters, in time that grows with the square of the run.
 */
function endOf(text: string, taken: (unit: string) => boolean): number {
    let end = text.length;
    while (end > 0 && taken(text.charAt(end - 1))) {
        end -= 1;
    }
    return end;
}

/** Where the run at the start of `text` of the code units `taken` takes ends. */
function startOf(text: string, taken: (unit: string) => boolean): number {
    let start = 0;
    for (let unit = text[start]; unit !== undefined && taken(unit); unit = text[start]) {
        start += 1;
    }
    return start;
}

/**
 * `text` without the run at either end of `text` that `taken` takes. Where it takes all of it, the
 * start is past the end, and nothing is left.
 */
function around(text: string, taken: (unit: string) => boolean): string {
    return text.slice(startOf(text, taken), endOf(text, taken));
}

/**
 * `text` without the runs at either end of the code units `characters` holds, each read one at a
 * time: `trimmed(text, ' \t')` takes the spaces and tabs off a header's value. Every package trims
 * through here, as a pattern anchored at the end would read a long run again from each of its
 * characters.
 */
export function trimmed(text: string, characters: string): string {
    return around(text, (unit) => characters.includes(unit));
}

/**
 * `text` without the run at its end of the code units `characters` holds, read one at a time from
 * the end: `trimmedEnd(text, '0')` takes the zeros off, and `trimmedEnd(text, '\r\n')` every line
 * end.
 */
export function trimmedEnd(text: string, characters: string): string {
    return text.slice(
        0,
        endOf(text, (unit) => characters.includes(unit)),
    );
}

/**
 * What stands before and after the first `separator` in `text`, or nothing where it holds none, as
 * Rust's `split_once` cuts a text.
 */
export function cut(text: string, separator: string): [string, string] | undefined {
    const at = text.indexOf(separator);
    return at < 0 ? undefined : [text.slice(0, at), text.slice(at + separator.length)];
}

/**
 * Unicode's white space, as Rust's `char::is_whitespace` takes it and its `trim` takes it off:
 * JavaScript's `trim` and `\s` take the byte order mark too, and leave U+0085. Each is one code
 * unit.
 */
const WHITE: ReadonlySet<string> = new Set(
    '\t\n\v\f\r \u0085\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000',
);

/** Whether `character` is Unicode's white space, as Rust's `char::is_whitespace` says. */
export function isWhite(character: string): boolean {
    return WHITE.has(character);
}

/**
 * Whether `code`, a byte of UTF-8 or a code unit of UTF-16, is an ASCII digit, as Rust's
 * `u8::is_ascii_digit` says: none past the text is one.
 */
export function isDigit(code: number | undefined): boolean {
    return code !== undefined && code >= 0x30 && code <= 0x39;
}

/** Whether `code`, a byte or a code unit, is a space or a tab: none past the text is one. */
export function isBlank(code: number | undefined): boolean {
    return code === 0x20 || code === 0x09;
}

/**
 * Whether `code`, a code point, is a control character, Unicode's `Cc`, as Rust's
 * `char::is_control` says: C0, from U+0000 to U+001F, DEL, and C1, from U+0080 to U+009F. Every one
 * of them is a code unit of its own, and so is a byte of its own below U+0080, so a code unit and a
 * byte of ASCII are asked the same way.
 */
export function isControl(code: number): boolean {
    return code <= 0x1f || (code >= 0x7f && code <= 0x9f);
}

/** Whether `text` holds a control character, as {@link isControl} tells one. */
export function holdsControl(text: string): boolean {
    return Array.from(text).some((character) => isControl(Number(character.codePointAt(0))));
}

/** `text` without Unicode's white space at its end, as Rust's `trim_end`. */
export function trimmedWhiteEnd(text: string): string {
    return text.slice(0, endOf(text, isWhite));
}

/** `text` without Unicode's white space at its start, as Rust's `trim_start`. */
export function trimmedWhiteStart(text: string): string {
    return text.slice(startOf(text, isWhite));
}

/** `text` without Unicode's white space at either end, as Rust's `trim`. */
export function trimmedWhite(text: string): string {
    return around(text, isWhite);
}

/**
 * The bytes of UTF-8 of the character whose code point is `point`: one below 0x80, two below
 * 0x800, three below 0x10000 and four above. A half of a pair, which no UTF-8 holds, counts the
 * three bytes of the U+FFFD it is written as.
 */
export function widthOf(point: number): number {
    if (point < 0x80) {
        return 1;
    }
    if (point < 0x800) {
        return 2;
    }
    return point < 0x10000 ? 3 : 4;
}

/**
 * `text` without ASCII white space at either end, as Rust's `trim_ascii`: space, tab, line feed,
 * form feed and return. It keeps a vertical tab and every space past ASCII that
 * `String.prototype.trim` would take off.
 */
export function trimmedAscii(text: string): string {
    return trimmed(text, ' \t\n\f\r');
}

/**
 * At most the first `most` characters of `text`, each a code point as Rust counts one, read no
 * further than they go.
 */
export function first(text: string, most: number): string {
    let [end, count] = [0, 0];
    for (const character of text) {
        if (count >= most) {
            break;
        }
        end += character.length;
        count += 1;
    }
    return text.slice(0, end);
}

/** The text `bytes` are, or nothing where they are no UTF-8. */
export function textOf(bytes: Uint8Array): string | undefined {
    try {
        return STRICT.decode(bytes);
    } catch {
        return undefined;
    }
}

/** The text `bytes` are, with U+FFFD for what is no UTF-8, as Rust's lossy reading has it. */
export function lossy(bytes: Uint8Array): string {
    return LOSSY.decode(bytes);
}

/**
 * Whether `text` is a whole number from 0 written in decimal: ASCII digits alone, with no zero
 * before them, as an index of a path, a count or a status is written.
 */
export function isWhole(text: string): boolean {
    return /^(?:0|[1-9]\d*)$/u.test(text);
}

/**
 * The index `step`, a step of a path, names: decimal digits without a leading zero. A number past the
 * largest that is held exactly is that one, as no list has an item at either.
 */
export function stepIndex(step: string): number | undefined {
    return isWhole(step) ? Math.min(Number(step), Number.MAX_SAFE_INTEGER) : undefined;
}

/**
 * How many bytes at the start of `bytes` are UTF-8: where the first piece that is none starts, as
 * Rust's `Utf8Error::valid_up_to` counts them, or all of them where every one is. A lossy reading
 * gives each piece that is none one U+FFFD, so the first character it reads that is not the bytes
 * it stands at is where that piece starts.
 */
export function validUpTo(bytes: Uint8Array): number {
    let at = 0;
    for (const character of lossy(bytes)) {
        const written = utf8(character);
        if (!same(written, bytes.subarray(at, at + written.length))) {
            break;
        }
        at += written.length;
    }
    return at;
}

/** `parts` one after another, as one run of bytes. */
export function joined(parts: readonly Uint8Array[]): Bytes {
    const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
    let at = 0;
    for (const part of parts) {
        all.set(part, at);
        at += part.length;
    }
    return all;
}

/**
 * The order of `one` and `other` by their bytes, a shorter before a longer it begins: below zero
 * where `one` comes first, zero where they are the same, above zero where `other` does. For text
 * written as UTF-8 it is the order of the characters, and for CBOR the order of map keys.
 */
export function bytewise(one: Uint8Array, other: Uint8Array): number {
    const at = one.findIndex((byte, index) => byte !== other[index]);
    if (at < 0) {
        return one.length - other.length;
    }
    // The first that differs is a byte of `one`, and past the end of `other` where that is shorter.
    return Number(one[at]) - (other[at] ?? -1);
}

/**
 * The order of the texts `one` and `other` by their bytes of UTF-8, which is the order of their code
 * points and the order every language sorts names in: below zero where `one` comes first, zero
 * where they are the same, above zero where `other` does. The order of UTF-16's code units puts a
 * character past U+FFFF, written as a pair of surrogates, before U+E000, so the first unit that
 * differs is moved to where its code points are. It allocates nothing, so a sort calls it freely.
 */
export function byBytes(one: string, other: string): number {
    for (let at = 0; at < one.length && at < other.length; at++) {
        const [a, b] = [one.charCodeAt(at), other.charCodeAt(at)];
        if (a !== b) {
            return placed(a) - placed(b);
        }
    }
    return one.length - other.length;
}

/**
 * The order of the texts `one` and `other` by their units of UTF-16, which is the order `<` puts
 * them in and the one RFC 8785 sorts an object's members by: below zero where `one` comes first,
 * zero where they are the same, above zero where `other` does. It is {@link byBytes}'s order until
 * a character past U+FFFF, which it puts before U+E000. A sort is given it, never left to its own
 * order, so that the order it relies on is written where it is used.
 */
export function byUnits(one: string, other: string): number {
    return Number(one > other) - Number(one < other);
}

/** Where a unit of UTF-16 is among the code points: a surrogate after every other unit. */
function placed(unit: number): number {
    if (unit < 0xd800) {
        return unit;
    }
    return unit < 0xe000 ? unit + 0x2000 : unit - 0x800;
}

/** Whether `one` and `other` hold the same bytes. Not for a secret: it stops where they differ. */
export function same(one: Uint8Array, other: Uint8Array): boolean {
    return one.length === other.length && one.every((byte, at) => byte === other[at]);
}

/**
 * `text` with each ASCII capital as its small letter, and every other character as it is: the
 * Kelvin sign is no `k`.
 */
export function lower(text: string): string {
    return text.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}

/** `text` with `written` in place of what stands from `start` to before `end`, by its units. */
export function spliced(text: string, start: number, end: number, written: string): string {
    return text.slice(0, start) + written + text.slice(end);
}

/** `text` with each ASCII small letter as its capital, and every other character as it is. */
export function upper(text: string): string {
    return text.replace(/[a-z]/g, (small) => small.toUpperCase());
}

/**
 * `value` in hexadecimal with capitals, `width` digits at least, as a percent-encoding, a
 * Q-encoding and an escape write a byte or a character's code.
 */
export function upperHex(value: number, width: number): string {
    return upper(value.toString(16)).padStart(width, '0');
}

/**
 * Whether `one` and `other` are the same text, whatever the case of their ASCII letters alone, as
 * a header's name, an HTML name and a calendar's name are compared: the Kelvin sign is no `k`.
 */
export function sameAscii(one: string, other: string): boolean {
    return lower(one) === lower(other);
}

/**
 * The runs of the characters Rust's `{:?}` writes as their escape, each its first and last code
 * point, read of `ESCAPED` the first time a text is quoted.
 */
const QUOTED: { escaped?: readonly (readonly [number, number])[] } = {};

/**
 * Whether `{:?}` writes `code` as its escape, by the table `escaped.txt` of the crate
 * `lunarlight-unicode`, at its version of Unicode. The engine's own `\p{…}` answers by the
 * Unicode it was built with, and a message has to say the same in every runtime.
 */
function escaped(code: number): boolean {
    QUOTED.escaped ??= String(ESCAPED.split('\n')[1])
        .split(' ')
        .slice(1)
        .map((run): readonly [number, number] => {
            const [first, last] = run.split('-').map((point) => Number.parseInt(point, 16));
            return [Number(first), Number(last ?? first)];
        });
    const runs = QUOTED.escaped;
    // The first run that does not end before `code`, which holds it where it begins at or before.
    let low = 0;
    let high = runs.length;
    while (low < high) {
        const middle = (low + high) >>> 1;
        if (Number(runs[middle]?.[1]) < code) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return Number(runs[low]?.[0]) <= code;
}

/**
 * `text` quoted as the Rust engines quote a text in a message, which is as Rust's `{:?}` writes a
 * string: half a character is U+FFFD, a quote and a backslash are escaped with a backslash, a
 * tab, a line feed, a carriage return and U+0000 are `\t`, `\n`, `\r` and `\0`, and every other
 * character that is a control, a format character, private, unassigned, a separator of lines or
 * paragraphs, a space other than U+0020, or one that extends the grapheme before it is its escape,
 * such as `\u{1}`. A message of a package says what it refuses in the words every language says it
 * in.
 *
 * Which characters those are is the table `escaped.txt` of the crate `lunarlight-unicode`, at
 * Unicode 17.0.0, the crate's version. A crate writes `{:?}` by the Unicode of the toolchain it is
 * built with, so a character a later Unicode assigns is escaped until both know it.
 *
 * It is not `shown` of `@nightworksio/lunarlight-shown`, which writes a value for a log or a
 * terminal as Rust's `escape_default` does, unquoted and by other rules.
 */
export function debugQuoted(text: string): string {
    return `"${Array.from(wellFormed(text), escape).join('')}"`;
}

function escape(character: string): string {
    switch (character) {
        case '"':
            return String.raw`\"`;
        case '\\':
            return '\\\\';
        case '\t':
            return String.raw`\t`;
        case '\n':
            return String.raw`\n`;
        case '\r':
            return String.raw`\r`;
        case '\0':
            return String.raw`\0`;
        default: {
            const code = Number(character.codePointAt(0));
            return escaped(code) ? String.raw`\u{${code.toString(16)}}` : character;
        }
    }
}
