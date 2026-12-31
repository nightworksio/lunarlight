// A text of several lines written in three quotes, as the Rust crate's own tests of it write it.
import { describe, expect, test } from 'vitest';

import { Value as TomlValue } from '../src/index.ts';

const basic = (text: string): string => TomlValue.text(text).written('multi_basic');
const literal = (text: string): string => TomlValue.text(text).written('multi_literal');

describe('a text of several lines', () => {
    test('keeps its three quotes', () => {
        expect(basic('a\nb')).toBe('"""\na\nb"""');
        expect(literal('a\nb')).toBe("'''\na\nb'''");
        // A line feed first is kept: the one after the quotes is not read.
        expect(basic('\na')).toBe('"""\n\na"""');
    });

    test('escapes a quote only where it would close the string', () => {
        expect(basic('"a"\n""""')).toBe('"""\n"a"\n""\\"\\""""');
        expect(basic('"a"b"\nx')).toBe('"""\n"a"b"\nx"""');
        expect(basic('""""""\nx')).toBe('"""\n""\\"""\\"\nx"""');
        expect(basic('a\\\n\t\r\u0001')).toBe('"""\na\\\\\n\\t\\r\\u0001"""');
    });

    test('is in three double quotes where three single cannot hold it', () => {
        expect(literal("it'''s\nx")).toBe(`"""\nit'''s\nx"""`);
        expect(literal("x\nit'")).toBe(`"""\nx\nit'"""`);
        expect(literal('x\n\r')).toBe('"""\nx\n\\r"""');
        expect(literal('x\n\ty')).toBe("'''\nx\n\ty'''");
    });

    test('of one line is written on one, whatever held it', () => {
        expect(basic('a')).toBe('"a"');
        expect(literal('a')).toBe('"a"');
        expect(TomlValue.list([TomlValue.text('x\ny')]).written('multi_basic')).toBe('["x\\ny"]');
    });
});
