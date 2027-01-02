// The formats at the edges of what each reads: the last character a range takes and the first it
// does not, a bound met and passed, and each part of a grammar left out, so that every comparison
// of the readers is held to the one the Rust crate makes.
import { expect, test } from 'vitest';

import { points, punycode } from '@nightworksio/lunarlight-shared';
import { MOST_BYTES } from '@nightworksio/lunarlight-http';

import { idnDomain, idnHostname } from '../src/format/idna.ts';
import { holds } from '../src/formats.ts';

/** Whether `text` is of `format`. */
function of(format: string, text: string): boolean | undefined {
    return holds(format, text, 2_000);
}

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
        lengths.set(`xn--${String(punycode(points(label)))}`.length, label);
    }
    expect(idnDomain(`${String(lengths.get(63))}.example`)).toBe(true);
    expect(idnDomain(`${String(lengths.get(64))}.example`)).toBe(false);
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
