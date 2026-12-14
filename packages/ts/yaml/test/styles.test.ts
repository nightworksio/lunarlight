import { describe, expect, test } from 'vitest';

import { put, set } from '../src/index.ts';
import { outcome } from './outcome.ts';

describe('a block scalar', () => {
    test('is refused where it starts for anything after its header but a comment', () => {
        expect(outcome('|x')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('a: |x\n  b\n')).toEqual({ error: 'syntax', at: 3 });
        expect(outcome('a: | # c\n  b\n')).toEqual([{ a: 'b\n' }]);
    });

    test('ends at a document marker only where it is not indented', () => {
        expect(outcome('a: |\n  ---\n  b\n')).toEqual([{ a: '---\nb\n' }]);
        expect(outcome('--- |\nfoo\n--- b')).toEqual(['foo\n', 'b']);
    });

    test('is indented by its indicator past the block it is in, or from the left at the top', () => {
        expect(outcome('|2\n  a\n')).toEqual(['a\n']);
        expect(outcome('a: |1\n  b\n')).toEqual([{ a: ' b\n' }]);
        expect(outcome('a:\n  b: |1\n   c\n')).toEqual([{ a: { b: 'c\n' } }]);
    });

    test('with no content line is empty, but for the lines a kept one keeps', () => {
        expect(outcome('a: |')).toEqual([{ a: '' }]);
        expect(outcome('a: |\n\n\n')).toEqual([{ a: '' }]);
        expect(outcome('a: |-\n\n')).toEqual([{ a: '' }]);
        expect(outcome('a: |+')).toEqual([{ a: '' }]);
        expect(outcome('a: |+\n')).toEqual([{ a: '' }]);
        expect(outcome('a: |+\n\n  ')).toEqual([{ a: '\n' }]);
        expect(outcome('a: |+\n\n\n  ')).toEqual([{ a: '\n\n' }]);
    });

    test('reads `\\r\\n` as one line end', () => {
        expect(outcome('a: |+\r\n  b\r\n\r\n')).toEqual([{ a: 'b\n\n' }]);
    });

    test('folds its lines, but around one that starts with white space', () => {
        expect(outcome('>\n a\n b\n')).toEqual(['a b\n']);
        expect(outcome('a: >\n  x\n\n   y\n  z\n')).toEqual([{ a: 'x\n\n y\nz\n' }]);
    });

    test('ends its content line at a byte order mark, which is refused inside a document', () => {
        expect(outcome('|\n a\uFEFF')).toEqual({ error: 'syntax', at: 4 });
    });
});

describe('a quoted scalar', () => {
    test('holds a document marker that does not start a line', () => {
        expect(outcome('"a --- b"')).toEqual(['a --- b']);
        expect(outcome("'a --- b'")).toEqual(['a --- b']);
    });

    test('that the text ends inside is refused where it starts', () => {
        expect(outcome('"abc')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome("'abc")).toEqual({ error: 'syntax', at: 0 });
    });

    test('ends a flow collection or an entry of it', () => {
        expect(outcome('["a"]')).toEqual([['a']]);
        expect(outcome('["a" ]')).toEqual([['a']]);
        expect(outcome('{"a" }')).toEqual([{ a: null }]);
        expect(outcome('["a", "b"]')).toEqual([['a', 'b']]);
    });

    test('in a flow is refused where anything but its end follows it on its line', () => {
        // Refused at once, before the key the scalar after it is found to be.
        expect(outcome('["a" b\n c: d]')).toEqual({ error: 'syntax', at: 5 });
        expect(outcome("[x, 'a'b\n c: d]")).toEqual({ error: 'syntax', at: 7 });
    });

    test('is refused where anything else follows it on its line', () => {
        // Refused at once, before the scalar after it is read, that the text ends inside.
        expect(outcome('["a" b "c]')).toEqual({ error: 'syntax', at: 5 });
        // Refused at once, before a comment cuts the plain scalar after it off.
        expect(outcome('"a" b #c\n  d')).toEqual({ error: 'syntax', at: 4 });
        expect(outcome("'a' b #c\n  d")).toEqual({ error: 'syntax', at: 4 });
    });

    test('is a key of a block mapping only on one line, and of a flow mapping on several', () => {
        expect(outcome('"a": b')).toEqual([{ a: 'b' }]);
        expect(outcome('{"a\n b": c}')).toEqual([{ 'a b': 'c' }]);
        expect(outcome('"a\n b": c')).toEqual({ error: 'syntax', at: 6 });
        // Refused at the `:`, before a tab and a block sequence after it are.
        expect(outcome('"a\n b":\t- c')).toEqual({ error: 'syntax', at: 6 });
    });

    test('escapes a code point up to the last, but no surrogate', () => {
        expect(outcome('"\\U0010FFFF"')).toEqual(['\u{10FFFF}']);
        expect(outcome('"\\U00110000"')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('"\\uD7FF"')).toEqual(['\uD7FF']);
        expect(outcome('"\\uD800"')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('"\\uDFFF"')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('"\\uE000"')).toEqual(['\uE000']);
    });
});

describe('a plain scalar', () => {
    test('that a comment cuts off after white space is refused where a line goes on with it', () => {
        expect(outcome('a #c\n b')).toEqual({ error: 'syntax', at: 2 });
        expect(outcome('k: a #c\n  b')).toEqual({ error: 'syntax', at: 5 });
        expect(outcome('k: a #c\nb: 1')).toEqual([{ k: 'a', b: 1n }]);
    });

    test('is cut off by a comment on a line of its own, or in a flow, by nothing', () => {
        // Not where the comment is: the line after it is no scalar's.
        expect(outcome('a\n#c\n b')).toEqual({ error: 'syntax', at: 6 });
        expect(outcome('[a #c\n , b]')).toEqual([['a', 'b']]);
    });

    test('in a flow starts with `-` only where no flow indicator follows', () => {
        expect(outcome('[-,]')).toEqual({ error: 'syntax', at: 1 });
        expect(outcome('[a -]')).toEqual([['a -']]);
        expect(outcome('-,')).toEqual(['-,']);
    });

    test('goes on past a line of tabs, but not past a tab before its text', () => {
        expect(outcome('key: a\n\t\n  b')).toEqual([{ key: 'a\nb' }]);
        expect(outcome('key: a\n\tb')).toEqual({ error: 'syntax', at: 5 });
    });

    test('ends before the white space after it, which an edit keeps', () => {
        // A key is put after the scalar's line, not after the blanks on the line after it.
        expect(put('k: v\n  ', ['b'], 'x')).toBe('k: v\nb: x\n  ');
        expect(set('k: v  ', ['k'], 'w')).toBe('k: w  ');
        expect(set('{k: v  }', ['k'], 'w')).toBe('{k: w  }');
    });
});
