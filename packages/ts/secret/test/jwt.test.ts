// The withholder's JWTs are the Rust crate's rule's: the same tokens, read by the crate's own
// pattern, in every text of the vectors of the withholder and of the redactor, which takes the rule
// as its shape, and in every near miss of a token made of the crate's pieces.
import { expect, test } from 'vitest';

import { tables, vectorsOf } from '../../tools/files.ts';
import { JWT } from '../src/index.ts';
import { withoutJwts } from '../src/jwt.ts';
import { quick } from '../../tools/quick.ts';

const MARKER = '[T]';

/** Every string in `value`. */
function strings(value: unknown): string[] {
    if (typeof value === 'string') {
        return [value];
    }
    if (typeof value === 'object' && value !== null) {
        return Object.values(value).flatMap(strings);
    }
    return [];
}

/** `text` with each token the crate's `rule` finds as the marker, and how many there were. */
function marked(rule: string, text: string): [string, number] {
    let shown = '';
    let at = 0;
    let tokens = 0;
    for (const found of text.matchAll(new RegExp(rule, 'dg'))) {
        const [start, end] = found.indices?.[1] ?? [at, at];
        shown += text.slice(at, start) + MARKER;
        at = end;
        tokens++;
    }
    return [shown + text.slice(at), tokens];
}

/** Every text of up to four of `pieces`. */
function nearMisses(pieces: readonly string[]): string[] {
    let texts = [''];
    let last = [''];
    for (let length = 0; length < 4; length++) {
        last = last.flatMap((text) => pieces.map((piece) => text + piece));
        texts = texts.concat(last);
    }
    return texts;
}

test('the withholder finds what the Rust crate’s pattern finds', () => {
    const rust = tables('secret');
    const rule = String(rust['JWT']);
    expect(JWT).toBe(rule);
    const corpus = ['secret', 'redact'].flatMap((component) =>
        vectorsOf(component).flatMap((vector) => strings(vector.input)),
    );
    const vectors = corpus.length;
    // Of twenty pieces, four make 160 000 near misses: too many to spread into one call.
    const texts = corpus.concat(nearMisses(rust['JWT_PIECES'] as string[]));
    let tokens = 0;
    for (const text of texts) {
        const [shown, found] = marked(rule, text);
        expect(withoutJwts(text, MARKER), text).toBe(shown);
        tokens += found;
    }
    expect(vectors).toBeGreaterThan(1_000);
    expect(tokens).toBeGreaterThan(50);
});

test('starts of token after token, finished or not, are read in time linear in the text', () => {
    const run = 'eyJ'.repeat(200_000);
    expect(withoutJwts(run, MARKER)).toBe(run);
    const unfinished = 'eyJhbGciOiIifQ..a.%0A'.repeat(50_000);
    expect(withoutJwts(unfinished, MARKER)).toBe(unfinished);
    const finished = 'eyJhbGciOiIifQ.eyJ.%0A'.repeat(50_000);
    expect(withoutJwts(finished, MARKER)).toBe(`${MARKER}%0A`.repeat(50_000));
    // Each start glued to the one before by `-` or `_` may begin a token, and the run is still read
    // once.
    const glued = '-eyJ_eyJ'.repeat(100_000);
    expect(withoutJwts(glued, MARKER)).toBe(glued);
    const named = `${'a-eyJhbGciOiIifQ'.repeat(50_000)}.eyJ`;
    expect(withoutJwts(named, MARKER)).toBe(named);
    const words = `${'a_'.repeat(200_000)}eyJhbGciOiIifQ.eyJ.`;
    expect(withoutJwts(words, MARKER)).toBe(words);
});

test('a token behind a name glued to it, or after JSON’s escape, is withheld', () => {
    const token = 'eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl';
    expect(withoutJwts(`cookie session-${token}`, MARKER)).toBe(`cookie session-${MARKER}`);
    expect(withoutJwts(`my_app-session_${token}`, MARKER)).toBe(`my_app-session_${MARKER}`);
    const escaped = (inner: string): string => `{\\u0022jwt\\u0022:\\u0022${inner}\\u0022}`;
    expect(withoutJwts(escaped(token), MARKER)).toBe(escaped(MARKER));
    for (const kept of [`a_b-c_d-${token}`, `\\u002${token}`, `x1234${token}`]) {
        expect(withoutJwts(kept, MARKER)).toBe(kept);
    }
});

test('a header of ten million characters is read without running out of stack', () => {
    const header = `eyJ${'a'.repeat(quick(10_000_000, 100_000))}`;
    expect(withoutJwts(`at ${header}.eyJhIjoxfQ.c`, MARKER)).toBe(`at ${MARKER}`);
    // Held to its length and to what is beside the run, so that a failure prints neither text.
    const kept = withoutJwts(header, MARKER);
    expect(kept).toHaveLength(header.length);
    expect(kept.replaceAll('a', '')).toBe('eyJ');
});
