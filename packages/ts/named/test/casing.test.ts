import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { between, CASINGS, cased, words } from '../src/index.ts';

test("the casings are the Rust crate's", () => {
    expect(tables('named')['CASINGS']).toEqual(CASINGS);
});

test("what stands between two words is the casing's, and `_` between two digits", () => {
    expect(between('snake', 'a', 'b')).toBe('_');
    expect(between('screaming_snake', 'A', 'B')).toBe('_');
    expect(between('kebab', 'a', 'b')).toBe('-');
    for (const casing of ['camel', 'pascal'] as const) {
        expect(between(casing, 'user', 'Id')).toBe('');
        // Only a digit at each side is kept apart: the last of the one, the first of the other.
        expect(between(casing, 'v1', '2')).toBe('_');
        expect(between(casing, 'v1', 'a2')).toBe('');
        expect(between(casing, '1v', '2')).toBe('');
        expect(between(casing, 'v', '2')).toBe('');
        expect(between(casing, 'v1', 'x')).toBe('');
    }
});

test('a word runs over every ASCII letter and digit, to the last of each', () => {
    expect(words('a9Zz09')).toEqual(['a9', 'Zz09']);
    expect(words('AZb')).toEqual(['A', 'Zb']);
    expect(words('a@')).toEqual(['a']);
    expect(words('')).toEqual([]);
});

test('half of a character parts words as any character beyond ASCII does', () => {
    expect(words('a\ud800b')).toEqual(['a', 'b']);
    expect(cased('a\ud800b', 'snake')).toBe('a_b');
});

test('each casing joins the words its way', () => {
    const written = Object.fromEntries(
        CASINGS.map((casing) => [casing, cased('HTTPServer v1.2', casing)]),
    );
    expect(written).toEqual({
        camel: 'httpServerV1_2',
        kebab: 'http-server-v1-2',
        pascal: 'HttpServerV1_2',
        screaming_snake: 'HTTP_SERVER_V1_2',
        snake: 'http_server_v1_2',
    });
    expect(cased('', 'pascal')).toBe('');
});

test('a word starts where the case of a letter says so, and a digit carries on its word', () => {
    expect(words('XMLHttpRequest')).toEqual(['XML', 'Http', 'Request']);
    expect(words('userId')).toEqual(['user', 'Id']);
    expect(words('Int32Array')).toEqual(['Int32', 'Array']);
    expect(words('HTTP2')).toEqual(['HTTP2']);
    expect(words('2fa 2FA')).toEqual(['2fa', '2FA']);
    expect(words('OAuth')).toEqual(['O', 'Auth']);
    expect(words('-a--b-')).toEqual(['a', 'b']);
});

test('an underscore parts two words in camel and Pascal case where a digit meets a digit alone', () => {
    expect(cased('a1 b', 'camel')).toBe('a1B');
    expect(cased('a 1', 'pascal')).toBe('A1');
    expect(cased('a1 2', 'camel')).toBe('a1_2');
    expect(cased('x y', 'pascal')).toBe('XY');
    expect(cased('user 2fa', 'camel')).toBe('user2fa');
});
