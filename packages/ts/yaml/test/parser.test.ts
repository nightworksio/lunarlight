// How the parser reads the scanner's tokens into nodes, where a vector holds no text that turns on
// it. Each answer here is the Rust crate's.

import { describe, expect, test } from 'vitest';

import { outcome } from './outcome.ts';

describe("a document's end", () => {
    test('is a byte order mark at the start of a line, which only marks or the end may follow', () => {
        expect(outcome('a\n\ufeff')).toEqual(['a']);
        expect(outcome('a\r\ufeff')).toEqual(['a']);
        expect(outcome('a\n\ufeff\ufeff')).toEqual(['a']);
        expect(outcome('a\n\ufeff...\n')).toEqual(['a']);
        expect(outcome('a\n\ufeff---\nb')).toEqual(['a', 'b']);
        expect(outcome('a\n\ufeffb')).toEqual({ error: 'syntax', at: 2 });
    });
});

describe('a block mapping', () => {
    test('has an empty value where another `:` follows its `:`, which is an empty key', () => {
        expect(outcome(':\n:')).toEqual({ error: 'duplicate_key', at: 2 });
    });

    test('holds an entry of a sequence not indented past its key, which ends where a key is', () => {
        expect(outcome('a:\n-\nb: c')).toEqual([{ a: [null], b: 'c' }]);
        expect(outcome('a:\n-\n: b')).toEqual([{ a: [null], '': 'b' }]);
        expect(outcome('a:\n  b:\n  -\nc: d')).toEqual([{ a: { b: [null] }, c: 'd' }]);
    });
});

describe('a key a `?` starts in a flow mapping', () => {
    test('is empty where the mapping or the entry ends at once', () => {
        expect(outcome('{? }')).toEqual([{ '': null }]);
        expect(outcome('{? ,}')).toEqual([{ '': null }]);
    });

    test('takes a `:` that follows it at once for its own, and is refused at the end past it', () => {
        expect(outcome('{? :')).toEqual({ error: 'syntax', at: 4 });
    });
});

describe('a key a `?` starts in a flow sequence', () => {
    test('passes over the `,` or the `]` that follows it at once, as it would a `:`', () => {
        expect(outcome('[? ,')).toEqual({ error: 'syntax', at: 4 });
        expect(outcome('[? ]')).toEqual({ error: 'syntax', at: 4 });
    });
});

// A `}` closes a mapping without braces in a flow sequence and the sequence with it, as the scanner
// counts brackets of either kind, so that the parser goes on in a flow collection that the scanner
// has left, and reads the tokens of a block from it.
describe('a flow collection the scanner has left by a bracket of the other kind', () => {
    test('reads no block collection where its next node is', () => {
        expect(outcome('k: {a: [x: }],\n? - a')).toEqual({ error: 'syntax', at: 17 });
        expect(outcome('k: {a: [x: }], ? a')).toEqual({ error: 'syntax', at: 15 });
        expect(outcome('k: {a: [x: }],\n: - a')).toEqual({ error: 'syntax', at: 17 });
        expect(outcome('k: [a: },\n? - a')).toEqual({ error: 'syntax', at: 12 });
        expect(outcome('k: [a: },\n? b\n: - c')).toEqual({ error: 'syntax', at: 16 });
    });

    test('refuses a `:` after a key that had neither a `?` nor a `:` of its own', () => {
        expect(outcome('k: {a: [x: }], b\n: c')).toEqual({ error: 'syntax', at: 17 });
    });
});
