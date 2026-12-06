import {
    base64,
    fromBase64,
    fromLenientBase64,
    lossy,
    lower,
    same,
    textOf,
    utf8,
} from '@nightworksio/lunarlight-bytes';

import { expect, test } from 'vitest';

import { Held } from '../src/index.ts';

import { pieces } from '../src/body.ts';
import { formEncoded, formPairs, hexValue } from '../src/bytes.ts';
import { type Recording, address, over, sameExchange, shown } from '../src/cassette.ts';
import { carries, held, masked } from '../src/credentials.ts';
import { Given, Ids } from '../src/ids.ts';
import { Marked, alone, covers, outside } from '../src/marker.ts';
import { parsed, trimmed } from '../src/parse.ts';
import { bytesIn, isSpace, sameName, trim, trimEnd, trimStart } from '../src/text.ts';
import { answered, answeredWith, asked, askedWith, exchange } from './make.ts';

/** The character at `point`, written so that no source file holds one nobody sees. */
const at = (point: number): string => String.fromCodePoint(point);

test('a text is cut where a diff wants it', () => {
    const cases: [string, string[]][] = [
        ['', []],
        ['a,b', ['a,b']],
        ['a\n\nb', ['a\n', '\n', 'b']],
        ['a\n', ['a\n']],
        ['{"a":1,"b":[]}', ['{', '"a":1,', '"b":[]}']],
        ['[1, {}]\n', ['[', '1,', ' {}]\n']],
        ['{\n "a":1,\r\n "b":2}', ['{\n', ' "a":1,\r\n', ' "b":2}']],
        ['["a,b","\\",\\\\",1]', ['[', '"a,b",', '"\\",\\\\",', '1]']],
        ['[', ['[']],
        ['[,', ['[', ',']],
        ['[{,}', ['[', '{', ',}']],
        ['x{,a', ['x{,a']],
    ];
    for (const [text, cut] of cases) {
        expect(pieces(text), text).toEqual(cut);
    }
});

test('bytes are UTF-8, Base64 and a form as every writer writes them', () => {
    expect(textOf(utf8('é'))).toBe('é');
    expect(textOf(Uint8Array.of(0xff))).toBeUndefined();
    expect(lossy(Uint8Array.of(0x61, 0xff))).toBe(`a${at(0xfffd)}`);
    expect(same(utf8('ab'), utf8('ab'))).toBe(true);
    expect(same(utf8('ab'), utf8('ac'))).toBe(false);
    expect(same(utf8('ab'), utf8('a'))).toBe(false);
    for (const [text, encoded] of [
        ['', ''],
        ['f', 'Zg=='],
        ['fo', 'Zm8='],
        ['foo', 'Zm9v'],
        ['foob', 'Zm9vYg=='],
        ['ÿþ?>', 'w7/Dvj8+'],
    ] as const) {
        expect(base64(utf8(text))).toBe(encoded);
        expect(fromBase64(encoded)).toEqual(utf8(text));
    }
    expect(base64(utf8('f'), false)).toBe('Zg');
    for (const wrong of ['Zg', 'Zh==', 'Zg=', 'Z===', 'Zm9v Zg==', 'Zg==Zg==', '====', 'Zm-v']) {
        expect(fromBase64(wrong), wrong).toBeUndefined();
    }
    expect(fromLenientBase64('Zh')).toEqual(utf8('f'));
    expect(fromLenientBase64('Zg==')).toEqual(utf8('f'));
    expect(fromLenientBase64('Z')).toEqual(new Uint8Array());
    expect(fromLenientBase64('Z!g')).toEqual(utf8('f'));
    expect(formEncoded('a b/~*-._é')).toBe('a+b%2F%7E*-._%C3%A9');
    expect(formEncoded('AZaz09\n')).toBe('AZaz09%0A');
    expect(formPairs('a=b+c&&d&e=%41%zz%4&=f&g=%ff')).toEqual([
        ['a', 'b c'],
        ['d', ''],
        ['e', 'A%zz%4'],
        ['', 'f'],
        ['g', at(0xfffd)],
    ]);
    expect([hexValue(0x2f), hexValue(0x41), hexValue(0x66), hexValue(0x67)]).toEqual([
        undefined,
        10,
        15,
        undefined,
    ]);
});

test('text is read as Unicode spaces it, and a name ignores the case of ASCII alone', () => {
    const spaces = [0x09, 0x0d, 0x20, 0x85, 0xa0, 0x1680, 0x2000, 0x200a, 0x2028, 0x2029, 0x202f];
    for (const point of [...spaces, 0x205f, 0x3000]) {
        expect(isSpace(at(point)), point.toString(16)).toBe(true);
    }
    for (const point of [0x08, 0x0e, 0x1f, 0x21, 0x84, 0x86, 0x200b, 0x2030, 0xfeff, 0x3001]) {
        expect(isSpace(at(point)), point.toString(16)).toBe(false);
    }
    const spaced = `${at(0x85)} a b${at(0x3000)}\t`;
    expect([trimStart(spaced), trimEnd(spaced), trim(spaced)]).toEqual([
        `a b${at(0x3000)}\t`,
        `${at(0x85)} a b`,
        'a b',
    ]);
    expect([trim(' \t '), trimStart(''), trimEnd(at(0xfeff))]).toEqual(['', '', at(0xfeff)]);
    expect(lower('AZ az@[`{')).toBe('az az@[`{');
    expect(sameName(`${at(0x212a)}ey`, 'key')).toBe(false);
    expect(sameName('X-Key', 'x-KEY')).toBe(true);
    expect([bytesIn(''), bytesIn('a'), bytesIn('é'), bytesIn('€'), bytesIn(at(0x1f600))]).toEqual([
        0, 1, 2, 3, 4,
    ]);
    expect(bytesIn(at(0x7f) + at(0x80) + at(0x7ff) + at(0x800) + at(0xffff))).toBe(
        1 + 2 + 2 + 3 + 3,
    );
    expect(trimmed(' \t\n\r{} \n')).toBe('{}');
    expect(trimmed(`${at(0xa0)}{}`)).toBe(`${at(0xa0)}{}`);
});

test('JSON is read as every reader of the format reads it', () => {
    expect(parsed('[1, "a", {"b": null}]')?.value).toEqual([1, 'a', { b: null }]);
    expect(parsed('false')?.value).toBe(false);
    for (const wrong of ['{', '"\\ud800"', '{"\\udc00":1}', '1e400', '[-1e999]', '']) {
        expect(parsed(wrong), wrong).toBeUndefined();
    }
    expect(parsed('"\\ud83d\\ude00"')?.value).toBe(at(0x1f600));
    expect(parsed(`${'['.repeat(127)}${']'.repeat(127)}`)).toBeDefined();
    expect(parsed(`${'['.repeat(128)}${']'.repeat(128)}`)).toBeUndefined();
    expect(parsed(`${'{"a":'.repeat(127)}1${'}'.repeat(127)}`)).toBeDefined();
    expect(parsed(`${'{"a":'.repeat(128)}1${'}'.repeat(128)}`)).toBeUndefined();
});

test('a text is taken apart at its markers', () => {
    const marked = new Marked('a[REDACTED]b[REDACTED:KEY]');
    expect(marked.around).toEqual(['a', 'b', '']);
    expect(marked.named()).toEqual(['[REDACTED:KEY]']);
    expect(outside('a[REDACTED]b[REDACTED:KEY]', (piece) => piece.toUpperCase())).toBe(
        'A[REDACTED]B[REDACTED:KEY]',
    );
    for (const text of [
        '',
        '[REDACTED',
        '[REDACTED:]',
        '[REDACTED:a b]',
        '[REDACTED:a',
        '[REDACTED;a]',
    ]) {
        expect(new Marked(text).around, text).toEqual([text]);
    }
    for (const [length, names] of [
        [128, 1],
        [129, 0],
    ] as const) {
        expect(new Marked(`[REDACTED:${'a'.repeat(length)}]`).named()).toHaveLength(names);
    }
    expect(new Marked(`[REDACTED:${at(0x1f600).repeat(128)}]`).named()).toHaveLength(1);
    expect(new Marked(`[REDACTED:a${at(0x3000)}]`).named()).toHaveLength(0);
    expect(new Marked('x[REDACTED[REDACTED]y').around).toEqual(['x[REDACTED', 'y']);
    expect(new Marked('[REDACTED:a]b[REDACTED:c]').markers).toEqual([
        '[REDACTED:a]',
        '[REDACTED:c]',
    ]);
    expect(alone('[REDACTED:KEY]')).toBe(true);
    expect(alone('Bearer [REDACTED]')).toBe(false);
    expect(alone('[REDACTED]x')).toBe(false);
    expect(alone('')).toBe(false);
    expect(alone('[REDACTED][REDACTED]')).toBe(false);
});

test('a marker covers any text', () => {
    const cases: [string, string, boolean][] = [
        ['abc', 'abc', true],
        ['abc', 'abcd', false],
        ['a[REDACTED]', 'a', true],
        ['a[REDACTED]', 'abc', true],
        ['a[REDACTED]', 'bc', false],
        ['[REDACTED]c', 'abc', true],
        ['[REDACTED]c', 'ab', false],
        ['a[REDACTED]a', 'a', false],
        ['a[REDACTED]a', 'aa', true],
        ['/[REDACTED]/b/[REDACTED]/d', '/1/b/2/d', true],
        ['/[REDACTED]/b/[REDACTED]/d', '/1/c/2/d', false],
        ['[REDACTED]b[REDACTED]b[REDACTED]', 'abc', false],
        ['[REDACTED]b[REDACTED]b[REDACTED]', 'abbc', true],
        ['[REDACTED][REDACTED]', 'abc', true],
    ];
    for (const [recorded, asked, covered] of cases) {
        expect(covers(recorded, asked), `${recorded} ${asked}`).toBe(covered);
    }
});

test('a header is known however it is spelled, and only its credential goes', () => {
    for (const name of ['Authorization', 'X_API_KEY', ' set-cookie ', `${at(0x85)}cookie`]) {
        expect(carries(name), name).toBe(true);
    }
    expect(carries('accept')).toBe(false);
    expect(carries('x-api-keys')).toBe(false);
    expect(carries(`${at(0x212a)}ookie`.replace(at(0x212a), 'C'))).toBe(true);
    expect(carries(`set-${at(0x212a)}`)).toBe(false);
    const cases: [string, string, string][] = [
        ['Authorization', 'Bearer a b', 'Bearer [REDACTED]'],
        ['proxy-authorization', 'a', '[REDACTED]'],
        ['Authorization', 'Bot [REDACTED:KEY]', 'Bot [REDACTED:KEY]'],
        ['Authorization', 'Bearer ', 'Bearer '],
        ['Set-Cookie', 'a=b=c; Path=/', 'a=[REDACTED]; Path=/'],
        ['Set-Cookie', 'a=; Max-Age=0', 'a=; Max-Age=0'],
        ['Set-Cookie', 'a', '[REDACTED]'],
        ['Cookie', 'a=1; b=2', 'a=[REDACTED]; b=[REDACTED]'],
        ['Cookie', 'a=1;;b', 'a=[REDACTED];;[REDACTED]'],
        ['Cookie', '', ''],
        ['X-Api-Key', 'a b=c', '[REDACTED]'],
    ];
    for (const [name, value, masking] of cases) {
        expect(masked(name, value), value).toBe(masking);
    }
    const long = '0123456789abcdef';
    expect(held('Cookie', `a=nl; b=${long}; c=[REDACTED:LONG_ENOUGH]`)).toEqual([long]);
    expect(held('Cookie', 'b=0123456789abcde')).toEqual([]);
    expect(held('Cookie', `b=${'é'.repeat(8)}`)).toEqual(['é'.repeat(8)]);
    expect(held('Authorization', `Bearer ${long}`)).toEqual([long]);
});

test('an id is the same number wherever it is', () => {
    const given = new Given(new Ids(4, 5, 1001), ['7777']);
    const cases: [string, string][] = [
        ['/a/5555/b/44444', '/a/1001/b/1002'],
        ['44444 5555 333 666666', '1002 1001 333 666666'],
        ['7777', '7777'],
        ['%205555%2', '%201001%2'],
        ['%e2%805555%e55555', '%e2%801001%e51001'],
        ['%x5555', '%x1001'],
        ['%1é', '%1é'],
        ['%5', '%5'],
        ['8888', '1003'],
        ['none', 'none'],
        ['', ''],
    ];
    for (const [text, renumbered] of cases) {
        expect(given.renumbered(text), text).toBe(renumbered);
    }
    const ids = new Ids(1, 2, 7);
    expect([ids.shortest, ids.longest, ids.first]).toEqual([1, 2, 7]);
    expect(new Given(ids, []).renumbered('%1é 9')).toBe('%7é 8');
    expect(new Given(ids, []).renumbered(`%1${at(0x1f600)}`)).toBe(`%7${at(0x1f600)}`);
});

test('an address has no login and no fragment, and a request is shown without credentials', () => {
    const cases: [string, string][] = [
        ['https://a.example', 'https://a.example'],
        ['https://u:p@w@a.example/@me?x=@#top', 'https://a.example/@me?x=@'],
        ['https://u@a.example?q=/', 'https://a.example?q=/'],
        ['/relative', '/relative'],
        ['/relative#top', '/relative'],
    ];
    for (const [url, written] of cases) {
        expect(address(url)).toBe(written);
    }
    const request = askedWith(asked('https://u:hunter2@a.example/'), { method: 'PUT' });
    expect(shown(request)).toBe('PUT https://[REDACTED]@a.example/');
});

test('a recording replaces a file only where the exchanges differ', () => {
    const one = exchange(asked('https://api.example/'), answered(200, ''));
    const written: Recording = { recordedAt: new Date(0), exchanges: [{ ...one, latencyMs: 3 }] };
    const same: Recording = { exchanges: [{ ...one, latencyMs: 4 }] };
    expect(over(same, written)).toBe(written);
    const two: Recording = { exchanges: [one, one] };
    const second: Recording = {
        exchanges: [one, exchange(asked('https://api.example/'), answered(404, ''))],
    };
    expect(over(second, two)).toBe(second);
    for (const other of [
        [exchange(asked('https://api.example/'), answered(404, ''))],
        [one, one],
        [],
        [{ ...one, answer: 'broken' as const }],
        [exchange(askedWith(asked('https://api.example/'), { method: 'POST' }), answered(200, ''))],
        [exchange(asked('https://api.example/x'), answered(200, ''))],
        [exchange(asked('https://api.example/'), answered(200, 'a'))],
        [
            exchange(
                asked('https://api.example/'),
                answeredWith(answered(200, ''), { headers: [['A', 'b']] }),
            ),
        ],
        [
            exchange(
                asked('https://api.example/'),
                answeredWith(answered(200, ''), { body: { omitted: 'secret' } }),
            ),
        ],
        [
            exchange(
                asked('https://api.example/'),
                answeredWith(answered(200, ''), { body: new Held(new Uint8Array(), true) }),
            ),
        ],
    ]) {
        expect(over({ exchanges: other }, written).exchanges).toBe(other);
    }
    const left = exchange(
        asked('https://api.example/'),
        answeredWith(answered(200, ''), { body: { omitted: 'secret' } }),
    );
    expect(sameExchange(left, left)).toBe(true);
    expect(
        sameExchange(left, {
            ...left,
            answer: answeredWith(answered(200, ''), { body: { omitted: 'too_long' } }),
        }),
    ).toBe(false);
    const failed = { ...one, answer: 'broken' as const };
    expect(sameExchange(failed, failed)).toBe(true);
    expect(sameExchange(failed, { ...one, answer: 'refused' })).toBe(false);
});
