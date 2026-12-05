// A private key written over several lines.
//
// It is the one credential a pattern over a line cannot hold, and the one that must not be left
// half removed. What is remembered from one line to the next is a single number, so a stream
// forgets each line of a key as it goes, however long the key is and whether or not its end ever
// comes.

import { anyOf, has, noneOf } from './bytes.ts';
import { Pattern } from './pattern.ts';
import { type Range, run } from './scan.ts';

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
export const LONGEST_EDGE: number = '-----BEGIN PRIVATE KEY'.length + 2 * 17;

/**
 * How far a key goes on in a line that it does not end in, as in a JSON string with its breaks
 * written `\n`: as long as it reads as a key.
 */
export const WITHIN: string = String.raw`^(?:\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,}|(?:Proc-Type|DEK-Info|Version|Comment): [^\\]*)*[ \t]*`;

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

const isSpace = anyOf(' \t');
const isWord = noneOf(' \t');

/**
 * A private key that has begun and not ended: how many words stand before each of its lines.
 * Nothing where it began in a line that was not read, until a line of it tells.
 */
export interface Open {
    readonly before: number | undefined;
}

/** Where a key begins or ends, with the dashes after it. */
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
    // Up to the last end, a key is what is between a beginning and the end after it.
    const ends = edges.findLastIndex((edge) => !edge.begins) + 1;
    for (const edge of edges.slice(0, ends)) {
        if (edge.begins) {
            began ??= edge;
        } else if (began) {
            found.push([began.start, edge.end]);
            began = undefined;
        }
    }
    // After it, each beginning is a key that goes on as long as its lines read as one.
    for (const [at, edge] of edges.entries()) {
        if (at >= ends) {
            const rest = line.subarray(edge.end, edges[at + 1]?.start);
            const end = edge.end + within.reach(rest);
            open =
                end === line.length
                    ? { before: wordsOf(line.subarray(0, edge.start)).length }
                    : undefined;
            found.push([edge.start, end]);
        }
    }
    return { found, open };
}

/** Where keys begin and end in `text`. */
function edgesOf(text: Uint8Array): Edge[] {
    const edges: Edge[] = [];
    let found = edge.search(text);
    while (found) {
        const end = past(text, '-----', past(text, ' BLOCK', found.end));
        edges.push({ start: found.start, end, begins: has(text, '-----B', found.start) });
        found = edge.search(text, found.end);
    }
    return edges;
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
 */
export function passed(text: Uint8Array, open: Open | undefined): Open | undefined {
    const last = edgesOf(text).at(-1);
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
