// The formats asserted where a caller asks, read as the Rust crate reads each, beside what the
// vectors of `format/` and `check/format/` hold.
import { expect, test } from 'vitest';

import { points } from '@nightworksio/lunarlight-bytes';

import { source, tables } from '../../tools/files.ts';
import { IDNA } from '../src/format/data.ts';
import { aLabel, bidiDomain, idnDomain, normalized, uLabel } from '../src/format/idna.ts';
import { decode, encode, threshold } from '../src/format/punycode.ts';
import { Runs, Tables } from '../src/format/table.ts';
import { assertingFormats, FORMATS, holds } from '../src/formats.ts';
import { Limits, Schema } from '../src/index.ts';

/** Whether `text` is of `format`, which is one of the formats asserted. */
function of(format: string, text: string): boolean | undefined {
    return holds(format, text, 2_000);
}

test("the formats and the tables are the crate's", () => {
    expect(tables('schema')['FORMATS']).toEqual(FORMATS);
    expect(IDNA).toBe(source('crates/lunarlight-unicode/data/idna.txt'));
});

test('a schema asserts formats only where a caller asks', () => {
    const schema = Schema.read('{"format": "date-time"}');
    expect(schema.assertsFormats()).toBe(false);
    expect(schema.check('"yesterday"')).toBeUndefined();
    const asserting = assertingFormats(schema);
    expect(asserting.assertsFormats()).toBe(true);
    expect(asserting.check('"yesterday"')?.keyword).toBe('format');
    expect(asserting.check('"2026-12-15T09:30:00Z"')).toBeUndefined();
    expect(asserting.limits()).toBe(schema.limits());
    // A format is a work for each character of the string it reads, and one, after the schema's.
    const worked = (most: number): unknown =>
        assertingFormats(
            Schema.readAll('', [['', '{"format": "date"}']], new Limits().work(most)),
        ).check('"ab"');
    expect(worked(4)).toEqual(expect.objectContaining({ keyword: 'format' }));
    expect(() => worked(3)).toThrow(expect.objectContaining({ kind: 'too_much' }));
    expect(of('colour', 'red')).toBeUndefined();
    for (const format of FORMATS) {
        expect(of(format, '')).toBeTypeOf('boolean');
    }
});

test('a date and a time are those RFC 3339 writes', () => {
    expect(of('date-time', '2026-12-15t09:30:00.5+01:00')).toBe(true);
    expect(of('date-time', '1998-12-31T23:59:60Z')).toBe(true);
    expect(of('date-time', '1998-12-31T23:59:60+00:01')).toBe(false);
    expect(of('date-time', '2026-12-15T09:30:00')).toBe(false);
    expect(of('date-time', '2026-12-15X09:30:00Z')).toBe(false);
    expect(of('date', '2000-02-29')).toBe(true);
    expect(of('date', '2100-02-29')).toBe(false);
    expect(of('date', '2026-12-15x')).toBe(false);
    expect(of('date', '2026/12/15')).toBe(false);
    expect(of('date', 'ab26-12-15')).toBe(false);
    expect(of('time', '00:29:60-23:30')).toBe(true);
    expect(of('time', '00:29:60-23:29')).toBe(false);
    expect(of('time', '12:00:00.Z')).toBe(false);
    expect(of('time', '12:00:00+0100')).toBe(false);
    expect(of('time', '12:00:00+24:00')).toBe(false);
    expect(of('time', '12:00:00+00:60')).toBe(false);
    expect(of('time', '12:00:00*00:00')).toBe(false);
    expect(of('time', '12:00')).toBe(false);
    expect(of('time', '12-00-00Z')).toBe(false);
    expect(of('time', '12:00:00.123456789Z')).toBe(true);
});

test('a duration takes its units in order', () => {
    for (const taken of ['P1Y2M3D', 'P1M3D', 'PT1H2M3S', 'PT2M3S', 'P1W', 'p1dt2h', 'P0D']) {
        expect(of('duration', taken)).toBe(true);
    }
    for (const refused of [
        'P1Y3D',
        'PT1H3S',
        'P1W1D',
        'P1WT1H',
        'P',
        'PT',
        'P1DT',
        'P1',
        'PT1D',
        'P1H',
        'X1D',
        'PT1\u017f',
    ]) {
        expect(of('duration', refused)).toBe(false);
    }
});

test('a pointer counts its levels without a leading zero', () => {
    expect(of('json-pointer', '')).toBe(true);
    expect(of('json-pointer', '/a~0b~1c')).toBe(true);
    expect(of('json-pointer', 'a')).toBe(false);
    expect(of('json-pointer', '/~2')).toBe(false);
    for (const taken of ['0', '0#', '10/a', '1+2/a', '1-10#']) {
        expect(of('relative-json-pointer', taken)).toBe(true);
    }
    for (const refused of ['', '#', '00', '1+0', '1+', '1-01', '1x', '+1', '0' + '\\n']) {
        expect(of('relative-json-pointer', refused)).toBe(false);
    }
});

test('a regex is one a pattern takes within its instructions', () => {
    expect(of('regex', '^[a-z]+$')).toBe(true);
    expect(of('regex', '(?<=a)b')).toBe(false);
    expect(holds('regex', 'a{1000}', 10)).toBe(false);
    expect(of('uuid', '2eb8aa08-aa98-11ea-b4aa-73b441d16380')).toBe(true);
    expect(of('ipv4', '10.0.0.1')).toBe(true);
    expect(of('ipv4', '::1')).toBe(false);
    expect(of('ipv6', '::1')).toBe(true);
    expect(of('ipv6', 'x')).toBe(false);
});

test('a mailbox is one SMTP takes', () => {
    expect(of('email', '"a \\" b"@example.com')).toBe(true);
    expect(of('email', '"a \\"@example.com')).toBe(false);
    expect(of('email', '"a\\\u00e9"@example.com')).toBe(false);
    expect(of('idn-email', '"\u00e9"@example.com')).toBe(true);
    expect(of('email', '"\u00e9"@example.com')).toBe(false);
    expect(of('email', '"@example.com')).toBe(false);
    expect(of('email', 'a@[IPv6:::1]')).toBe(true);
    // A domain of whole labels is at most 255 bytes.
    const label = 'b'.repeat(63);
    expect(of('email', `a@${`${label}.`.repeat(3)}${label}`)).toBe(true);
    expect(of('email', `a@${`${label}.`.repeat(4)}${label}`)).toBe(false);
    expect(of('email', 'a@[ipv6:::1]')).toBe(true);
    expect(of('email', 'a@[1.2.3]')).toBe(false);
    expect(of('email', 'a@[1.2.3.04]')).toBe(true);
    expect(of('email', 'a@[')).toBe(false);
    expect(of('email', 'a@[1.2.3.4')).toBe(false);
    expect(of('email', 'a@1.2.3.4]')).toBe(false);
    expect(of('email', `a@${'b'.repeat(64)}.com`)).toBe(false);
    expect(of('idn-email', 'a@\u00e9.com')).toBe(true);
    expect(of('idn-email', `a@${'\u00e9'.repeat(60)}.com`)).toBe(false);
    expect(of('idn-email', 'a@\u00c9.com')).toBe(false);
    expect(of('idn-email', 'a@\u00e9_.com')).toBe(false);
});

test('a reference is held to the grammar of each of its parts', () => {
    expect(of('uri', 'http://u:p@example.com:80/a?b#c')).toBe(true);
    expect(of('uri', 'http://u p@example.com/')).toBe(false);
    expect(of('uri', 'http://[::1]:8080/')).toBe(true);
    expect(of('uri', 'http://[::1]/')).toBe(true);
    expect(of('uri', 'http://[::1]x/')).toBe(false);
    expect(of('uri', 'http://[::1/')).toBe(false);
    expect(of('uri', 'http://[v1.x]/')).toBe(true);
    expect(of('uri', 'http://[V1.x]/')).toBe(true);
    expect(of('uri', 'http://[v1.]/')).toBe(false);
    expect(of('uri', 'http://[1.2.3.4]/')).toBe(false);
    expect(of('uri', 'http://example.com:8a/')).toBe(false);
    expect(of('uri', 'http://ex%4/')).toBe(false);
    expect(of('uri', 'http://ex%g1/')).toBe(false);
    expect(of('uri', 'http://ex%41/')).toBe(true);
    expect(of('uri', '1a:b')).toBe(false);
    expect(of('uri', 'a')).toBe(false);
    expect(of('uri-reference', 'a:b/c')).toBe(true);
    expect(of('uri-reference', 'b/a:c')).toBe(true);
    expect(of('uri-reference', 'a b')).toBe(false);
    expect(of('uri-reference', '?a b')).toBe(false);
    expect(of('uri-reference', '#a b')).toBe(false);
    expect(of('iri', 'http://example.com/?\ue000')).toBe(true);
    expect(of('iri', 'http://example.com/#\ue000')).toBe(false);
    expect(of('iri', 'http://example.com/\u{f0000}')).toBe(false);
    expect(of('iri', 'http://example.com/\u{100000}')).toBe(false);
    expect(of('iri', 'http://example.com/?\u{10fffd}')).toBe(true);
    expect(of('iri', 'http://example.com/\u{e1000}\ufdf0\uf900\u00a0')).toBe(true);
    expect(of('iri', 'http://example.com/\u0080')).toBe(false);
    expect(of('iri-reference', '\u00e2')).toBe(true);
});

test('a template is literals and expressions', () => {
    expect(of('uri-template', 'a{+b}c{d:3}{e*}{f.g}')).toBe(true);
    expect(of('uri-template', '{a')).toBe(false);
    expect(of('uri-template', 'a}')).toBe(false);
    expect(of('uri-template', '{a:0}')).toBe(false);
    expect(of('uri-template', '{a:}')).toBe(false);
    expect(of('uri-template', '{}')).toBe(false);
    expect(of('uri-template', '{*}')).toBe(false);
    expect(of('uri-template', '{a..b}')).toBe(false);
    expect(of('uri-template', '{a-b}')).toBe(false);
    expect(of('uri-template', '\ue000{a}\u00e9%41')).toBe(true);
    expect(of('uri-template', '\u0080')).toBe(false);
});

test('Punycode writes each sample and reads it back', () => {
    const samples: [string, string][] = [
        ['b\u00fccher', 'bcher-kva'],
        [
            '\u0644\u064a\u0647\u0645\u0627\u0628\u062a\u0643\u0644\u0645\u0648\u0634\u0639\u0631\u0628\u064a\u061f',
            'egbpdaj6bu4bxfgehfvwxn',
        ],
        ['\u4ed6\u4eec\u4e3a\u4ec0\u4e48\u4e0d\u8bf4\u4e2d\u6587', 'ihqwcrb4cv8a8dqg056pqjye'],
        ['Pro\u010dprost\u011bnemluv\u00ed\u010desky', 'Proprostnemluvesky-uyb24dma41a'],
        ['\uc2e4\ub840', '9n2bp8q'],
        ['abc', 'abc-'],
    ];
    for (const [characters, written] of samples) {
        expect(encode(points(characters))).toBe(written);
        expect(decode(written)).toEqual(points(characters));
    }
    expect(decode('')).toEqual([]);
    expect(encode([])).toBe('');
    for (const refused of [
        'x',
        'a-!',
        'bcher-kva!',
        '\u00fc-kva',
        '99999999999',
        '-9',
        '7777777777a',
        'no88h',
        'u8t670y',
        'l8o44687078to',
    ]) {
        expect(decode(refused)).toBeUndefined();
    }
    expect(decode('-a')).toEqual([0x80]);
    expect(decode('aa')).toEqual([0x80, 0x80]);
    expect(decode('A')).toEqual([0x80]);
    expect(threshold(36, 72)).toBe(1);
    expect(threshold(80, 72)).toBe(8);
    expect(threshold(144, 72)).toBe(26);
    expect(encode([...Array.from({ length: 4_000 }, () => 0x61), 0x10_ffff])).toBeUndefined();
});

test('the tables are read as the crate reads them', () => {
    const read = Tables.get();
    expect(Tables.get()).toBe(read);
    expect(read.pvalid.has(0x61) && read.pvalid.has(0xe9)).toBe(true);
    expect(read.pvalid.has(0x41) || read.pvalid.has(0xb7)).toBe(false);
    expect(read.marks.has(0x301)).toBe(true);
    expect(read.bidis).toHaveLength(10);
    expect(read.joinings).toHaveLength(4);
    expect(read.scripts).toHaveLength(5);
    expect(
        [0x61, 0x5d0, 0x628, 0x660, 0x31, 0x2d, 0x200c, 0x300, 0xb7].map((code) => read.bidi(code)),
    ).toEqual(['L', 'R', 'AL', 'AN', 'EN', 'ES', 'BN', 'NSM', 'ON']);
    expect([0x628, 0x627, 0xa872, 0x64b, 0x61].map((code) => read.joining(code))).toEqual([
        'D',
        'R',
        'L',
        'T',
        'U',
    ]);
    // THIN YEH, which Unicode 14 added, and PEPET, a mark Unicode 16 added and ArabicShaping.txt
    // leaves to its general category.
    expect([0x886, 0x897].map((code) => read.joining(code))).toEqual(['D', 'T']);
    expect(read.script(0x3b1, 'Greek') && !read.script(0x61, 'Greek')).toBe(true);
    expect([0x94d, 0x301, 0x61].map((code) => read.class(code))).toEqual([9, 230, 0]);
    expect(read.composite(0x61, 0x301)).toBe(0xe1);
    expect(read.parts(0xe1)).toEqual([0x61, 0x301]);
    const runs = Runs.read(['x', '10-y', '20', '30-31', '']);
    expect(runs.runs()).toEqual([
        [0x20, 0x20],
        [0x30, 0x31],
    ]);
    expect([0x31, 0x32, 0x1f, 0x20].map((code) => runs.has(code))).toEqual([
        true,
        false,
        false,
        true,
    ]);
    const odd = Tables.read(
        'bidi XX 1\njoining Q 1\nccc x 1\ncompose 61+300 x=1=2 61+301=e1\nother 1',
    );
    expect(odd.bidis.length + odd.joinings.length + odd.classes.length).toBe(0);
    expect(odd.compositions()).toBe(1);
});

test('a label in NFC is one NFC writes again', () => {
    const read = Tables.get();
    expect(normalized(read, points('b\u00fccher'))).toBe(true);
    expect(normalized(read, points('bu\u0308cher'))).toBe(false);
    expect(normalized(read, points('\u01d6\u0323'))).toBe(false);
    expect(normalized(read, points('\u1ee5\u0308\u0304'))).toBe(true);
    expect(normalized(read, points('a\u0301\u0323'))).toBe(false);
    expect(normalized(read, points('\u1ea1\u0301'))).toBe(true);
    expect(normalized(read, points('\u0301\u0301a'))).toBe(true);
    expect(normalized(read, [])).toBe(true);
});

test('a U-label holds only what RFC 5892 takes, and a name is held to the Bidi rule', () => {
    expect(uLabel(points('b\u00fccher'))).toBe(true);
    expect(uLabel(points('B\u00fccher'))).toBe(false);
    expect(uLabel([])).toBe(false);
    expect(uLabel(points('ab--\u00e9'))).toBe(false);
    expect(uLabel(points('\u00e9-'))).toBe(false);
    expect(uLabel(points('\u0301a'))).toBe(false);
    expect(uLabel(points('l\u00b7l')) && !uLabel(points('l\u00b7'))).toBe(true);
    expect(uLabel(points('a\u200c'))).toBe(false);
    expect(uLabel(points('\u0915\u094d\u200d'))).toBe(true);
    expect(uLabel(points('\u0375'))).toBe(false);
    expect(uLabel(points('\u05f3'))).toBe(false);
    const labels = (names: string[]): number[][] => names.map(points);
    expect(bidiDomain(labels(['1abc', 'example']))).toBe(true);
    expect(bidiDomain(labels(['1abc', '\u05d0']))).toBe(false);
    expect(bidiDomain(labels(['abc1', '\u05d01']))).toBe(true);
    expect(bidiDomain(labels(['abc', '\u05d0a']))).toBe(false);
    expect(bidiDomain(labels(['\u05d0-']))).toBe(false);
    expect(bidiDomain(labels(['\u05d0\u05b0']))).toBe(true);
    expect(bidiDomain(labels(['\u0660']))).toBe(false);
    expect(bidiDomain(labels(['a\u05d0']))).toBe(false);
    expect(bidiDomain(labels(['\u0628\u06611']))).toBe(false);
    expect(aLabel('xn--bcher-kva')).toEqual(points('b\u00fccher'));
    expect(aLabel('XN--BCHER-KVA')).toEqual(points('b\u00fccher'));
    expect(aLabel('xn--abc-')).toBeUndefined();
    expect(aLabel('xn--')).toBeUndefined();
    expect(aLabel('xn--!')).toBeUndefined();
    expect(idnDomain('b\u00fccher.example') && !idnDomain('B\u00fccher.example')).toBe(true);
    expect(of('hostname', 'example.com.')).toBe(false);
    expect(of('idn-hostname', '\u0915\u094d\u200c')).toBe(true);
    expect(of('idn-hostname', '\u00e9'.repeat(300))).toBe(false);
    expect(of('idn-hostname', 'a.'.repeat(200_000))).toBe(false);
    expect(of('idn-hostname', '\u00e9'.repeat(64))).toBe(false);
    expect(of('idn-email', `a@${'\u0660'.repeat(200_000)}`)).toBe(false);
});
