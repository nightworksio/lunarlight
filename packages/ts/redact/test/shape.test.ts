// What each shape that ships takes, and what only starts like it and is left.
import { expect, test } from 'vitest';

import { Compiled, type Shape, shapes } from '../src/shape.ts';
import { utf8 } from './texts.ts';

/** What `shape` finds in `line`, as texts. */
function found(shape: Shape, line: string): string[] {
    const bytes = utf8(line);
    const decoder = new TextDecoder();
    return Array.from(new Compiled(shape).found(bytes), ([start, end]) =>
        decoder.decode(bytes.subarray(start, end)),
    );
}

/** The shape that ships as `name`. */
function standard(name: string): Shape {
    const named = shapes.filter((shape) => shape.name === name);
    expect(named).toHaveLength(1);
    const [shape] = named;
    if (shape === undefined) {
        throw new Error(`no shape ships as ${name}`);
    }
    return shape;
}

/** A body of `length` characters for a made-up token, of the letters and digits a random one has. */
const body = (length: number) =>
    'n0tAr3alK3yF0rAny'.repeat(Math.ceil(length / 17)).slice(0, length);

const hex = '0123456789abcdef'.repeat(2);

test.each([
    ['anthropic', `sk-ant-api03-${body(93)}AA`],
    ['anthropic', `sk-ant-admin01-${body(93)}AA`],
    ['anthropic', `sk-ant-oat01-${body(93)}AA`],
    ['openai', `sk-proj-${body(156)}`],
    ['openai', `sk-admin-${body(60)}`],
    ['openai', `sk-svcacct-${body(156)}`],
    ['openai', `sk-${body(20)}T3BlbkFJ${body(20)}`],
    ['linear', `lin_api_${body(40)}`],
    ['linear', `lin_oauth_${body(64)}`],
    ['npm', `npm_${body(36)}`],
    ['shopify', `shpat_${hex}`],
    ['shopify', `shprt_${hex}`],
    ['shopify', `shpss_${hex}`],
    ['sendgrid', `SG.${body(22)}.${body(43)}`],
    ['cloudflare', `cfut_${body(46)}`],
    ['cloudflare', `cfat_${body(46)}`],
    ['cloudflare', `cfk_${body(46)}`],
    ['cloudflare', `cfoat_${body(40)}`],
])('a key of %s is taken by its prefix and its length', (name, key) => {
    const shape = standard(name);
    for (const line of [
        key,
        `KEY=${key}`,
        `"key": "${key}",`,
        `Authorization: ${key}`,
        String.raw`said:\n` + key,
        `key%3D${key}&a=b`,
    ]) {
        expect(found(shape, line), line).toEqual([key]);
    }
});

test.each([
    ['anthropic', 'export ANTHROPIC_API_KEY=sk-ant-...'],
    ['anthropic', `sk-ant-api03-${body(19)}`],
    ['anthropic', `sk-ant-${body(40)}`],
    ['openai', 'a task-specific tool, a desk-admin-panel-component'],
    ['openai', `task-${body(48)}`],
    ['openai', 'sk-admin-panel-component-wrapper-for-review'],
    ['openai', 'use sk-learn-and-its-examples-for-classification'],
    ['openai', `sk-proj-${body(19)}`],
    ['openai', `sk-${body(31)}`],
    ['linear', `lin_api_${body(39)}`],
    ['linear', `lin_wh_${body(40)}`],
    ['npm', 'npm_config_cache npm_package_name npm_lifecycle_event'],
    ['npm', `npm_${body(35)}`],
    ['shopify', `shpat_${body(31)}`],
    ['sendgrid', 'SG.example.com and SG.mail.send'],
    ['sendgrid', `SG.${body(22)}.${body(39)}`],
    ['cloudflare', `cfut_${body(39)}`],
    ['cloudflare', 'cfoat_ is what wrangler login hands out'],
])('what only starts like a key of %s is left: %s', (name, line) => {
    expect(found(standard(name), line)).toEqual([]);
});

test.each([
    ['IBAN NL91ABNA0417164300 voor', 'NL91ABNA0417164300'],
    ['IBAN: NL91 ABNA 0417 1643 00.', 'NL91 ABNA 0417 1643 00'],
    ['rekening BE68 5390 0754 7034 2026', 'BE68 5390 0754 7034'],
    ['/IBAN/DE89370400440532013000/BIC/', 'DE89370400440532013000'],
    [String.raw`to:\nGB29NWBK60161331926819`, 'GB29NWBK60161331926819'],
    ['iban%3DNO9386011117947', 'NO9386011117947'],
    ['NL91ABNA0417164300', 'NL91ABNA0417164300'],
])('an IBAN is taken where its checksum holds: %s', (line, taken) => {
    expect(found(standard('iban'), line)).toEqual([taken]);
});

test.each([
    'IBAN NL91ABNA0417164301',
    'IBAN NL00BANK0123456789',
    'XNL91ABNA0417164300',
    'NL91ABNA0417164300X',
    ':25:NL91ABNA0417164300EUR',
    'nl91abna0417164300',
    'RF18539007547034',
    'order AB12CDEF3456789012 shipped',
    'NL91 ABNA 0417 1643 0012',
])('what only looks like an IBAN is left: %s', (line) => {
    expect(found(standard('iban'), line)).toEqual([]);
});

test.each([
    ['BSN 123456782.', '123456782'],
    ['bsn=111222333&a=b', '111222333'],
    ['"bsn": "123456782"', '123456782'],
    ['%20123456782', '123456782'],
    [String.raw`\n123456782`, '123456782'],
    ['burgerservicenummer: 123456782, geboren', '123456782'],
    ['(123456782)', '123456782'],
])('a BSN is taken where its 11-test holds: %s', (line, taken) => {
    expect(found(standard('bsn'), line)).toEqual([taken]);
});

test.each([
    'order 123456789 shipped',
    '123456782,50 euro',
    '1.123456782',
    '3.141592653',
    'order-123456782',
    'user_123456782',
    '1234567820',
    '12345678',
    'a123456782',
    '123456782ms',
    '1234.56.782',
    '000000000',
])('what only looks like a BSN is left: %s', (line) => {
    expect(found(standard('bsn'), line)).toEqual([]);
});

test('a checksum keeps its value and a proof is asked of it', () => {
    const checked: Shape = { name: 'account', pattern: 'account ([A-Z0-9 ]+)', checksum: 'iban' };
    expect(found(checked, 'account BE68 5390 0754 7034 2026')).toEqual(['BE68 5390 0754 7034']);
    const proven: Shape = { ...checked, proof: '^NL' };
    expect(found(proven, 'account BE68 5390 0754 7034')).toEqual([]);
    expect(found(proven, 'account NL91 ABNA 0417 1643 00')).toEqual(['NL91 ABNA 0417 1643 00']);
});
