// HTML's tokens, found as WHATWG's tokenizer finds them, with the bytes of each, as the `xml`
// crate's HTML reader finds them.
//
// Each function here reads one token at a byte of the page and says where it ends, so that the
// tokens lie end to end and cover every byte. What state the tokenizer is in, raw text or markup,
// is the tree's to say: it is the element just opened that decides it.

import { lossy, sameAscii } from '@nightworksio/lunarlight-shared';

import { unescape } from './decode.ts';
import { XmlError } from './error.ts';
import type { Raw } from './names.ts';

/** An attribute of a start tag: its name as written, and what its value says. */
export interface Attribute {
    readonly name: string;
    readonly value: string;
}

/** A start tag, read whole. */
export interface Tag {
    /** The byte its `<` is at. */
    readonly start: number;
    /** The byte past its `>`. */
    readonly end: number;
    /** Its name as written. */
    readonly name: string;
    /** How many bytes its name is. */
    readonly length: number;
    readonly attributes: readonly Attribute[];
    /** Whether it ends in `/>`. Only an element of SVG or `MathML` is closed by that. */
    readonly slash: boolean;
}

/** Bytes of the page, from the first to past the last. */
export type Span = readonly [number, number];

/** One token, by the bytes it stands at. */
export type Token =
    /** Text, to the next byte that starts markup. */
    | { readonly kind: 'text'; readonly start: number; readonly end: number }
    | { readonly kind: 'start'; readonly tag: Tag }
    | { readonly kind: 'end'; readonly tag: Tag }
    /**
     * A comment, or what a browser reads as one: `<?…>`, `<!…>` and `</…>` with no name, and the
     * bytes of what it holds.
     */
    | { readonly kind: 'comment'; readonly end: number; readonly holds: Span }
    /** A document type, and what it holds after `<!DOCTYPE` and its space, and its bytes. */
    | {
          readonly kind: 'doctype';
          readonly end: number;
          readonly inner: string;
          readonly holds: Span;
      }
    /** A CDATA section, read only in SVG and `MathML`, and the bytes of what it holds. */
    | { readonly kind: 'cdata'; readonly end: number; readonly holds: Span }
    /** `</>`, which a browser passes over. */
    | { readonly kind: 'stray'; readonly end: number }
    | { readonly kind: 'eof' };

const LESS = 0x3c;
const GREATER = 0x3e;
const SLASH = 0x2f;
const BANG = 0x21;
const QUESTION = 0x3f;
const EQUALS = 0x3d;
const DASH = 0x2d;

/**
 * Whether `byte` is space as HTML counts it: the ASCII whitespace of the WHATWG Infra standard,
 * which HTML's tokenizer reads. A form feed is space; a carriage return is, because a browser
 * reads every one as a line feed.
 */
export const isSpace = (byte: number | undefined): boolean =>
    byte === 0x09 || byte === 0x0a || byte === 0x0c || byte === 0x0d || byte === 0x20;

const isLetter = (byte: number | undefined): boolean =>
    byte !== undefined && ((byte >= 0x41 && byte <= 0x5a) || (byte >= 0x61 && byte <= 0x7a));

function skipSpace(bytes: Uint8Array, at: number): number {
    let next = at;
    while (isSpace(bytes[next])) {
        next += 1;
    }
    return next;
}

/** The first `byte` at or after `from`, or nothing. */
function find(bytes: Uint8Array, byte: number, from: number): number | undefined {
    const found = bytes.indexOf(byte, from);
    return found === -1 ? undefined : found;
}

/**
 * The `length` bytes at `at`, fewer where the page ends first, each as the character of its number:
 * an ASCII byte as itself, and any other as no ASCII character.
 */
const written = (bytes: Uint8Array, at: number, length: number): string =>
    String.fromCodePoint(...bytes.subarray(at, at + length));

/** Whether `prefix`, ASCII, is written at `at`, whatever its case. */
export const starts = (bytes: Uint8Array, at: number, prefix: string): boolean =>
    sameAscii(written(bytes, at, prefix.length), prefix);

/** Whether `prefix`, ASCII, is written at `at` exactly. */
const startsExactly = (bytes: Uint8Array, at: number, prefix: string): boolean =>
    written(bytes, at, prefix.length) === prefix;

/**
 * Whether the `<` at `at` starts markup. One before anything else, a space or a digit among them,
 * is text, as it is at the end of the page.
 */
function opens(bytes: Uint8Array, at: number): boolean {
    const next = bytes[at + 1];
    if (isLetter(next) || next === BANG || next === QUESTION) {
        return true;
    }
    return next === SLASH && at + 2 < bytes.length;
}

/**
 * The token at `at`. A CDATA section is read where `cdata` says the element open allows one;
 * elsewhere `<![CDATA[` starts a comment.
 *
 * @throws {XmlError} `syntax` for a tag the page ends in. A browser drops such a tag, and with it
 * every byte from its `<`, so it is refused rather than read as something it is not.
 */
export function token(bytes: Uint8Array, at: number, cdata: boolean): Token {
    if (at >= bytes.length) {
        return { kind: 'eof' };
    }
    if (bytes[at] === LESS && opens(bytes, at)) {
        return markup(bytes, at, cdata);
    }
    let end = at + 1;
    for (;;) {
        const found = find(bytes, LESS, end);
        if (found === undefined) {
            return { kind: 'text', start: at, end: bytes.length };
        }
        if (opens(bytes, found)) {
            return { kind: 'text', start: at, end: found };
        }
        end = found + 1;
    }
}

/** The markup whose `<` is at `at`. */
function markup(bytes: Uint8Array, at: number, cdata: boolean): Token {
    const next = bytes[at + 1];
    if (next === BANG) {
        return declaration(bytes, at, cdata);
    }
    if (next === QUESTION) {
        return bogus(bytes, at + 1);
    }
    if (next === SLASH) {
        return closing(bytes, at);
    }
    return { kind: 'start', tag: tag(bytes, at + 1, at) };
}

/**
 * The markup whose `<!` is at `at`: a comment, a document type, a CDATA section where `cdata` says
 * one is read, or what a browser reads as a comment.
 */
function declaration(bytes: Uint8Array, at: number, cdata: boolean): Token {
    if (bytes[at + 2] === DASH && bytes[at + 3] === DASH) {
        return comment(bytes, at);
    }
    if (starts(bytes, at + 2, 'doctype')) {
        return doctype(bytes, at);
    }
    if (cdata && startsExactly(bytes, at + 2, '[CDATA[')) {
        const inner = at + 9;
        const close = findText(bytes, ']]>', inner);
        return close === undefined
            ? { kind: 'cdata', end: bytes.length, holds: [inner, bytes.length] }
            : { kind: 'cdata', end: close + 3, holds: [inner, close] };
    }
    return bogus(bytes, at + 2);
}

/** The markup whose `</` is at `at`: an end tag, `</>`, or what a browser reads as a comment. */
function closing(bytes: Uint8Array, at: number): Token {
    const after = bytes[at + 2];
    if (after === GREATER) {
        return { kind: 'stray', end: at + 3 };
    }
    if (isLetter(after)) {
        return { kind: 'end', tag: tag(bytes, at + 2, at) };
    }
    return bogus(bytes, at + 2);
}

/** The first `text`, ASCII, at or after `from`, or nothing. */
function findText(bytes: Uint8Array, text: string, from: number): number | undefined {
    const first = Number(text.codePointAt(0));
    for (let at = bytes.indexOf(first, from); at !== -1; at = bytes.indexOf(first, at + 1)) {
        if (startsExactly(bytes, at, text)) {
            return at;
        }
    }
    return undefined;
}

/**
 * A comment from `<!--`, to the first `-->` or `--!>`, or to the end of the page. `<!-->` and
 * `<!--->` are comments that hold nothing.
 */
function comment(bytes: Uint8Array, at: number): Token {
    const open = at + 4;
    if (bytes[open] === GREATER) {
        return { kind: 'comment', end: open + 1, holds: [open, open] };
    }
    if (bytes[open] === DASH && bytes[open + 1] === GREATER) {
        return { kind: 'comment', end: open + 2, holds: [open, open] };
    }
    for (let from = bytes.indexOf(DASH, open); from !== -1; from = bytes.indexOf(DASH, from + 1)) {
        if (startsExactly(bytes, from, '-->')) {
            return { kind: 'comment', end: from + 3, holds: [open, from] };
        }
        if (startsExactly(bytes, from, '--!>')) {
            return { kind: 'comment', end: from + 4, holds: [open, from] };
        }
    }
    // The dashes the page ends in had begun to close it, so a browser leaves them out of what it
    // holds.
    const begun = ['--!', '--', '-'].find(
        (tail) =>
            bytes.length - tail.length >= open &&
            startsExactly(bytes, bytes.length - tail.length, tail),
    );
    return {
        kind: 'comment',
        end: bytes.length,
        holds: [open, bytes.length - (begun?.length ?? 0)],
    };
}

/** What a browser reads as a comment, from `inner` to the first `>`, or to the end of the page. */
function bogus(bytes: Uint8Array, inner: number): Token {
    const close = find(bytes, GREATER, inner);
    return close === undefined
        ? { kind: 'comment', end: bytes.length, holds: [inner, bytes.length] }
        : { kind: 'comment', end: close + 1, holds: [inner, close] };
}

/**
 * A document type, from `<!DOCTYPE` to the first `>`, which ends it even inside a quoted
 * identifier, or to the end of the page. What it holds starts after the space that follows
 * `<!DOCTYPE`.
 */
function doctype(bytes: Uint8Array, at: number): Token {
    const inner = skipSpace(bytes, at + 9);
    const close = find(bytes, GREATER, inner);
    const end = close ?? bytes.length;
    return {
        kind: 'doctype',
        end: close === undefined ? bytes.length : close + 1,
        inner: lossy(bytes.subarray(inner, end)),
        holds: [inner, end],
    };
}

/**
 * The tag whose name starts at `name` and whose `<` is at `at`. An end tag is read the same way: a
 * browser reads its attributes, and drops them.
 */
function tag(bytes: Uint8Array, name: number, at: number): Tag {
    let next = name;
    while (bytes[next] !== undefined && !endsName(bytes[next])) {
        next += 1;
    }
    const written = lossy(bytes.subarray(name, next));
    const length = next - name;
    const attributes: Attribute[] = [];
    const finished = (end: number, slash: boolean): Tag => ({
        start: at,
        end,
        name: written,
        length,
        attributes,
        slash,
    });
    for (;;) {
        next = skipSpace(bytes, next);
        const byte = bytes[next];
        if (byte === undefined) {
            throw new XmlError('syntax', bytes, at);
        }
        if (byte === GREATER) {
            return finished(next + 1, false);
        }
        if (byte === SLASH) {
            if (bytes[next + 1] === GREATER) {
                return finished(next + 2, true);
            }
            // A slash that does not end the tag is passed over.
            next += 1;
            continue;
        }
        const [read, after] = attribute(bytes, next);
        attributes.push(read);
        next = after;
    }
}

/** Whether `byte` ends a tag's name. */
const endsName = (byte: number | undefined): boolean =>
    isSpace(byte) || byte === SLASH || byte === GREATER;

/**
 * The attribute whose name starts at `at`, and where the tag goes on after it: past the end of the
 * page where the page ends in it, which leaves the tag unended. A name runs to a space, `/`, `>` or
 * `=`, but its first character may be `=`. A value may be quoted, unquoted, or not there at all.
 */
function attribute(bytes: Uint8Array, at: number): readonly [Attribute, number] {
    let next = at + 1;
    while (bytes[next] !== undefined && !endsName(bytes[next]) && bytes[next] !== EQUALS) {
        next += 1;
    }
    const name = lossy(bytes.subarray(at, next));
    const equals = skipSpace(bytes, next);
    if (bytes[equals] !== EQUALS) {
        return [{ name, value: '' }, next];
    }
    const opening = skipSpace(bytes, equals + 1);
    const quote = bytes[opening];
    let value: readonly [number, number];
    let after: number;
    if (quote === 0x22 || quote === 0x27) {
        const close = find(bytes, quote, opening + 1) ?? bytes.length;
        value = [opening + 1, close];
        after = close + 1;
    } else {
        // An unquoted value runs to a space or a `>`, so `a=>` has an empty value, and the `>` ends
        // the tag.
        let end = opening;
        while (bytes[end] !== undefined && !isSpace(bytes[end]) && bytes[end] !== GREATER) {
            end += 1;
        }
        value = [opening, end];
        after = end;
    }
    return [{ name, value: unescape(lossy(bytes.subarray(...value)), true) }, after];
}

/**
 * Where the raw text of an element named `name`, folded, starting at `at`, ends: at its end tag,
 * or at the end of the page.
 */
export function rawEnd(bytes: Uint8Array, at: number, raw: Raw, name: string): number {
    const closes = (from: number): boolean =>
        bytes[from] === LESS &&
        bytes[from + 1] === SLASH &&
        starts(bytes, from + 2, name) &&
        endsName(bytes[from + 2 + name.length]);
    switch (raw) {
        case 'plain':
            return bytes.length;
        case 'text':
        case 'escapable':
            for (
                let from = bytes.indexOf(LESS, at);
                from !== -1;
                from = bytes.indexOf(LESS, from + 1)
            ) {
                if (closes(from)) {
                    return from;
                }
            }
            return bytes.length;
        case 'script':
            return scriptEnd(bytes, at, closes);
    }
}

/**
 * Where a script is in its text: in plain `data`; in an `escaped` stretch, opened by `<!--`; or in a
 * `doubled` one, opened inside an escaped stretch by `<script>`.
 */
type ScriptState = 'data' | 'escaped' | 'doubled';

/**
 * Where a script that starts at `at` ends. Inside `<!--`, a `<script>` starts a stretch in which
 * `</script>` closes the stretch rather than the script, as a browser reads it; `-->` ends both.
 */
function scriptEnd(bytes: Uint8Array, at: number, closes: (from: number) => boolean): number {
    let state: ScriptState = 'data';
    for (let from = at; bytes[from] !== undefined; from += 1) {
        if (state !== 'doubled' && closes(from)) {
            return from;
        }
        state = scriptState(bytes, from, state, closes);
    }
    return bytes.length;
}

/**
 * The state a script in `state` is in once it reads the byte at `from`: `<!--` opens an escaped
 * stretch, `<script>` in it a doubled one, `</script>` in that goes back to the escaped one, and
 * `-->` ends either. A `</script>` that closes the script itself, outside a doubled stretch,
 * {@link scriptEnd} has stopped at.
 */
function scriptState(
    bytes: Uint8Array,
    from: number,
    state: ScriptState,
    closes: (from: number) => boolean,
): ScriptState {
    // `-->` ends a stretch, and leaves data as it is. Its dashes may be those of the `<!--` that
    // opened the stretch, as a browser reads `<!-->`.
    if (bytes[from - 2] === DASH && bytes[from - 1] === DASH && bytes[from] === GREATER) {
        return 'data';
    }
    switch (state) {
        case 'data':
            return startsExactly(bytes, from, '<!--') ? 'escaped' : 'data';
        case 'escaped':
            return starts(bytes, from, '<script') && endsName(bytes[from + 7])
                ? 'doubled'
                : 'escaped';
        case 'doubled':
            return closes(from) ? 'escaped' : 'doubled';
    }
}
