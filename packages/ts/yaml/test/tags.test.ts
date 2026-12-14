import { describe, expect, test } from 'vitest';

import { Options } from '../src/index.ts';
import { outcome } from './outcome.ts';

/** Tags read as the values they are on, rather than refused. */
const TAGS = new Options({ tags: true });

describe('a directive', () => {
    test('of a version is two numbers with a dot between them', () => {
        expect(outcome('%YAML 1.2\n--- a\n')).toEqual(['a']);
        expect(outcome('%YAML 1x2\n--- a\n')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('%YAML 1 2\n--- a\n')).toEqual({ error: 'syntax', at: 0 });
    });

    test('is refused where its name starts when a byte order mark ends the name', () => {
        expect(outcome('%YAML﻿\n--- a\n')).toEqual({ error: 'syntax', at: 1 });
        expect(outcome('%FOO﻿\n--- a\n')).toEqual({ error: 'syntax', at: 1 });
    });

    test('that ends the text is refused at its end, as no document follows it', () => {
        expect(outcome('%YAML 1.2')).toEqual({ error: 'syntax', at: 9 });
        expect(outcome('%YAML 1.2\r\n--- a\r\n')).toEqual(['a']);
    });
});

describe('a tag directive', () => {
    test('gives a handle a local or a global prefix', () => {
        expect(outcome('%TAG !e! !foo-\n--- !e!bar a\n', TAGS)).toEqual(['a']);
        expect(outcome('%TAG !e! tag:x,2000:\n--- !e!bar a\n', TAGS)).toEqual(['a']);
        expect(outcome('%TAG !e! %41b\n--- !e!c a\n', TAGS)).toEqual(['a']);
    });

    test('is refused where it starts for a prefix that starts with a flow indicator', () => {
        expect(outcome('%TAG ! ,foo\n--- a\n')).toEqual({ error: 'syntax', at: 0 });
    });

    test('is refused where it starts for what follows its prefix but white space', () => {
        expect(outcome('%TAG ! tag:x{\n--- a\n')).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('%TAG ! tag:x﻿\n--- a\n')).toEqual({ error: 'syntax', at: 0 });
    });
});

describe('a tag', () => {
    test('written verbatim ends with `>`', () => {
        expect(outcome('!<tag:x> a', TAGS)).toEqual(['a']);
        expect(outcome('!<tag:x a', TAGS)).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('!<tag:x', TAGS)).toEqual({ error: 'syntax', at: 0 });
    });

    test('escapes a character as the UTF-8 of one of two bytes at most', () => {
        expect(outcome('!a%41 x', TAGS)).toEqual(['x']);
        expect(outcome('!a%c3%a9 x', TAGS)).toEqual(['x']);
        // A trailing byte cannot lead.
        expect(outcome('!a%80%80 x', TAGS)).toEqual({ error: 'syntax', at: 0 });
        expect(outcome('!a%bf%80 x', TAGS)).toEqual({ error: 'syntax', at: 0 });
        // A lead of three bytes or more says a code point the parser does not put together.
        expect(outcome('!a%e0%a0%80 x', TAGS)).toEqual({ error: 'syntax', at: 0 });
    });
});
