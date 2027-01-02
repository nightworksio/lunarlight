// Looking along a line, in time that grows with the line and no faster.
//
// A line is untrusted input, and a rule that looks ahead from every place it could start reads
// a line of nothing but such places once for each of them. So whatever reads keys keeps to this:
//
// - a look back ends at the separator before it, so no two overlap;
// - a look ahead that may answer "no value" ends where another start cannot be, or after `MOST_LOOK`
//   bytes;
// - what is longer than that is a value. It is read to its end and removed, and nothing starts
//   within it again.
//
// Every look goes through one of these functions, which is what lets a test count them. Each
// takes the places in a text where it begins, and answers the place where it ended.

import { lossy, lower } from '@nightworksio/lunarlight-shared';

import { type Like, anyOf, has, members, noneOf } from './bytes.ts';

/** Where a part of a text starts and ends. */
export type Range = readonly [start: number, end: number];

/**
 * The furthest a look may go and still find no value. No word, placeholder or note about a value
 * is as long.
 */
export const MOST_LOOK = 128;

const isBackslash = anyOf('\\');
const isQuote = anyOf('"\'');
const isApostrophe = anyOf("'");
const isBacktick = anyOf('`');
const isPrefix = members((byte) => /[A-Za-z8$@]/.test(String.fromCodePoint(byte)));
const opens = anyOf('[{');
const closes = anyOf(']}');

/** Where the bytes from `from` on that are `like` that end. */
export function run(text: Uint8Array, like: Like, from: number, to: number = text.length): number {
    let at = from;
    while (at < to && like(text[at])) {
        at++;
    }
    return at;
}

/** Where the bytes before `to` that are `like` that begin. */
export function back(text: Uint8Array, like: Like, to: number, from = 0): number {
    // Where `to` is before `from`, nothing is between them, and it is where they begin.
    const start = Math.min(from, to);
    return start + text.subarray(start, to).findLastIndex((byte) => !like(byte)) + 1;
}

/**
 * Where the first of `sorted` is that `holds`, which holds for each after it too, or how many there
 * are where it holds for none. It is halved to, so that a line of many places is not one walk over
 * them for each.
 */
export function firstOf<T>(sorted: readonly T[], holds: (one: T) => boolean): number {
    let low = 0;
    let high = sorted.length;
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        const [isPast] = sorted.slice(middle, middle + 1).map(holds);
        if (isPast === true) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    return low;
}

/** As much from `from` on as a pattern may look at. */
export function window(text: Uint8Array, from: number): Uint8Array {
    return text.subarray(from, from + MOST_LOOK);
}

const isApartSign = anyOf(' \t,;)]}&|<>');

/** Whether `byte` ends a word, as a blank does and as the end of a line does, which is none. */
export function isApart(byte: number | undefined): boolean {
    return byte === undefined || isApartSign(byte);
}

const isOfWord = noneOf(' \t"\'\\`$');
const isBlank = anyOf(' \t');
const isShellEnd = anyOf(';|&)<>');
const isClosing = anyOf(',)]}');
const isOfText = noneOf('"\\`');
const isOfLiteral = noneOf("'\\");
const isOfName = members((byte) => /\w/.test(String.fromCodePoint(byte)));

/**
 * Where the word that a shell reads at `from` ends, where there is no more than one reading of it: a
 * word with no quote, no backslash, no backtick and no `$` but that of a name alone, or one string that
 * closes on the line, and the word with it, with no backslash and no command in it. Nothing tells of
 * any other.
 */
export function plainWord(text: Uint8Array, from: number): number | undefined {
    if (isQuote(text[from])) {
        const isLiteral = has(text, "'", from);
        const end = run(text, isLiteral ? isOfLiteral : isOfText, from + 1);
        const isCommand = !isLiteral && hasCommand(text.subarray(from, end));
        const isClosed = text[end] === text[from] && endsWord(text, end + 1);
        return isClosed && !isCommand ? end + 1 : undefined;
    }
    const isBraced = has(text, '${', from);
    const isNamed = has(text, '$', from);
    const name = from + Number(isNamed) + Number(isBraced);
    const end = run(text, isNamed ? isOfName : isOfWord, name);
    const stop = end + Number(isBraced && has(text, '}', end));
    const isWhole = isNamed ? end > name && isBraced === stop > end : true;
    return isWhole && (stop === text.length || isBlank(text[stop])) ? stop : undefined;
}

/** Where the bytes at `from` end that say nothing in a word but themselves. */
export function wordEnd(text: Uint8Array, from: number): number {
    return run(text, isOfWord, from);
}

/**
 * Whether the word of a shell ends at `at`, or what it is listed in does: a shell reads on through a
 * `,`, a `]` and a `}`, so nothing but closing marks may be between one of them and a blank.
 */
function endsWord(text: Uint8Array, at: number): boolean {
    const end = run(text, isClosing, at);
    return isShellEnd(text[at]) || end === text.length || isBlank(text[end]);
}

/** Whether a `$(` is in `text`. */
function hasCommand(text: Uint8Array): boolean {
    return text.some((_, at) => has(text, '$(', at));
}

/**
 * The quote that is open where a command line ends, and `open` is where it starts. A backslash escapes
 * the next byte, in single quotes only where that is not read the short way.
 */
export function quoting(
    line: Uint8Array,
    open: number | undefined,
    isShort: boolean,
): number | undefined {
    let quote = open;
    let isEscaped = false;
    for (const byte of line) {
        if (isEscaped) {
            isEscaped = false;
        } else if (isBackslash(byte) && !(isShort && isApostrophe(quote))) {
            isEscaped = true;
        } else if (quote === undefined ? isQuote(byte) : byte === quote) {
            quote = quote === undefined ? byte : undefined;
        }
    }
    return quote;
}

/** What a string is closed by, as the quote it begins with says. */
export interface Quote {
    readonly byte: number;
    /** How many backslashes are before the quote: those of the strings it is written in. */
    readonly level: number;
    /** Whether it is three quotes, as Python and TOML begin a string of several lines. */
    readonly triple: boolean;
    /** Whether two of the quote within it are one that is written, as YAML has them. */
    readonly doubled: boolean;
    /** Whether no backslash within it escapes it, as a shell reads one between single quotes. */
    readonly plain?: boolean | undefined;
}

/** What is known of the string that may begin somewhere. */
export interface Around {
    /** Whether an apostrophe before it is open, which the next one may close. */
    readonly apostrophe?: boolean;
    /** Whether a backtick begins a string there, as it does in code and not in prose. */
    readonly backtick?: boolean;
    /** Whether a string between single quotes ends where a shell has it end. */
    readonly isShort?: boolean | undefined;
}

/**
 * What a string may have before its quote: the letters of Python, C, SQL and Swift, in small letters
 * where they may be either, and the signs of a shell and of C#.
 */
export const PREFIXES: readonly string[] = [
    'b',
    'r',
    'u',
    'f',
    'br',
    'rb',
    'fr',
    'rf',
    'u8',
    'L',
    'N',
    'E',
    'X',
    '$',
    '@',
    '$@',
    '@$',
];

/** How many bytes at `from` are before the quote of a string that begins there. */
function prefixed(text: Uint8Array, from: number): number {
    const end = run(text, isPrefix, from, from + 2);
    const prefix = lossy(text.subarray(from, end));
    return PREFIXES.includes(prefix) || PREFIXES.includes(lower(prefix)) ? end - from : 0;
}

/**
 * The quote that begins at `from`, or after what a string may have before it, and where what is in
 * its string starts, where one does.
 */
export function opening(
    text: Uint8Array,
    from: number,
    { apostrophe = false, backtick = false, isShort = false }: Around = {},
): { readonly quote: Quote; readonly start: number } | undefined {
    const begun = from + prefixed(text, from);
    const first = run(text, isBackslash, begun);
    const byte = text[first];
    if (byte === undefined || !(isQuote(byte) || (backtick && isBacktick(byte)))) {
        return undefined;
    }
    const level = first - begun;
    const triple =
        level === 0 && isQuote(byte) && text[first + 1] === byte && text[first + 2] === byte;
    const plain = isShort && isApostrophe(byte) && !triple;
    const doubled = level === 0 && isApostrophe(byte) && !triple && !apostrophe && !plain;
    return { quote: { byte, level, triple, doubled, plain }, start: first + (triple ? 3 : 1) };
}

/**
 * Where the string that `quote` began, and that goes on at `from`, ends: where what is in it does,
 * and past its closing quote. Nothing where it does not.
 *
 * In JSON within a string every quote has backslashes before it, and one that is part of a value
 * has more, at any depth. So the first quote says what the others are measured by.
 */
export function closing(
    text: Uint8Array,
    from: number,
    { byte, level, triple, doubled, plain }: Quote,
): Range | undefined {
    let escapes = 0;
    for (let at = from; at !== text.length; at++) {
        if (isBackslash(text[at])) {
            escapes++;
            continue;
        }
        if (text[at] === byte && (plain || surrounds(escapes, level))) {
            const isNext = text[at + 1] === byte;
            if (doubled && isNext) {
                at++;
            } else if (!triple) {
                return [at - Math.min(escapes, level), at + 1];
            } else if (isNext && text[at + 2] === byte) {
                return [at, at + 3];
            }
        }
        escapes = 0;
    }
    return undefined;
}

/**
 * What is between the quotes that `from` is the first of, or after it where no other follows, where
 * that is something.
 */
export function quoted(text: Uint8Array, from: number, around?: Around): Range | undefined {
    const opened = opening(text, from, around);
    if (opened === undefined) {
        return undefined;
    }
    const { quote, start } = opened;
    const [end] = closing(text, start, quote) ?? [text.length];
    return end > start ? [start, end] : undefined;
}

/**
 * Whether a quote with `escapes` before it is one of those that stand around a value at `level`,
 * or around the string that value is written in.
 */
function surrounds(escapes: number, level: number): boolean {
    // Fewer than `level` are the escapes of what the value is in, and count as none of its own.
    return Math.max(escapes - level, 0) % (2 * (level + 1)) === 0;
}

/**
 * Where the list or the object ends that starts at `from`, or the text where it does not, and
 * whether its bracket closes it there. Where the string it is written in ends first, or the text
 * does, it does not.
 *
 * One look at each byte and two numbers to remember, so how deep it goes costs nothing. A bracket
 * in a string does not count.
 *
 * `level` is how many escapes the quotes of the strings in it have, as the quote of its key says.
 * Where nothing says, the first quote does, but a list that does not close before the string around
 * it does has none, and the quote that ends that string would be taken for one.
 */
export function balanced(
    text: Uint8Array,
    from: number,
    level?: number,
): readonly [number, boolean] {
    const reading: Reading = { depth: 0, escapes: 0, level, within: undefined };
    for (const [offset, byte] of text.subarray(from).entries()) {
        const at = from + offset;
        if (isBackslash(byte)) {
            reading.escapes++;
            continue;
        }
        const quote = isQuote(byte);
        const end = quote ? atQuote(text, at, reading) : atBracket(at, byte, reading);
        if (end !== undefined) {
            return [end, !quote];
        }
        reading.escapes = 0;
    }
    return [text.length, false];
}

/** What {@link balanced} remembers as it reads. */
interface Reading {
    /** How many lists and objects are open. */
    depth: number;
    /** How many backslashes are right before this byte. */
    escapes: number;
    /** How many escapes the quotes around the first string have: those of what it is in. */
    level: number | undefined;
    /** The quote the string that is open began with, if one is. */
    within: number | undefined;
}

/** Reads the quote at `at`. Where the string that all of it is in ends there, that end. */
function atQuote(text: Uint8Array, at: number, reading: Reading): number | undefined {
    const quote = text[at];
    if (reading.within !== undefined && reading.within !== quote) {
        return undefined;
    }
    reading.level ??= reading.escapes;
    if (has(text, '"', at) && reading.escapes < reading.level) {
        // The string that all of this is in ends here.
        return at - reading.escapes;
    }
    if (reading.escapes >= reading.level && surrounds(reading.escapes, reading.level)) {
        reading.within = reading.within === undefined ? quote : undefined;
    }
    return undefined;
}

/** Reads `byte` at `at`, which is no quote. Where the list or the object ends there, past it. */
function atBracket(at: number, byte: number, reading: Reading): number | undefined {
    if (reading.within !== undefined) {
        return undefined;
    }
    if (opens(byte)) {
        reading.depth++;
    } else if (closes(byte)) {
        reading.depth--;
        if (reading.depth === 0) {
            return at + 1;
        }
    }
    return undefined;
}
