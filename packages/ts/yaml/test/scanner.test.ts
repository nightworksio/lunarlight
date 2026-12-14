// How the scanner cuts a text into tokens, where a vector holds no text that turns on it. Each answer
// here is the Rust crate's.

import { describe, expect, test } from 'vitest';

import { outcome } from './outcome.ts';

describe('a byte order mark', () => {
    test('closes every block where it starts a line', () => {
        expect(outcome('-\r\ufeff')).toEqual([[null]]);
    });

    test('is refused inside a flow collection, or inside a line', () => {
        expect(outcome('{,\n\ufeff')).toEqual({ error: 'syntax', at: 3 });
        expect(outcome('--- {"": a, ? \ufeff}')).toEqual({ error: 'syntax', at: 14 });
    });
});

describe('a key the scanner holds', () => {
    test('is one only while it is at most 1024 characters behind', () => {
        expect(outcome(`${'a'.repeat(1024)}: b`)).toEqual([{ ['a'.repeat(1024)]: 'b' }]);
        expect(outcome(`${'a'.repeat(1025)}: b`)).toEqual({ error: 'syntax', at: 1025 });
    });

    test('holds back only the token it is, and is let go of where its line ends', () => {
        expect(outcome('*a\n{%')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('{\n]?')).toEqual({ error: 'syntax', at: 2 });
    });

    test('is let go of at a `?`, a directive or a document marker in a flow collection', () => {
        expect(outcome('--- [&x ? @')).toEqual({ error: 'syntax', at: 8 });
        expect(outcome('--- ["a"\n%YAML 1.2\n@')).toEqual({ error: 'syntax', at: 9 });
        expect(outcome('--- [a\n---\n@')).toEqual({ error: 'syntax', at: 7 });
    });

    test('must be one where it starts a line at the indentation of a block, even in a flow', () => {
        expect(outcome('a: 1\n[x,\n"b"]')).toEqual({ error: 'syntax', at: 13 });
        expect(outcome('a: 1\n[x,\n"b", c]')).toEqual({ error: 'syntax', at: 16 });
    });
});

describe('a key in a flow collection', () => {
    test('starts nowhere right after a `:`', () => {
        expect(outcome('{: a:')).toEqual({ error: 'syntax', at: 4 });
    });

    test('starts a line only where the last token before it lets one start', () => {
        expect(outcome('{:\na:')).toEqual({ error: 'syntax', at: 4 });
        expect(outcome('["a"\n b: c]')).toEqual({ error: 'syntax', at: 7 });
        expect(outcome('[a #\nb: c]')).toEqual({ error: 'syntax', at: 6 });
    });

    test('may be on a line before its `:` in a sequence a `?` started a mapping in', () => {
        expect(outcome('[? x, [? a], b\n: c]')).toEqual([[{ x: null }, [{ a: null }], { b: 'c' }]]);
    });

    test('that a `?` starts may be apart from it by tabs, as any flow token may', () => {
        expect(outcome('[?\t')).toEqual({ error: 'syntax', at: 3 });
    });
});

describe('a flow collection', () => {
    test('is refused where it nests past 255 deep, which is found before its depth is', () => {
        expect(outcome('['.repeat(256))).toEqual({ error: 'syntax', at: 255 });
    });

    test('is refused where a comment follows its bracket with no space between', () => {
        expect(outcome('{#')).toEqual({ error: 'syntax', at: 1 });
    });

    test('is indented past the block it is in, on each of its lines', () => {
        expect(outcome('-\n{\n?')).toEqual({ error: 'syntax', at: 4 });
    });
});

describe('a quoted scalar', () => {
    test('is followed by a `,` on its line only in a flow collection', () => {
        expect(outcome('[]"",')).toEqual({ error: 'syntax', at: 4 });
    });
});

describe('a key a `?` starts in a block', () => {
    test('refuses a tab on the line after a comment that follows the `?`', () => {
        expect(outcome('? #\n\ta')).toEqual({ error: 'syntax', at: 4 });
    });
});

describe('a block mapping', () => {
    test('is refused at a key indented less than the last but more than the mapping outside', () => {
        expect(outcome('a:\n  b:\n    "c": d\n   "e": f')).toEqual({ error: 'syntax', at: 22 });
    });
});
