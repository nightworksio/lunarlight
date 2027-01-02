import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { OPAQUE_SCHEMES, isEmail, isUrl } from '../src/address.ts';
import { CLASS_MARKS, isCssClasses } from '../src/classes.ts';
import { isColor } from '../src/color.ts';
import { style } from '../src/identifier.ts';
import {
    KINDS,
    PATTERN_KINDS,
    MOST_READ,
    STYLES,
    THRESHOLDS,
    type Thresholds,
    kind,
} from '../src/index.ts';
import { MIME_TYPES, isMime, quoted } from '../src/mime.ts';
import { MOST_UNIT_LETTERS, isNumber } from '../src/number.ts';
import { MOST_EXTENSION, PATH_MARKS, isPath } from '../src/path.ts';
import {
    ICU_CORE,
    ICU_LETTERS,
    PHP_CORE,
    PHP_LETTERS,
    PRINTF_CONVERSIONS,
    STRFTIME_CONVERSIONS,
    pattern,
    runsOf,
} from '../src/pattern.ts';
import {
    REGEX_FLAGS,
    REGEX_META,
    REGEX_SIGNALS,
    bounds,
    depth,
    isAnchor,
    isEscape,
    isQuantifier,
    isRange,
    isRegex,
    signals,
} from '../src/regex.ts';
import { written } from './answer.ts';
import { quick } from '../../tools/quick.ts';

/** What `text` is, as a vector writes it, by the thresholds a reader starts with or `thresholds`. */
function of(text: string, thresholds?: Partial<Thresholds>): string {
    return written(kind(text, thresholds));
}

/** The thresholds with each of the three set. */
function least(leastLetters: number, leastWords: number, leastLetterShare: number): Thresholds {
    return { leastLetters, leastWords, leastLetterShare };
}

/** Each of `texts` that `reader` does not answer `expected` for. */
function others(
    reader: (text: string) => boolean,
    expected: boolean,
    texts: readonly string[],
): string[] {
    return texts.filter((text) => reader(text) !== expected);
}

test("every table is the crate's", () => {
    expect({
        CLASS_MARKS,
        MOST_EXTENSION,
        ICU_CORE,
        ICU_LETTERS,
        KINDS,
        MIME_TYPES,
        OPAQUE_SCHEMES,
        PATH_MARKS,
        PATTERNS: PATTERN_KINDS,
        PHP_CORE,
        PHP_LETTERS,
        PRINTF_CONVERSIONS,
        MOST_READ,
        REGEX_FLAGS,
        REGEX_META,
        REGEX_SIGNALS,
        STRFTIME_CONVERSIONS,
        STYLES,
        THRESHOLDS: {
            least_letter_share: THRESHOLDS.leastLetterShare,
            least_letters: THRESHOLDS.leastLetters,
            least_words: THRESHOLDS.leastWords,
        },
        MOST_UNIT_LETTERS,
    }).toEqual(tables('prose'));
});

test('a colour is a hash and three, four, six or eight hex digits', () => {
    const colours = ['#fff', '#FFFA', '#ff8800', '#Ff880080', '#000', '#1234'];
    expect(others(isColor, true, colours)).toEqual([]);
    const none = ['#', '#ff', '#fffff', '#fffffff', '#fffffffff', '#ggg', 'fff', '##fff', '#fff '];
    expect(others(isColor, false, none)).toEqual([]);
});

test('the first kind that fits is the answer', () => {
    expect(of('')).toBe('blank');
    expect(of(' \t\r\n\u{a0}\u{3000}')).toBe('blank');
    expect(of('  Save  ')).toBe('prose');
    expect(of('0xFF')).toBe('number');
    expect(of('#ffffff')).toBe('color');
    expect(of('#123')).toBe('color');
    expect(of('\thttps://example.com/a\n')).toBe('url');
    expect(of('mailto:someone@example.com')).toBe('url');
    expect(of('someone@example.com')).toBe('email');
    expect(of('image/logo.png')).toBe('mime');
    expect(of('src/logo.png')).toBe('path');
    expect(of('/foo/i')).toBe('path');
    expect(of('/fo+/i')).toBe('regex');
    expect(of('100%')).toBe('number');
    expect(of('%d')).toBe('pattern:printf');
    expect(of('%d.%m.%Y')).toBe('pattern:date');
    expect(of('^.*$')).toBe('regex');
    expect(of('.*')).toBe('symbol');
    expect(of('btn-a btn-b')).toBe('css_classes');
    expect(of('btn-a')).toBe('identifier:kebab');
    expect(of('hover:underline')).toBe('css_classes');
    expect(of('auth.failed')).toBe('identifier:dotted');
    expect(of('\u{200b}')).toBe('symbol');
    expect(of('Save')).toBe('prose');
    expect(of('x')).toBe('other');
});

test('a kind is an object of its name, with a style or what a pattern writes', () => {
    expect(kind('Save changes')).toEqual({ name: 'prose' });
    expect(kind('user_id')).toEqual({ name: 'identifier', style: 'snake' });
    expect(kind('yyyy-MM-dd')).toEqual({ name: 'pattern', pattern: 'date' });
    expect(kind('Save', { leastWords: 2 })).toEqual({ name: 'other' });
    expect(kind('Save', {})).toEqual({ name: 'prose' });
});

test('a text that is no token is prose where it meets each threshold', () => {
    expect(of('ok')).toBe('prose');
    expect(of('ok', least(3, 1, 0.5))).toBe('other');
    expect(of('ok', { leastLetters: 3 })).toBe('other');
    expect(of('yes', least(3, 1, 0.5))).toBe('prose');
    expect(of('x', least(1, 1, 0.5))).toBe('prose');
    expect(of('Save', least(2, 2, 0.5))).toBe('other');
    expect(of('Save it', least(2, 2, 0.5))).toBe('prose');
    // A word holds a letter: the dash between two words is none.
    expect(of('Save \u{2014} it', least(2, 3, 0.5))).toBe('other');
    expect(of('Save \u{2014} it', least(2, 2, 0.5))).toBe('prose');
    expect(of('ab12')).toBe('prose');
    expect(of('ab123')).toBe('other');
    expect(of('abc1', least(2, 1, 0.75))).toBe('prose');
    expect(of('ab12', least(2, 1, 0.75))).toBe('other');
    // White space is left out of the share.
    expect(of('a b  c\td', least(2, 1, 1))).toBe('prose');
    expect(of('Hello!', least(2, 1, 1))).toBe('other');
    expect(of('ab123456', least(2, 1, 0))).toBe('prose');
    expect(of('ab123456', least(2, 1, -1))).toBe('prose');
    expect(of('Save', least(2, 1, Number.NaN))).toBe('other');
    expect(of('1/2', least(0, 0, 0))).toBe('prose');
    // The thresholds are asked last, so they make prose of no token.
    expect(of('#', least(0, 0, 0))).toBe('symbol');
    expect(of('12', least(0, 0, 0))).toBe('number');
    expect(of('', least(0, 0, 0))).toBe('blank');
});

test('prose is prose in any script', () => {
    for (const text of [
        'Hello, world!',
        '\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}',
        '\u{3053}\u{3093}\u{306b}\u{3061}\u{306f}\u{4e16}\u{754c}',
        '\u{4f60}\u{597d}',
        '\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}',
        'Hello \u{1f389}',
    ]) {
        expect(of(text), text).toBe('prose');
    }
    for (const text of ['\u{1f389}', '\u{1f44d}\u{1f3fd}', '\u{2014}', '\u{2713}']) {
        expect(of(text), text).toBe('symbol');
    }
});

test('only the first bytes are read', () => {
    const ones = '1'.repeat(MOST_READ);
    expect(of(`${ones}abcde`)).toBe('number');
    expect(of(`${ones.slice(4)}abcde`)).toBe('number');
    expect(of(`${ones.slice(5)}abcde`)).toBe('other');
    // A character the bound falls inside of is not read.
    expect(of(`${ones.slice(1)}\u{20ac}`)).toBe('number');
    expect(of(`${ones.slice(2)}\u{20ac}`)).toBe('number');
    expect(of(`${ones.slice(3)}\u{20ac}`)).toBe('other');
    expect(of(`${ones.slice(2)}\u{1f389}`)).toBe('number');
    expect(of(`${ones.slice(4)}\u{1f389}`)).toBe('other');
    expect(of(`${ones.slice(1)}\u{a7}`)).toBe('number');
    expect(of(`${ones.slice(2)}\u{a7}`)).toBe('other');
    // What is left is trimmed again.
    const spaces = ' '.repeat(16_380);
    expect(of(`Save${spaces}!?!?!?!?!?!?!?!?`)).toBe('prose');
    expect(of(`Save ${spaces.slice(10)}!?!?!?!?!?!?!?!?`)).toBe('other');
    expect(of('a'.repeat(65_536))).toBe('prose');
});

test('a URL has a scheme and slashes or a scheme without them', () => {
    const urls = [
        'https://example.com',
        'HTTPS://EXAMPLE.COM/',
        'a+b-c.d://x',
        'file:///etc/hosts',
        '//x',
        '//[::1]/x',
        'tel:+31201234567',
        'MAILTO:a@b.c',
        'urn:isbn:0451450523',
    ];
    expect(others(isUrl, true, urls)).toEqual([]);
    const none = [
        'example.com',
        'note:this',
        'Note: read this',
        'mailto:',
        '1http://x',
        '+http://x',
        'http://exa mple.com',
        'http://',
        '// x',
        '//',
        '//-x',
        '///x',
        'C:\\x',
        ':',
        '',
        // White space is in no URL, though the URL package takes it in a path.
        'https://example.com/a b',
        // A host that starts as one and is none.
        '//[',
        // The URL package passes over a control character before a scheme, and holds a scheme to
        // its own characters.
        '\u{1}https://x',
        'a_b://x',
    ];
    expect(others(isUrl, false, none)).toEqual([]);
});

test('an email address is a dot-atom and a domain name', () => {
    const labelDot = `${'b'.repeat(63)}.`;
    const addresses = [
        'someone@example.com',
        'first.last+tag@sub.example.co.uk',
        'a@b.c',
        "!#$%&'*+/=?^_`{|}~-@b.c",
        'a@1.b2',
        'a@b-c.d',
        `${'a'.repeat(64)}@example.com`,
        `a@${'b'.repeat(63)}.com`,
        `a@${labelDot.repeat(3)}${'b'.repeat(57)}.com`,
    ];
    expect(others(isEmail, true, addresses)).toEqual([]);
    const none = [
        'example.com',
        '@b.c',
        'a@',
        'a@b',
        'a@b.1',
        'a@.c',
        'a@b.',
        'a@b..c',
        'a@-b.c',
        'a@b-.c',
        'a@b_c.d',
        'a..b@c.d',
        '.a@c.d',
        'a.@c.d',
        'a b@c.d',
        'a@b@c.d',
        'a(b)@c.d',
        `${'a'.repeat(65)}@example.com`,
        `a@${'b'.repeat(64)}.com`,
        `a@${labelDot.repeat(3)}${'b'.repeat(58)}.com`,
    ];
    expect(others(isEmail, false, none)).toEqual([]);
});

test('a media type is a registered type, a subtype and parameters', () => {
    const types = [
        'text/plain',
        'Text/Plain',
        'application/vnd.api+json',
        'font/woff2',
        'image/*',
        '*/*',
        'text/*; q=0.5',
        'text/plain;a=b;c=d',
        'text/plain ; a=b',
        'text/plain;\ta=b',
        'text/plain; a="b c"',
        'text/plain; a=""',
        'text/plain; a="b\\"c"',
        'text/plain; a="\u{e9}\\\u{e9}"',
        `text/${'a'.repeat(127)}`,
    ];
    expect(others(isMime, true, types)).toEqual([]);
    const none = [
        'text',
        'text/',
        'text/-x',
        'text/pl ain',
        'text/plain;',
        'text/plain; a',
        'text/plain; a=',
        'text/plain; =b',
        'text/plain; "a"',
        'text/plain; a"b"',
        'text/plain; a="b',
        'text/plain; a="',
        'text/plain; a="b\\',
        'text/plain; a=b c',
        'text/plain a=b',
        'text/plain/x',
        'src/main.rs',
        'src/*',
        '*/plain',
        '/plain',
        `text/${'a'.repeat(128)}`,
    ];
    expect(others(isMime, false, none)).toEqual([]);
});

test('a path is rooted or has an extension', () => {
    const paths = [
        '/a',
        '/a/',
        '/a/b',
        '/a,b=c@d%e~f-g_h.i',
        '/\u{434}\u{43e}\u{43c}/\u{444}.txt',
        './',
        './x',
        '../',
        '../x/y',
        '~/',
        '~/x',
        '.\\x',
        '..\\x\\y',
        '~\\x',
        'C:\\',
        'C:/',
        'c:\\a\\b',
        'C:\\a/b',
        '\\\\s',
        '\\\\s\\x\\',
        'a/b.c',
        'a/b/c.d1',
        'a/.b',
        '.a/b.c',
        `a/b.${'c'.repeat(12)}`,
    ];
    expect(others(isPath, true, paths)).toEqual([]);
    const none = [
        '/',
        '//a',
        '/a//b',
        '/a b',
        '/a+b',
        '/a\\b',
        '.',
        '..',
        '~',
        './x\\y',
        './a b',
        'C:',
        'C:x',
        '1:\\x',
        'C:\\a\\\\b',
        'C:\\a b',
        '\\\\',
        '\\\\\\s',
        '\\s',
        'a',
        'a.b',
        'a/b',
        'a/b.',
        'a/b.1',
        'a/b.c-d',
        'a/b.c/',
        'a//b.c',
        'a\\b.c',
        'a/b c.d',
        'a/b\\c.d',
        'ab/c',
        `a/b.${'c'.repeat(13)}`,
        '',
    ];
    expect(others(isPath, false, none)).toEqual([]);
});

test('a number is digits with a sign and a unit', () => {
    const numbers = [
        '0',
        '007',
        '-7',
        '+3.5',
        '\u{2212}5',
        '.5',
        ',5',
        '-.5',
        '1,234.56',
        '1.234,56',
        '1.2.3',
        '50%',
        '1 %',
        '5\u{2030}',
        '1\u{b0}',
        '1 \u{b0}',
        '1\u{b0}C',
        '1kg',
        '1 kg',
        '1\u{a0}kg',
        '1\u{202f}kg',
        '1 kilo',
        '1 m/s',
        '1 kilo/hour',
        '1\u{b5}m',
        '1e10',
        '1E10',
        '-1.5e-3',
        '6.02e+23',
        '1e3 kg',
        '2e',
        '0xFF',
        '0Xff',
        '-0x1f',
        '0b1010',
        '0B1',
        '0o755',
        '0O7',
    ];
    expect(others(isNumber, true, numbers)).toEqual([]);
    const none = [
        '',
        '+',
        '-',
        '.',
        '-.',
        '..5',
        '1.',
        '1,',
        '1..2',
        '1.,2',
        '--1',
        '1  %',
        '1%%',
        '1 kilos',
        '1 m/',
        '1 /s',
        '1 m/s/s',
        '1 m/hours',
        '1\u{b0}/h',
        '1 m\u{b2}',
        '1e+',
        '1e-x',
        'e10',
        '0b2',
        '0o8',
        '0x1g',
        '0x1.5',
        '0b101 kg',
        '1/2',
        '\u{661}\u{662}',
        'a1',
    ];
    expect(others(isNumber, false, none)).toEqual([]);
});

test('a pattern is directives and nothing a person reads', () => {
    const printf = [
        '%s',
        '%%',
        '%s%',
        '%s %d',
        '%s: %s',
        '%s \u{2013} %s',
        '%1$s',
        '%1$-5d',
        '%-5.2f',
        '%05d',
        '%10.3s',
        '%*d',
        '%.*f',
        '%.f',
        '%+d',
        '% d',
        "%'d",
        '%#x',
        '%hhd',
        '%hd',
        '%lld',
        '%ld',
        '%Lf',
        '%zu',
        '%@',
        '%d',
    ];
    expect(printf.filter((text) => pattern(text) !== 'printf')).toEqual([]);
    const dates = [
        '%Y',
        '%Y-%m-%d',
        '%H:%M:%S',
        '%Y-%m-%dT%H:%M:%SZ',
        '%-d.%m',
        '%_H',
        '%Ey-%m',
        '%Od.%m',
        '%Y\u{5e74}%m\u{6708}',
        'yyyy-MM',
        'yy-M',
        'yyyyMM',
        'HH:mm:ss.SSS',
        'h:mm a',
        'EEEE, d MMMM y',
        "yy 'on' MM",
        "yy''MM",
        "yy''M",
        "yy '1' MM",
        'yyMM',
        'yyyy\u{5e74}M\u{6708}',
        'Y-m',
        'Y-m-d H:i',
        'D, d M Y',
        'g:i a',
        'd \\d\\e Y',
        'Y\\am',
        'Y\u{5e74}n\u{6708}',
    ];
    expect(dates.filter((text) => pattern(text) !== 'date')).toEqual([]);
    const none = [
        '',
        '%',
        '%5',
        '%-',
        '%1$',
        '%hld',
        '%Q',
        '%5-d',
        '%*5d',
        '%s items',
        '%s \u{4ef6}',
        '%dT%s',
        '%Ey',
        'Hello %s',
        '%Y at %H',
        '%Y %',
        '%Y 1',
        '%Ya',
        '%Y1',
        'yyyy',
        'yy-yy',
        'yyyyM',
        'yMM',
        'yy-MM bb',
        'y-M',
        'yy-MM-1',
        "yy 'on MM",
        "yy-MM '",
        'EEEE, MMMM',
        'hh a',
        'add',
        'my',
        'see me',
        'Y',
        'Y-Y',
        'Ym',
        'a-A',
        'Y-m\\',
        'Y-m-5',
        'Y-b',
        'Y-m b',
        'Y-D',
    ];
    expect(none.filter((text) => pattern(text) !== undefined)).toEqual([]);
});

test('a regular expression has delimiters or two constructs', () => {
    const expressions = [
        '/a+/',
        '/a+/gi',
        '/a b+/',
        '/a/b+/i',
        '^a$',
        '^.*$',
        '\\d\\d',
        '\\d+',
        '\\d{2}',
        '\\d{2,}',
        '\\d{2,3}',
        '\\.\\.',
        '\\/\\/',
        '[a-z]?',
        '[^x]*',
        '[0-9][0-9]',
        '[\\d]+',
        '(a|b)+',
        '(?=a)+',
        '(?:a|b)',
        '.*.*',
        '\\w+@\\w+\\.com',
        '\\e+\\e*',
        // An escape takes one character, of however many code units.
        '\\\u{e9}+\\\u{e9}*',
        '\\\u{ffff}+\\\u{ffff}*',
        '\\\u{1f389}+\\\u{1f389}*',
        '[\\]a-z]+',
        'a|(b|c)+',
        '((a)|b)+',
        'x)(a|b)+',
    ];
    expect(others(isRegex, true, expressions)).toEqual([]);
    const none = [
        '',
        '/a/',
        '/a+/q',
        '/+',
        'a b+',
        '^a $',
        '^a',
        'a^b$',
        'a$',
        'a$b',
        '\\d',
        '\\n\\t',
        '\\data\\w',
        '\\d{,2}',
        '\\d{2',
        '\\d{a}',
        'a{2}',
        'a+b*',
        '[a-z]',
        '[abc]+',
        '[-a]+',
        '[a-]+',
        '[a-z',
        'x]+',
        '(a|b)',
        '(a|b|c)',
        'a|b',
        '(a)|b',
        '(?=a)',
        '.+',
        '.+?',
        '...?',
        '{0}',
        '\\d\\',
        // One construct, beside what counts nothing where it stands.
        '^a|b',
        '^a|+',
        '^(a)|b',
        '^a{2}',
        '^{+',
        '^a$b',
        '(ab)+',
        'a+/i',
    ];
    expect(others(isRegex, false, none)).toEqual([]);
});

test('a quoted string runs to the quote no backslash takes', () => {
    expect(quoted('"')).toBe(1);
    expect(quoted('b c"; d')).toBe(4);
    expect(quoted('b\\"c"')).toBe(5);
    expect(quoted('\\\\"')).toBe(3);
    expect(quoted('\u{1f389}"')).toBe(3);
    expect(quoted('')).toBeUndefined();
    expect(quoted('b')).toBeUndefined();
    expect(quoted('b\\')).toBeUndefined();
    expect(quoted('\\"')).toBeUndefined();
});

test('the constructs of a regular expression are counted one by one', () => {
    const counts: readonly (readonly [string, number])[] = [
        ['', 0],
        ['a', 0],
        ['^', 1],
        ['$', 1],
        ['^$', 2],
        ['a^', 0],
        ['$a', 0],
        ['\\d', 1],
        ['\\n', 0],
        ['\\+', 1],
        ['\\\\d', 1],
        ['\\d\\d', 2],
        ['\\d+', 2],
        ['\\n+', 1],
        ['\\\u{1f389}+', 1],
        ['+', 0],
        ['a+', 0],
        ['a?', 0],
        ['.a', 0],
        ['.+', 1],
        ['.*', 1],
        ['.?', 1],
        ['.{2}', 1],
        ['a{2}', 0],
        ['.{}', 0],
        ['(a', 0],
        ['(ab)', 0],
        ['(?:a)', 1],
        ['(a)+', 1],
        ['a|b', 0],
        ['(a|b)', 1],
        ['(a|b|c)', 1],
        ['(a)|b', 0],
        ['[a]', 0],
        ['[a-z]', 1],
        ['[^a]', 1],
        ['[a-z]+', 2],
        ['[\\]]+', 2],
    ];
    expect(counts.filter(([text, count]) => signals(text) !== count)).toEqual([]);
});

test('a backslash is a construct before a meaning, a slash or a class that ends', () => {
    const escapes = (text: string): boolean => isEscape(Array.from(text), 0);
    expect(
        ['d', 'w+', 'S ', 'd\u{e9}', '.', '/', '\\', '$a'].filter((text) => !escapes(text)),
    ).toEqual([]);
    expect(['', 'n', 'e', 'da', 'd1', 'a.', 'ad'].filter(escapes)).toEqual([]);
    // It is asked of the character at the place named, and of the one after that.
    expect(isEscape(['a', 'd'], 1)).toBe(true);
    expect(isEscape(['d', 'a'], 1)).toBe(false);
    expect(isEscape(['.', 'd', 'a'], 1)).toBe(false);
});

test('a hyphen makes a range between two letters or digits', () => {
    expect(isRange('-', Array.from('a-z'), 1)).toBe(true);
    expect(isRange('-', Array.from('0-9'), 1)).toBe(true);
    expect(isRange('-', Array.from('a-]'), 1)).toBe(false);
    expect(isRange('-', Array.from('[-a'), 1)).toBe(false);
    expect(isRange('-', Array.from('a-'), 1)).toBe(false);
    expect(isRange('-', Array.from('-a'), 0)).toBe(false);
    expect(isRange('b', Array.from('abc'), 1)).toBe(false);
});

test('an anchor is a caret first or a dollar last', () => {
    expect(isAnchor('^', true, false)).toBe(true);
    expect(isAnchor('$', false, true)).toBe(true);
    expect(isAnchor('^', false, true)).toBe(false);
    expect(isAnchor('$', true, false)).toBe(false);
    expect(isAnchor('a', true, true)).toBe(false);
});

test('a quantifier is a mark or bounds in braces', () => {
    const quantifies = (text: string): boolean => isQuantifier(text.charAt(0), Array.from(text), 0);
    const quantifiers = ['+', '*', '?', '{2}', '{2,}', '{2,3}', '{12,34}'];
    expect(quantifiers.filter((text) => !quantifies(text))).toEqual([]);
    const none = ['a', '.', '{', '{}', '{,2}', '{2', '{2,', '{a}', '{2,a}', '{2,3', '{2;3}', 'a2}'];
    expect(none.filter(quantifies)).toEqual([]);
    // The bounds are read from the character after the brace, wherever it stands.
    expect(isQuantifier('{', Array.from('a{2}'), 1)).toBe(true);
    expect(isQuantifier('{', Array.from('2{a}'), 1)).toBe(false);
    expect(bounds(Array.from('a{2,3}'), 2)).toBe(true);
    expect(bounds(Array.from('2}{'), 2)).toBe(false);
    expect(bounds(Array.from('}'), 0)).toBe(false);
    expect(bounds(Array.from('2'), 0)).toBe(false);
});

test('a group opens and closes, and none closes that was not opened', () => {
    expect(depth(0, '(')).toBe(1);
    expect(depth(2, '(')).toBe(3);
    expect(depth(2, ')')).toBe(1);
    expect(depth(1, ')')).toBe(0);
    expect(depth(0, ')')).toBe(0);
    expect(depth(2, 'a')).toBe(2);
});

test('a run is one letter repeated, and any other character alone', () => {
    expect(runsOf('')).toEqual([]);
    expect(runsOf("yyyy-MM''dd")).toEqual(['yyyy', '-', 'MM', "'", "'", 'dd']);
    expect(runsOf('yM')).toEqual(['y', 'M']);
    expect(runsOf('yMy')).toEqual(['y', 'M', 'y']);
    expect(runsOf('--11')).toEqual(['-', '-', '1', '1']);
    expect(runsOf('\u{e9}\u{e9}\u{1f389}\u{1f389}')).toEqual([
        '\u{e9}',
        '\u{e9}',
        '\u{1f389}',
        '\u{1f389}',
    ]);
});

test('class names are lower-case words and half of them marked', () => {
    const lists = [
        'a:b',
        'a-b c',
        'a b_c',
        'a-b\tc',
        'a b-c d_e',
        'a b-c d-e f',
        '-a b-c',
        'a1 b-c',
        'a-b c1',
        'w-1/2 x',
        'a-0.5 c',
        'a:b:-c d',
        'a-b  c',
    ];
    expect(others(isCssClasses, true, lists)).toEqual([]);
    const none = [
        '',
        ' ',
        'a',
        'a-b',
        'a b',
        'aBc d-e',
        'a!b c-d',
        'a/b c.d',
        'a b-c d',
        'a b c-d e f',
        'a-b C',
        'a-b c-',
        'a-b c_',
        'a-b c:',
        'a-b /c',
        '- b-c',
        '-1 b-c',
        '1a b-c',
        'a-b c!',
        'a-b \u{e9}',
        'a:',
        ':a',
        'a:1 b-c',
        'a:: b-c',
        'a/b b-c',
        'a.b c-d',
        'a-1/ b-c',
        'see https://example.com',
    ];
    expect(others(isCssClasses, false, none)).toEqual([]);
});

test('an identifier is two words joined in one style', () => {
    expect(
        Object.fromEntries(
            [
                'a_b',
                '_a',
                'a_1',
                'A_B',
                'A_1',
                'a-b',
                'a-b-1',
                'userId',
                'UserId',
                'XMLHttpRequest',
                'a.b',
                'A.b-c.d_e._f',
            ].map((text) => [text, style(text)]),
        ),
    ).toEqual({
        a_b: 'snake',
        _a: 'snake',
        a_1: 'snake',
        A_B: 'screaming',
        A_1: 'screaming',
        'a-b': 'kebab',
        'a-b-1': 'kebab',
        userId: 'camel',
        UserId: 'pascal',
        XMLHttpRequest: 'pascal',
        'a.b': 'dotted',
        'A.b-c.d_e._f': 'dotted',
    });
    const none = [
        '',
        '_',
        '_1',
        '1a',
        '1_a',
        '1-a',
        'a_B',
        'a-B',
        'A-B',
        'a--b',
        'a-',
        '-a',
        'a_b-c',
        'user',
        'User',
        'USER',
        'a b',
        'a+b',
        'a.',
        '.a',
        'a..b',
        'a.1',
        'a.b c',
        '\u{e9}_a',
    ];
    expect(none.filter((text) => style(text) !== undefined)).toEqual([]);
});

test('a run of a million letters is read once', () => {
    const run = 'y'.repeat(quick(1_000_000, 1000));
    expect(runsOf(`${run}-`)).toEqual([run, '-']);
});
