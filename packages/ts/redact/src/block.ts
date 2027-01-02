// A private key written over several lines.
//
// It is the one credential a pattern over a line cannot hold, and the one that must not be left
// half removed. What is remembered from one line to the next is a single number, so a stream
// forgets each line of a key as it goes, however long the key is and whether or not its end ever
// comes.
//
// A key begins at the line that says so, or at a body that begins as only a private key's does: one
// split over files or put together from strings has no such line. An end with no beginning before it
// runs back over the lines of a body right above it, as far as `MOST_RUN` of them.

import { anyOf, has, noneOf } from './bytes.ts';
import { Pattern, taken } from './pattern.ts';
import { type Range, back, run } from './scan.ts';

/**
 * Where a key begins or ends. Nothing two of them could share is in it, so the last one is the
 * same wherever a line is cut. A certificate and a public key open otherwise.
 */
export const PRIVATE_KEY = {
    name: 'private_key',
    pattern: '-----(BEGIN|END) (?:[A-Z0-9]{1,16} ){0,2}PRIVATE KEY',
} as const;

/**
 * The most bytes an edge has, so the fewest that must be kept of a line for an edge that is still
 * arriving.
 */
export const MOST_EDGE_BYTES: number = '-----BEGIN PRIVATE KEY'.length + 2 * 17;

/**
 * How far a key goes on in a line that it does not end in, as in a JSON string with its breaks
 * written `\n`: as long as it reads as a key. A header is read before a word of the body, as each
 * of its names would read as one, and its value goes on to a backslash, or to the five dashes every
 * edge begins with and no further, so a key never goes on into the next one.
 */
export const WITHIN: string = String.raw`^(?:(?:Proc-Type|DEK-Info|Version|Comment): (?:[^\\-]|-{1,4}(?:[^-]|$))*|\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,})*[ \t]*`;

/**
 * Where a key's body begins with no line before it that says so. It is the start of what DER writes
 * for a private key: its first sequence and the version after it, in PKCS #8, in PKCS #1 and in SEC 1,
 * with the length of the sequence in one byte, in two or in none; or OpenSSH's own name. A
 * certificate and a public key begin otherwise, as no version follows their first sequence. It begins
 * a word, as Base64 is never cut within one.
 */
export const BODY_START =
    '(?:^|[^A-Za-z0-9+/=])((?:MII[A-Za-z0-9+/]{3}IBA(?:D|A[JK])|MI[GH][A-Za-z0-9+/]AgE(?:AM|BB)|M[A-Za-z0-9+/]{2}CAQ(?:Aw|EE)|b3BlbnNzaC1rZXktdjE)[A-Za-z0-9+/=]*)';

/**
 * The most lines an end with no beginning runs back over: the body of a key of 8192 bits is a
 * hundred.
 */
export const MOST_RUN = 128;

/** The lines of a key that are not its body. */
export const HEADER: string = String.raw`(?:^|[ \t])(?:Proc-Type|DEK-Info|Version|Comment): `;

/** A word of a key's body, which may be the end of a string in source code. */
export const BODY: string = String.raw`^["']?[A-Za-z0-9+/=]+(?:\\+[nr])*["']?[,;\\]*$`;

/** What only a full line of a key's body is as long as. */
export const FULL = 40;

const edge = new Pattern(PRIVATE_KEY.pattern);
const within = new Pattern(WITHIN);
const header = new Pattern(HEADER);
const body = new Pattern(BODY);
/** Where a body begins that no line before it said would. */
export const bodyStart: Pattern = new Pattern(BODY_START);

const isSpace = anyOf(' \t');
const isWord = noneOf(' \t');

/** The signs of Base64, which a key's body is written in. */
const isOfBody = anyOf('ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=');
/** What may stand after a line of a body in source code. */
const isAfterBody = anyOf('"\',;\\');
const isQuote = anyOf('"\'');
const isBreakLetter = anyOf('nr');
const BACKSLASH = 0x5c;

/**
 * A private key that has begun and not ended: how many words stand before each of its lines.
 * Nothing where it began in a line that was not read, until a line of it tells.
 */
export interface Open {
    readonly before: number | undefined;
}

/** Where a key begins or ends, with the dashes after it, or where a body begins. */
interface Edge {
    readonly start: number;
    readonly end: number;
    readonly begins: boolean;
}

/**
 * Where `line` has a private key that begins in it, and the last of them where the line did not
 * end it.
 *
 * The edges are found first and once. Looked for from each beginning, the end of a key that has
 * none would be looked for to the end of the line by every one of them.
 */
export function keysIn(line: Uint8Array): { found: Range[]; open: Open | undefined } {
    const found: Range[] = [];
    let open: Open | undefined;
    let began: Edge | undefined;
    const edges = edgesOf(line);
    // Up to the last end, a key is what is between a beginning and the end after it. A beginning
    // after the last end finds no end here.
    const ends = edges.findLastIndex((edge) => !edge.begins) + 1;
    for (const edge of edges) {
        if (edge.begins) {
            began ??= edge;
        } else if (began) {
            found.push([began.start, edge.end]);
            began = undefined;
        }
    }
    // After it, each beginning is a key that goes on as long as its lines read as one. A body the
    // key before it goes on into is of that key. One it stops short of is a key of its own. A key
    // never goes on into the edge of the next, as no part of it takes five dashes, so only a body
    // starts within one.
    let reached = 0;
    for (const [at, edge] of edges.entries()) {
        if (at >= ends && edge.start >= reached) {
            const rest = line.subarray(edge.end);
            const end = edge.end + within.reach(rest);
            open =
                end === line.length
                    ? { before: wordsOf(line.subarray(0, edge.start)).length }
                    : undefined;
            found.push([edge.start, end]);
            reached = end;
        }
    }
    return { found, open };
}

/** Where keys begin and end in `text`, and where a body begins that no line before it said would. */
function edgesOf(text: Uint8Array): Edge[] {
    const all: Edge[] = [];
    let found = edge.search(text);
    while (found) {
        const end = past(text, '-----', past(text, ' BLOCK', found.end));
        all.push({
            start: found.start,
            end,
            begins: has(text, '-----B', found.start),
        });
        found = edge.search(text, found.end);
    }
    found = bodyStart.search(text);
    while (found) {
        const [start, end] = taken(found);
        all.push({ start, end, begins: true });
        found = bodyStart.search(text, found.end);
    }
    return all.toSorted((one, other) => one.start - other.start);
}

/**
 * Where the end of a key is in `line`, where it is the first edge there: a key that began on a line
 * above, or none did.
 */
export function firstEnd(line: Uint8Array): Range | undefined {
    const first = edgesOf(line)[0];
    return first && !first.begins ? [first.start, first.end] : undefined;
}

/**
 * Where the last word of `line` is, where the line can be one of a key's body with `before` words in
 * front of it, as in a log, or nothing.
 */
export function bodyIn(line: Uint8Array, before: number): Range | undefined {
    const words = wordsOf(line);
    const last = words.at(-1);
    const isBody =
        (words.length === 1 || words.length === before + 1) && body.test(lastOf(line, words));
    return isBody ? last : undefined;
}

/**
 * Where the longest end of the last word of `line` is that a line of a key's body may be, or nothing
 * where none is. The whole word is, where the line can be one of a body as it stands. Less of it is
 * one once a rule takes what is before that, as a body may begin right after a marker.
 *
 * It may be more than `BODY` takes, as every sign that may stand after a body is passed over here
 * in any order, and never less.
 */
export function bodyEnd(line: Uint8Array): Range | undefined {
    const end = back(line, isSpace, line.length);
    let last = back(line, isAfterBody, end);
    let start = back(line, isOfBody, last);
    // A break a string writes as `\\n` or `\\r` ends in a letter that a body has too.
    while (line[start - 1] === BACKSLASH && last - start === 1 && isBreakLetter(line[start])) {
        last = back(line, isAfterBody, start);
        start = back(line, isOfBody, last);
    }
    if (start === last) {
        return undefined;
    }
    return [isQuote(line[start - 1]) ? start - 1 : start, end];
}

/** Whether `line` ends within a private key that begins in it, which the lines after it are of. */
export function keepsKey(line: Uint8Array): boolean {
    return keysIn(line).open !== undefined;
}

/** How many words `line` has. */
export function wordCount(line: Uint8Array): number {
    return wordsOf(line).length;
}

/** Where `words` end that are at `at`, or `at` where they are not. */
function past(text: Uint8Array, words: string, at: number): number {
    return has(text, words, at) ? at + words.length : at;
}

/**
 * The key that is open after `text`, the end of a line that is too long to be read, where `open`
 * was before it.
 *
 * All that can be asked of such a line is whether a key began in it last or ended in it last.
 * Asking again of what is kept of it answers the same.
 *
 * Where the line is `cut`, it began before `text`, and an edge at its first byte is passed over: a
 * body begins a word, and the start of `text` would begin one that the line does not. An edge there
 * was found whole when more of the line was held, as no edge is longer than what is kept of it.
 */
export function passed(
    text: Uint8Array,
    cut: boolean | undefined,
    open: Open | undefined,
): Open | undefined {
    const last = edgesOf(text).findLast((edge) => !cut || edge.start > 0);
    if (last === undefined) {
        return open;
    }
    return last.begins ? { before: undefined } : undefined;
}

/** What a line is to the key that was open when it began. */
export type Line =
    /** Within the key, which is open after it. */
    | { readonly is: 'within'; readonly open: Open }
    /** The last of it, which ends here. */
    | { readonly is: 'last'; readonly end: number }
    /** Not of it: the key was cut short. */
    | { readonly is: 'outside' };

/** What `line` is to the key that is `open`. */
export function lineOf(line: Uint8Array, open: Open): Line {
    const last = edgesOf(line).find((edge) => !edge.begins);
    if (last) {
        return { is: 'last', end: last.end };
    }
    const words = wordsOf(line);
    const known = open.before ?? before(line, words);
    const usual = known ?? 0;
    // An encrypted key has an empty line in it, which a log writes as the words before every line
    // and nothing after them.
    const empty = words.length === 0 || (words.length === usual && usual > 1);
    const isBody =
        (words.length === 1 || words.length === usual + 1) && body.test(lastOf(line, words));
    return empty || isBody || header.test(line)
        ? { is: 'within', open: { before: known } }
        : { is: 'outside' };
}

/**
 * How many words a log puts before `line`, where the line is one that can only be of a key.
 */
function before(line: Uint8Array, words: readonly Range[]): number | undefined {
    const found = header.search(line);
    if (found) {
        return wordsOf(line.subarray(0, found.start)).length;
    }
    const last = lastOf(line, words);
    return last.length >= FULL && body.test(last) ? words.length - 1 : undefined;
}

/** The last of the `words` of `line`, or nothing where it has none. */
function lastOf(line: Uint8Array, words: readonly Range[]): Uint8Array {
    const last = words.at(-1);
    return last ? line.subarray(...last) : new Uint8Array();
}

function wordsOf(line: Uint8Array): Range[] {
    const words: Range[] = [];
    let start = run(line, isSpace, 0);
    while (start < line.length) {
        const end = run(line, isWord, start);
        words.push([start, end]);
        start = run(line, isSpace, end);
    }
    return words;
}
