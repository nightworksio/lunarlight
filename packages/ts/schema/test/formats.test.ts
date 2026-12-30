// The formats asserted where a caller asks, read as the Rust crate reads each, beside what the
// vectors of `format/` and `check/format/` hold.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { idnDomain } from '../src/format/idna.ts';
import {
    assertingFormats,
    FORMATS,
    holds,
    isDateTime,
    isUri,
    isUriReference,
} from '../src/formats.ts';
import { Limits, Schema } from '../src/index.ts';

/** Whether `text` is of `format`, which is one of the formats asserted. */
function of(format: string, text: string): boolean | undefined {
    return holds(format, text, 2_000);
}

test("the formats are the crate's", () => {
    expect(tables('schema')['FORMATS']).toEqual(FORMATS);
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

test('no local part holds a character that hides or reorders text', () => {
    for (const hidden of ['gpj\u202eexe', 'a\u200bb', '"a\ufeff"', 'a\u00a0b', '"a\u0085"']) {
        expect(of('idn-email', `${hidden}@example.com`), hidden).toBe(false);
    }
    expect(of('idn-email', 'jos\u00e9.\u540d@example.com')).toBe(true);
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

test('a host name in any script holds U-labels alone, and is held to the Bidi rule', () => {
    expect(idnDomain('b\u00fccher.example') && !idnDomain('B\u00fccher.example')).toBe(true);
    expect(of('hostname', 'example.com.')).toBe(false);
    expect(of('idn-hostname', '\u0915\u094d\u200c')).toBe(true);
    expect(of('idn-hostname', '\u00e9'.repeat(300))).toBe(false);
    expect(of('idn-hostname', 'a.'.repeat(200_000))).toBe(false);
    expect(of('idn-hostname', '\u00e9'.repeat(64))).toBe(false);
    expect(of('idn-email', `a@${'\u0660'.repeat(200_000)}`)).toBe(false);
});

test('a text is asked for its format without a schema', () => {
    expect(isDateTime('2026-12-15T09:30:00Z')).toBe(true);
    expect(isDateTime('2026-12-15')).toBe(false);
    expect(isUri('https://example.com/a#b')).toBe(true);
    expect(isUri('/a')).toBe(false);
    expect(isUriReference('/a')).toBe(true);
    expect(isUriReference('https://example.com')).toBe(true);
    expect(isUriReference('a b')).toBe(false);
});
