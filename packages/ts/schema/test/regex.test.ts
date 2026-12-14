import { expect, test } from 'vitest';

import { Class } from '../src/class.ts';
import { MOST_GROUPS } from '../src/pattern.ts';
import { Regex } from '../src/regex.ts';

const LAST = 0x10_ffff;

function regex(pattern: string): Regex {
    const compiled = Regex.compile(pattern, 2_000);
    if (typeof compiled === 'string') {
        throw new Error(`${pattern}: ${compiled}`);
    }
    return compiled;
}

function found(pattern: string, text: string): boolean {
    return regex(pattern).search(text);
}

test('a pattern is searched for anywhere unless it is anchored', () => {
    expect(found('b', 'abc')).toBe(true);
    expect(found('d', 'abc')).toBe(false);
    expect(found('', '')).toBe(true);
    expect(found('', 'abc')).toBe(true);
    expect(found('^a', 'abc')).toBe(true);
    expect(found('^b', 'abc')).toBe(false);
    expect(found('c$', 'abc')).toBe(true);
    expect(found('b$', 'abc')).toBe(false);
    expect(found('^abc$', 'abc')).toBe(true);
    expect(found('^abc$', 'abcd')).toBe(false);
    expect(found('^$', '')).toBe(true);
});

test('counts, alternatives and groups match as ECMA-262 matches them', () => {
    for (const [pattern, yes, no] of [
        ['^a*$', 'aaa', 'aab'],
        ['^a+$', 'a', ''],
        ['^ab?c$', 'ac', 'abbc'],
        ['^a{2}$', 'aa', 'aaa'],
        ['^a{2,}$', 'aaaa', 'a'],
        ['^a{1,2}$', 'aa', 'aaa'],
        ['^(ab)+$', 'abab', 'aba'],
        ['^(?:a|bc)$', 'bc', 'b'],
        ['^(?<word>x)y$', 'xy', 'x'],
        ['^cat|dog$', 'doggo dog', 'hotdogs'],
        ['^a*?b+?$', 'aab', 'aa'],
        ['[0-9]{2,}', 'x12', 'x1y2'],
        ['^(a|)+$', 'aaa', 'b'],
        ['^(){3}a$', 'a', 'b'],
    ] as const) {
        expect(found(pattern, yes), `${pattern} ${yes}`).toBe(true);
        expect(found(pattern, no), `${pattern} ${no}`).toBe(false);
    }
});

test('a character is a code point', () => {
    expect(found('^🐲*$', '🐲🐲')).toBe(true);
    expect(found('^.$', '🐲')).toBe(true);
    expect(found('^..$', '🐲')).toBe(false);
    expect(found('^\\u{1F432}$', '🐲')).toBe(true);
    expect(found('^\\uD83D\\uDC32$', '🐲')).toBe(true);
    expect(found('^[\\uD83D\\uDC32]$', '🐲')).toBe(true);
    expect(found('^\\uD83D\\u0041$', '\u{d83d}A')).toBe(true);
    expect(Regex.compile('^\\uD83D\\uZ$', 2_000)).toBe('pattern');
});

test('the classes are ASCII but white space', () => {
    expect(found('^\\d+$', '0123456789')).toBe(true);
    expect(found('^\\d$', '٠')).toBe(false);
    expect(found('^\\D$', '٠')).toBe(true);
    expect(found('^\\w+$', 'aZ_09')).toBe(true);
    expect(found('^\\w$', 'é')).toBe(false);
    expect(found('^\\W$', 'é')).toBe(true);
    for (const space of [
        '\t',
        '\n',
        '\v',
        '\f',
        '\r',
        ' ',
        ' ',
        ' ',
        ' ',
        ' ',
        ' ',
        ' ',
        ' ',
        ' ',
        '　',
        '﻿',
    ]) {
        expect(found('^\\s$', space), JSON.stringify(space)).toBe(true);
        expect(found('^\\S$', space), JSON.stringify(space)).toBe(false);
    }
    expect(found('^\\s$', '​')).toBe(false);
    expect(found('^.$', 'a')).toBe(true);
    for (const end of ['\n', '\r', ' ', ' ']) {
        expect(found('^.$', end), JSON.stringify(end)).toBe(false);
    }
});

test('a class holds its characters, ranges and sets', () => {
    expect(found('^[abc]$', 'b')).toBe(true);
    expect(found('^[abc]$', 'd')).toBe(false);
    expect(found('^[^abc]$', 'd')).toBe(true);
    expect(found('^[^abc]$', 'a')).toBe(false);
    expect(found('^[a-z]+$', 'hello')).toBe(true);
    expect(found('^[a-]$', '-')).toBe(true);
    expect(found('^[-a]$', '-')).toBe(true);
    expect(found('^[a-c-e]$', '-')).toBe(true);
    expect(found('^[a-c-e]$', 'd')).toBe(false);
    expect(found('^[\\d.]+$', '1.5')).toBe(true);
    expect(found('^[\\D]$', 'x')).toBe(true);
    expect(found('^[\\b]$', '\b')).toBe(true);
    expect(found('^[\\-]$', '-')).toBe(true);
    expect(found('^[]$', 'a')).toBe(false);
    expect(found('^[^]$', 'a')).toBe(true);
    expect(found('^[\\]]$', ']')).toBe(true);
});

test('a word boundary is between a word character and another', () => {
    expect(found('\\bfoo\\b', 'a foo b')).toBe(true);
    expect(found('\\bfoo\\b', 'afoob')).toBe(false);
    expect(found('\\Boo\\B', 'afoob')).toBe(true);
    expect(found('^\\b$', '')).toBe(false);
    expect(found('\\b', 'a')).toBe(true);
});

test('escapes name the characters they say', () => {
    expect(found('^\\t\\n\\r\\f\\v$', '\t\n\r\f\v')).toBe(true);
    expect(found('^\\cJ$', '\n')).toBe(true);
    expect(found('^\\ca$', '\u0001')).toBe(true);
    expect(found('^\\0$', '\0')).toBe(true);
    expect(found('^\\x41$', 'A')).toBe(true);
    expect(found('^\\u0041$', 'A')).toBe(true);
    expect(found('^\\^\\$\\\\\\.\\*\\+\\?\\(\\)\\[\\]\\{\\}\\|\\/$', '^$\\.*+?()[]{}|/')).toBe(
        true,
    );
});

test('what is not taken is refused', () => {
    for (const pattern of [
        '(?=a)',
        '(?!a)',
        '(?<=a)',
        '(?<!a)',
        '(a)\\1',
        '\\k<name>',
        '\\p{Letter}',
        '\\P{L}',
        '[\\p{L}]',
        'a{',
        'a{1',
        'a{1,',
        'a{2,1}',
        'a{1a}',
        '{',
        '}',
        ']',
        '*',
        'a**',
        '+a',
        '?',
        '(',
        ')',
        'a)',
        '[a',
        '[z-a]',
        '[\\d-z]',
        '[a-\\d]',
        '\\a',
        '\\-',
        '\\c1',
        '\\c',
        '\\x4',
        '\\u004',
        '\\u{110000}',
        '\\u{}',
        '\\u{41',
        '\\01',
        '[\\01]',
        '[\\B]',
        '^*',
        '$+',
        '\\b?',
        '\\B{1}',
        '(?i:a)',
        '(?<1a>x)',
        '(?<a x)',
        '(?<>x)',
        '\\',
        '[\\',
        '[a-',
        '\\🐲',
    ]) {
        expect(Regex.compile(pattern, 2_000), pattern).toBe('pattern');
    }
});

test('groups nest no deeper than the bound', () => {
    const deep = (depth: number): string => `${'('.repeat(depth)}a${')'.repeat(depth)}`;
    expect(Regex.compile(deep(MOST_GROUPS), 2_000)).toBeInstanceOf(Regex);
    expect(Regex.compile(deep(MOST_GROUPS + 1), 2_000)).toBe('pattern');
});

test('a pattern compiles to no more instructions than the limit', () => {
    expect(regex('a').size()).toBe(2);
    expect(regex('ab').size()).toBe(3);
    expect(regex('a|b').size()).toBe(5);
    expect(regex('a*').size()).toBe(4);
    expect(regex('a{3}').size()).toBe(4);
    expect(regex('a{1,3}').size()).toBe(6);
    expect(regex('^').size()).toBe(2);
    // A class costs a search one for each of its ranges.
    expect(regex('a').cost()).toBe(2);
    expect(regex('[ace]').cost()).toBe(4);
    expect(regex('[a-c]').cost()).toBe(2);
    expect(regex('\\w').cost()).toBe(5);
    expect(regex('[ace]{2}').cost()).toBe(7);
    expect(Regex.compile('a{9}', 10)).toBeInstanceOf(Regex);
    expect(Regex.compile('a{10}', 10)).toBe('too_large');
    expect(Regex.compile('a{1000000000}', 2_000)).toBe('too_large');
    expect(Regex.compile('a{99999999999}', 2_000)).toBe('too_large');
    expect(Regex.compile('(){1000000000}', 2_000)).toBe('too_large');
    expect(Regex.compile('(){0,1000000000}', 2_000)).toBe('too_large');
    expect(Regex.compile('a', 1)).toBe('too_large');
});

test('a long text against a pattern that backtracks is searched in linear time', () => {
    const text = 'a'.repeat(10_000);
    expect(found('^(a+)+$', `${text}b`)).toBe(false);
    expect(found('^(a|a)*$', text)).toBe(true);
});

test('a class is merged and complemented over every code point', () => {
    const merged = Class.of([
        [5, 9],
        [1, 3],
        [4, 4],
        [20, 30],
        [25, 26],
    ]);
    expect(merged.ranges).toEqual([
        [1, 9],
        [20, 30],
    ]);
    expect(merged.complement().ranges).toEqual([
        [0, 0],
        [10, 19],
        [31, LAST],
    ]);
    expect(Class.of([[0, LAST]]).complement().ranges).toEqual([]);
    expect(Class.of([]).complement().ranges).toEqual([[0, LAST]]);
    expect(Class.of([[0, 5]]).complement().ranges).toEqual([[6, LAST]]);
    expect(
        Class.of([
            [2, 4],
            [2, 3],
        ]).ranges,
    ).toEqual([[2, 4]]);
    expect(Class.escaped('x')).toBeUndefined();
    expect(Class.one(7).holds(7)).toBe(true);
});

test('a word character is an ASCII letter, digit or underscore, each to its last', () => {
    for (const one of ['0', '9', 'A', 'Z', 'a', 'z', '_']) {
        expect(found('^\\b', one), one).toBe(true);
    }
    for (const one of ['/', ':', '@', '[', '`', '{']) {
        expect(found('^\\b', one), one).toBe(false);
    }
});

test('a pattern is refused where it uses what the reader does not take, and only then', () => {
    for (const taken of [
        '(?<_a>x)',
        '(?<$a>x)',
        '[a-a]',
        '\\u{10FFFF}',
        '(a)'.repeat(MOST_GROUPS + 1),
    ]) {
        expect(Regex.compile(taken, 2_000), taken).toBeInstanceOf(Regex);
    }
    for (const untaken of [
        '^*',
        '$+',
        '\\b?',
        '^{1}',
        '(?<=a)',
        '(?<!a)',
        'a{2,x}',
        '\\1',
        '\\k<a>',
        '\\p{L}',
        '[\\B]',
        '[\\1]',
        '[\\p{L}]',
        '\\u{110000}',
    ]) {
        expect(Regex.compile(untaken, 2_000), untaken).toBe('pattern');
    }
});

test('two escapes are one character where they are a pair of surrogates, and only then', () => {
    expect(found('^\\ud800\\udc00$', '\u{10000}')).toBe(true);
    expect(found('^\\udbff\\udfff$', '\u{10ffff}')).toBe(true);
    for (const [pattern, text] of [
        ['^\\udc00\\udc00$', '\udc00\udc00'],
        ['^\\ud800\\ue000$', '\ud800'],
        ['^\\u0041\\udc00$', 'A\udc00'],
        ['^\\ud800xudc00$', '\ud800xudc00'],
        ['^\\ud800\\xdc00$', '\ud800Ü00'],
    ] as const) {
        expect(found(pattern, text), pattern).toBe(true);
    }
});

test('a pattern is held to its instructions and to the repetitions it writes', () => {
    expect(Regex.compile('(){5}', 5)).toBeInstanceOf(Regex);
    expect(Regex.compile('(){6}', 5)).toBe('too_large');
    expect(Regex.compile('(){4}a{0,2}', 5)).toBe('too_large');
});
