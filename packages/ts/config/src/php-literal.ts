// PHP's quoted strings, as the Rust crate reads and writes them: what one says, as PHP reads it, and
// how a text is written as one. A string in single quotes says what is between them, but for `\'`
// and `\\`; one in double quotes has PHP's escapes, and works out a variable or the code after `{$`
// or `${`, so that it says what the program makes of it when it runs: here, nothing. Neither does
// one whose escapes make bytes that are not UTF-8.

import { isControl, textOf, utf8 } from '@nightworksio/lunarlight-shared';

/** @internal The quotes a string is written in. */
export type Quote = "'" | '"';

/** One character or escape between a string's quotes: where it starts and ends, and the bytes it says. */
interface Piece {
    readonly start: number;
    readonly end: number;
    readonly said: readonly number[];
}

/** The simple escapes of double quotes, and what each says. */
const SIMPLE: Readonly<Record<string, number>> = {
    n: 0x0a,
    t: 0x09,
    r: 0x0d,
    v: 0x0b,
    e: 0x1b,
    f: 0x0c,
    '\\': 0x5c,
    $: 0x24,
    '"': 0x22,
};

/**
 * The quotes of the string `written`, where what is between them starts, and its pieces; nothing
 * where it is no string in quotes, or where PHP works out a part of it.
 */
function pieces(written: string): { quote: Quote; opening: number; pieces: Piece[] } | undefined {
    const skip = written.startsWith('b') || written.startsWith('B') ? 1 : 0;
    const quote = written[skip];
    if ((quote !== "'" && quote !== '"') || written.length < skip + 2 || !written.endsWith(quote)) {
        return undefined;
    }
    const inside = written.slice(skip + 1, -1);
    const found: Piece[] = [];
    let at = 0;
    while (at < inside.length) {
        const read = piece(inside, at, quote);
        if (read === undefined) {
            return undefined;
        }
        const [length, said] = read;
        found.push({ start: at, end: at + length, said });
        at += length;
    }
    return { quote, opening: skip + 1, pieces: found };
}

/**
 * The character or escape at `at` of `inside`, what is between quotes of `quote`: how many
 * characters it is and the bytes it says; nothing where it ends the string or PHP works it out.
 */
function piece(inside: string, at: number, quote: Quote): [number, readonly number[]] | undefined {
    // Within the text, so a character is there, a pair of surrogates one.
    const character = String.fromCodePoint(Number(inside.codePointAt(at)));
    const next = inside[at + 1];
    if (character === '\\') {
        if (next === undefined) {
            return undefined;
        }
        if (quote === '"') {
            return escape(inside, at);
        }
        return next === '\\' || next === "'" ? [2, [...utf8(next)]] : [1, [0x5c]];
    }
    if (character === quote || (quote === '"' && worked(character, next))) {
        return undefined;
    }
    return [character.length, [...utf8(character)]];
}

/** Whether `character`, then `next`, starts what PHP works out in double quotes: a variable or code. */
function worked(character: string, next: string | undefined): boolean {
    const variable = next === '{' || /[A-Za-z_\u0080-\uffff]/u.test(next ?? '');
    return (character === '$' && variable) || (character === '{' && next === '$');
}

/** @internal What the string `written` says, with its quotes; nothing where PHP works it out. */
export function said(written: string): { quote: Quote; said: string } | undefined {
    const read = pieces(written);
    if (read === undefined) {
        return undefined;
    }
    const text = textOf(Uint8Array.from(read.pieces.flatMap((piece) => piece.said)));
    return text === undefined ? undefined : { quote: read.quote, said: text };
}

/**
 * The digits `text` has from `from`, `most` of them at most, in `radix`: how many, and their value.
 * Counted where they are, so that an escape costs as many steps as it is long.
 */
function digits(text: string, from: number, most: number, radix: number): [number, number] {
    let end = from;
    while (end - from < most && Number.parseInt(text.charAt(end), radix) >= 0) {
        end += 1;
    }
    return [end - from, Number.parseInt(text.slice(from, end), radix)];
}

/**
 * The escape whose backslash is at `at` of `text`, in double quotes: how many characters it is and
 * the bytes it says. A backslash that starts no escape is itself; nothing for a `\u{…}` that names no
 * character.
 */
function escape(text: string, at: number): [number, number[]] | undefined {
    // A backslash at the end is no escape, so a character follows it.
    const next = text.charAt(at + 1);
    const simple = SIMPLE[next];
    if (simple !== undefined) {
        return [2, [simple]];
    }
    // PHP keeps the last byte of an octal escape past `\377`.
    const [octal, byte] = digits(text, at + 1, 3, 8);
    if (octal > 0) {
        return [octal + 1, [byte & 0xff]];
    }
    const [hex, value] = digits(text, at + 2, 2, 16);
    if (next === 'x' && hex > 0) {
        return [hex + 2, [value & 0xff]];
    }
    if (next === 'u' && text[at + 2] === '{') {
        const [count, point] = digits(text, at + 3, Infinity, 16);
        const surrogate = point >= 0xd800 && point <= 0xdfff;
        if (count === 0 || text[at + 3 + count] !== '}' || point > 0x10ffff || surrogate) {
            return undefined;
        }
        return [count + 4, [...utf8(String.fromCodePoint(point))]];
    }
    return [1, [0x5c]];
}

/** @internal `text` between the quotes of `quote`, escaped as PHP reads it back. */
export function escaped(text: string, quote: Quote): string {
    let out = '';
    for (const character of text) {
        const point = Number(character.codePointAt(0));
        if (character === '\\' || character === quote || (quote === '"' && character === '$')) {
            out += `\\${character}`;
        } else if (quote === "'") {
            out += character;
        } else if (character === '\n') {
            out += String.raw`\n`;
        } else if (character === '\r') {
            out += String.raw`\r`;
        } else if (character === '\t') {
            out += String.raw`\t`;
        } else if (isControl(point)) {
            out += String.raw`\u{${point.toString(16)}}`;
        } else {
            out += character;
        }
    }
    return out;
}

/** @internal `text` in the quotes of `quote`. */
export function quoted(text: string, quote: Quote): string {
    return `${quote}${escaped(text, quote)}${quote}`;
}

/**
 * Whether the bytes of `whole` from `at` are those of `piece`. A byte past its end is none, so a
 * piece longer than what is left is not there.
 */
function says(whole: Uint8Array, at: number, piece: Piece): boolean {
    return piece.said.every((byte, index) => whole[at + index] === byte);
}

/**
 * @internal The string `written` changed to say `fresh`, in its own quotes: what it writes at its
 * start and its end that says what `fresh` starts and ends with is kept as it is written, escapes
 * and all, and what is between is written again.
 */
export function changed(written: string, fresh: string): string | undefined {
    const read = pieces(written);
    if (read === undefined) {
        return undefined;
    }
    const { quote, opening } = read;
    const body = written.slice(opening, -1);
    const wanted = utf8(fresh);
    let head = 0;
    let saidHead = 0;
    let kept = 0;
    for (const piece of read.pieces) {
        if (!says(wanted, saidHead, piece)) {
            break;
        }
        head = piece.end;
        saidHead += piece.said.length;
        kept += 1;
    }
    let tail = body.length;
    let unsaid = wanted.length;
    for (const piece of read.pieces.slice(kept).reverse()) {
        const start = unsaid - piece.said.length;
        if (start < saidHead || !says(wanted, start, piece)) {
            break;
        }
        tail = piece.start;
        unsaid = start;
    }
    const middle = textOf(wanted.subarray(saidHead, unsaid));
    if (middle === undefined) {
        return undefined;
    }
    const made = `${written.slice(0, opening)}${body.slice(0, head)}${escaped(middle, quote)}${body.slice(tail)}${quote}`;
    // A piece kept beside what is written again may be read with it, as a `$` before a letter is:
    // then the whole of it is written again.
    return said(made)?.said === fresh
        ? made
        : `${written.slice(0, opening - 1)}${quoted(fresh, quote)}`;
}
