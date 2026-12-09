import { joined as glued, textOf } from '@nightworksio/lunarlight-bytes';

import type { Redactor, Report, Stream } from '../src/index.ts';

/**
 * `thorough`, or `quick` where every mutant runs the tests: a test that asks the same of much text
 * asks it of less there.
 */
export function quick<T>(thorough: T, quick: T): T {
    return process.env['LUNARLIGHT_QUICK'] === undefined ? thorough : quick;
}

/**
 * `text` without its seams.
 *
 * A test needs text with the shape of a credential, and a scanner that never runs the test reads one
 * as real. So it is written with a `<>` in it, as in the vectors, and put together here.
 */
export function joined(text: string): string {
    return text.replaceAll('<>', '');
}

export const known = (...values: readonly string[]): { value: string }[] =>
    values.map((value) => ({ value }));

export const utf8 = (text: string): Uint8Array => new TextEncoder().encode(text);

/** The text that `parts` are together. A stream writes UTF-8, so anything else fails the test. */
export function together(parts: readonly Uint8Array[]): string {
    const text = textOf(glued(parts));
    if (text === undefined) {
        throw new Error('the parts are no UTF-8');
    }
    return text;
}

/** `bytes` in pieces of `size`. */
export function chunks(bytes: Uint8Array, size: number): Uint8Array[] {
    return Array.from({ length: Math.ceil(bytes.length / size) }, (_, at) =>
        bytes.subarray(at * size, (at + 1) * size),
    );
}

type Answer = readonly [string, Record<string, number>];

/** What `stream` answers for `pieces`. */
export function streamed(stream: Stream, pieces: readonly Uint8Array[]): Answer {
    const out = pieces.map((piece) => stream.push(piece));
    return [together([...out, stream.finish()]), Object.fromEntries(stream.report)];
}

/** What `redactor` answers for `text` at once. */
export function whole(redactor: Redactor, text: string): Answer {
    const report: Report = new Map();
    return [redactor.text(text, report), Object.fromEntries(report)];
}
