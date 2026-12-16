// The formats at the edges of what each reads: the last character a range takes and the first it
// does not, a bound met and passed, and each part of a grammar left out, so that every comparison
// of the readers is held to the one the Rust crate makes.
import { expect, test } from 'vitest';

import { points } from '@nightworksio/lunarlight-bytes';
import { MOST_BYTES } from '@nightworksio/lunarlight-http';

import {
    aLabel,
    bidiDomain,
    idnDomain,
    idnHostname,
    normalized,
    uLabel,
} from '../src/format/idna.ts';
import { decode, encode, threshold } from '../src/format/punycode.ts';
import { Runs, Tables } from '../src/format/table.ts';
import { holds } from '../src/formats.ts';

/** Whether `text` is of `format`. */
function of(format: string, text: string): boolean | undefined {
    return holds(format, text, 2_000);
}

/** Whether the code points `codes` are a U-label. */
function u(...codes: number[]): boolean {
    return uLabel(codes);
}

/** `q` written as Punycode's variable-length integer under `bias`, as RFC 3492 writes one. */
function variable(q: number, bias: number): string {
    const digit = (value: number): string =>
        value < 26 ? String.fromCharCode(0x61 + value) : String.fromCharCode(0x30 + value - 26);
    let written = '';
    let left = q;
    for (let k = 36; ; k += 36) {
        const t = threshold(k, bias);
        if (left < t) {
            return written + digit(left);
        }
        written += digit(t + ((left - t) % (36 - t)));
        left = Math.floor((left - t) / (36 - t));
    }
}

test("a U-label's hyphens are held at its start, its end and its third and fourth places", () => {
    expect(u(0x2d, 0x61, 0x62)).toBe(false);
    expect(u(0x61, 0x62, 0x2d)).toBe(false);
    expect(u(0x61, 0x62, 0x2d, 0x2d, 0x63)).toBe(false);
    expect(u(0x61, 0x62, 0x2d, 0x63, 0x64)).toBe(true);
    expect(u(0x61, 0x62, 0x63, 0x2d, 0x64)).toBe(true);
});

test('a label holds Arabic-Indic digits of one kind, to the last of each', () => {
    expect(u(0x628, 0x669)).toBe(true);
    expect(u(0x628, 0x6f9)).toBe(true);
    expect(u(0x628, 0x6f0)).toBe(true);
    expect(u(0x628, 0x660, 0x6fa)).toBe(true);
    expect(u(0x628, 0x660, 0x6f0)).toBe(false);
    expect(u(0x628, 0x669, 0x6f0)).toBe(false);
    expect(u(0x628, 0x660, 0x6f9)).toBe(false);
});

test('a non-joiner joins the nearest character on each side that is not transparent', () => {
    expect(u(0x627, 0x628, 0x200c, 0x628)).toBe(true);
    expect(u(0x61, 0x628, 0x200c, 0x628)).toBe(true);
    expect(u(0x628, 0x200c, 0x627, 0x61)).toBe(true);
    expect(u(0x627, 0x200c, 0x628)).toBe(false);
});

test('NFC orders marks by class and composes what no mark of its class or above blocks', () => {
    const tables = Tables.get();
    const nfc = (...codes: number[]): boolean => normalized(tables, codes);
    expect(nfc(0x71, 0x323, 0x301)).toBe(true);
    expect(nfc(0x71, 0x301, 0x323)).toBe(false);
    expect(nfc(0x61, 0x30d, 0x301)).toBe(true);
    expect(nfc(0xe1, 0x316)).toBe(true);
    expect(nfc(0x61, 0x316, 0x301)).toBe(false);
    expect(nfc(0x301, 0x61)).toBe(true);
    expect(nfc(0x61, 0x301)).toBe(false);
});

test('a name written right to left holds no label with a character written left to right', () => {
    expect(bidiDomain([[0x5d0, 0x61, 0x5d0]])).toBe(false);
    expect(bidiDomain([[0x5d0, 0x5d1]])).toBe(true);
});

test("an idn-hostname is held to a name's length before its labels are read", () => {
    const longest =
        Array.from({ length: 3 }, () => 'a'.repeat(63)).join('.') + '.' + 'a'.repeat(61);
    expect(longest).toHaveLength(MOST_BYTES);
    expect(idnHostname(longest)).toBe(true);
    expect(idnHostname(`${longest}a`)).toBe(false);
    // Each non-joiner here is read against the whole label, so reading it would take long.
    const joined = 'ب‌'.repeat(50_000) + 'ب';
    const started = performance.now();
    expect(idnHostname(joined)).toBe(false);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test("an idn-email's domain is held to the length of its A-labels and its ASCII is SMTP's", () => {
    expect(idnDomain('Example.com')).toBe(true);
    const lengths = new Map<number, string>();
    for (let count = 40; count < 63; count += 1) {
        const label = `ü${'a'.repeat(count)}`;
        lengths.set(`xn--${String(encode(points(label)))}`.length, label);
    }
    expect(idnDomain(`${String(lengths.get(63))}.example`)).toBe(true);
    expect(idnDomain(`${String(lengths.get(64))}.example`)).toBe(false);
});

test('an A-label writes a character past ASCII', () => {
    expect(aLabel('xn--abc-')).toBeUndefined();
    expect(aLabel('xn--bcher-kva')).toEqual(points('bücher'));
});

test('Punycode reads a label with no hyphen as all encoded, and each digit in either case', () => {
    expect(decode('tda')).toEqual([0xfc]);
    expect(decode('a')).toEqual([0x80]);
    expect(encode([0x80])).toBe('a');
    expect(encode([0x81])).toBe('ba');
    expect(decode('ba')).toEqual([0x81]);
    for (const letter of 'abcdefghijklmnopqrstuvwxyz') {
        expect(decode(`${letter.toUpperCase()}a`)).toEqual(decode(`${letter}a`));
        expect(decode(`${letter}a`)).toBeDefined();
    }
    for (const digit of '0123456789') {
        expect(decode(`${digit}a`)).toBeDefined();
    }
    for (const stranger of ['{a', '`a', '[a', '@a', ':a', '/a']) {
        expect(decode(stranger)).toBeUndefined();
    }
});

test('Punycode adapts its bias at the bound RFC 3492 sets', () => {
    // The first adaptation of each meets the bound, 455, and passes it, and the bias it sets is
    // read by the large step to the character after.
    for (const [text, written] of [
        ['abc\uf954\u{10cdc}', 'abc-d91st17e'],
        ['abc\ufa03\u{10d8b}', 'abc-du2sk82e'],
    ] as const) {
        expect(encode(points(text))).toBe(written);
        expect(decode(written)).toEqual(points(text));
    }
});

test('Punycode reads and writes every sum below 2^32 and no other', () => {
    const basic = 'a'.repeat(5_000);
    expect(decode(`${basic}-${variable(2 ** 32 - 1, 72)}`)).toHaveLength(5_001);
    expect(decode(`${basic}-${variable(2 ** 32, 72)}`)).toBeUndefined();
    const ascii = Array.from({ length: 4_095 }, () => 0x61);
    expect(encode([...ascii, 0x10_00_7f])).toBeDefined();
    expect(encode([...ascii, 0x10_00_80])).toBeUndefined();
});

test('Punycode writes only scalar values', () => {
    expect(decode(String(encode([0x10_ff_ff])))).toEqual([0x10_ff_ff]);
    expect(decode(String(encode([0xd7ff])))).toEqual([0xd7ff]);
    expect(decode(String(encode([0xe000])))).toEqual([0xe000]);
    expect(decode(String(encode([0xd800])))).toBeUndefined();
    expect(decode(String(encode([0xdfff])))).toBeUndefined();
});

test('a run of the tables is one code point or two, in hexadecimal and nothing else', () => {
    expect(Runs.read(['1-2', '5', '1-2-3', 'zz1', '1zz', '-']).runs()).toEqual([
        [1, 2],
        [5, 5],
    ]);
    expect(Runs.none().runs()).toEqual([]);
    const read = Tables.read('ccc 1x 41\nccc x1 42\ncompose 61+301=e1x x61+301=e1\nscript');
    expect(read.classes).toEqual([]);
    expect(read.compositions()).toBe(0);
    expect(read.scripts.map(([name]) => name)).toEqual(['']);
    expect(Tables.get().script(0x5d0, 'Greek')).toBe(false);
    expect(Tables.get().script(0x5d0, 'Hebrew')).toBe(true);
});

test('a mailbox is held to its lengths, its brackets and the numbers of an IPv4 literal', () => {
    const label = 'a'.repeat(63);
    const domain = [label, label, label, label].join('.');
    expect(domain).toHaveLength(255);
    expect(of('email', `a@${domain}`)).toBe(true);
    expect(of('email', `a@${domain}a`)).toBe(false);
    expect(of('email', `a@${label}.com`)).toBe(true);
    expect(of('email', `a@${label}a.com`)).toBe(false);
    expect(of('email', 'a@a.b')).toBe(true);
    expect(of('email', 'user.example')).toBe(false);
    expect(of('email', 'a@[1.2.3.255]')).toBe(true);
    expect(of('email', 'a@[1.2.3.256]')).toBe(false);
    for (const refused of ['-1.2.3.4-', 'x1.2.3.4]', '[1.2.3.4x', '[0x1.2.3.4]', '[ 1.2.3.4]']) {
        expect(of('email', `a@${refused}`)).toBe(false);
    }
    expect(of('email', '"a\\"b"@example.com')).toBe(true);
    expect(of('email', '"a"b"@example.com')).toBe(false);
    expect(of('email', '"a\\\u00e9"@example.com')).toBe(false);
    expect(of('idn-email', '"a\u00e9"@example.com')).toBe(true);
    expect(of('email', '"a\u00e9"@example.com')).toBe(false);
});

test("a reference's parts are each held to their own characters", () => {
    for (const [text, form, taken] of [
        ['mailto:a:b', 'uri', true],
        ['a/b:c', 'uri-reference', true],
        ['a:b/c', 'uri-reference', true],
        ['http://h/#a:b', 'uri', true],
        ['http://@h/', 'uri', true],
        ['http://u@h/', 'uri', true],
        ['http://[::1]/', 'uri', true],
        ['a::b', 'uri', true],
        [':a', 'uri-reference', false],
        ['%3Aa:b', 'uri-reference', false],
        ['http://:80/', 'uri', true],
        ['http://[::1]:8]0/', 'uri', false],
        ['http://[v1.a]/', 'uri', true],
        ['http://[V12.a]/', 'uri', true],
        ['http://[v1.a%]/', 'uri', false],
        ['http://[vv1.a]/', 'uri', false],
        ['http://h/%', 'uri', false],
        ['http://h/%a', 'uri', false],
        ['http://h/%af', 'uri', true],
        ['http://@h/', 'iri', false],
        ['http:///', 'iri', false],
        ['http://h/?', 'iri', true],
    ] as const) {
        expect(of(form, text), text).toBe(taken);
    }
});

test('an IRI takes ucschar in a path and iprivate in a query alone, to the last of each', () => {
    const inPath = (code: number): boolean | undefined =>
        of('iri', `http://h/${String.fromCodePoint(code)}`);
    const inQuery = (code: number): boolean | undefined =>
        of('iri', `http://h/?${String.fromCodePoint(code)}`);
    for (const code of [0xa0, 0xd7ff, 0xf900, 0xfdcf, 0xfdf0, 0xffef, 0x1_00_00, 0xe_10_00]) {
        expect(inPath(code), code.toString(16)).toBe(true);
    }
    expect(inPath(0xe_ff_fd)).toBe(true);
    for (const code of [0x9f, 0xfdd0, 0xfff0, 0x1_ff_fe, 0xe_00_00, 0xe_ff_fe, 0xe000]) {
        expect(inPath(code), code.toString(16)).toBe(false);
    }
    for (const code of [0xe000, 0xf8ff, 0xf_00_00, 0xf_ff_fd, 0x10_00_00, 0x10_ff_fd]) {
        expect(inQuery(code), code.toString(16)).toBe(true);
    }
    for (const code of [0xfff0, 0xf_ff_fe, 0x10_ff_fe]) {
        expect(inQuery(code), code.toString(16)).toBe(false);
    }
});

test('a template is literals and expressions, each brace closed once', () => {
    for (const [text, taken] of [
        ['{a}{b}', true],
        ['x{a}y', true],
        ['{a', false],
        ['{a}}', false],
        ['{a:1:2}', false],
        ['{a:10}', true],
        ['{%41b*}', true],
        ['{a*}', true],
        ['{a*:1}', false],
        ['{a.b}', true],
        ['{a..b}', false],
        ['{}', false],
        ['{a-b}', false],
        ['a b', false],
        ['a ', true],
    ] as const) {
        expect(of('uri-template', text), text).toBe(taken);
    }
});

test('a date and a time read each part in full, from zero, and refuse what is not a digit', () => {
    for (const [format, text, taken] of [
        ['date', '0000-01-01', true],
        ['date', '2026-12-1', false],
        ['date', '2026', false],
        ['date', '2026-12', false],
        ['date', 'abcd-12-15', false],
        ['date-time', '2026-12-15Ta1:00:00Z', false],
        ['date-time', '2026-12-15X01:00:00Z', false],
        ['date-time', '2026-12-15t01:00:00z', true],
        ['time', 'aa:00:00Z', false],
        ['time', '12:aa:00Z', false],
        ['time', '12:00:00.', false],
        ['time', '12:00:00.0Z', true],
        ['time', '12:00:00.10Z', true],
        ['time', '12:00:00+aa:00', false],
        ['time', '12:00:00+00:59', true],
        ['time', '12:00:00+0059', false],
        ['time', '1200:00Z', false],
    ] as const) {
        expect(of(format, text), text).toBe(taken);
    }
});

test('a duration takes a number before each unit, and a relative pointer starts with its number', () => {
    expect(of('duration', 'PD')).toBe(false);
    expect(of('duration', 'PT1H')).toBe(true);
    expect(of('duration', 'P1W')).toBe(true);
    expect(of('duration', 'P1WT1H')).toBe(false);
    expect(of('duration', 'P1A')).toBe(false);
    expect(of('relative-json-pointer', 'a/0')).toBe(false);
    expect(of('relative-json-pointer', '0/a')).toBe(true);
});
