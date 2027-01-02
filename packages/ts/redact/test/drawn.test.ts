// Markers drawn from the value they stand for, and what a scan says of a secret without showing it.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { MOST_ESCAPE_BYTES, MOST_PER_BYTE } from '../src/decoded.ts';
import { DRAWN, DRAWN_LENGTH, MarkerKey, drawnAt } from '../src/drawn.ts';
import { type Options, type Report, Redactor, RuleError, shapes } from '../src/index.ts';
import { thrown } from '../../tools/thrown.ts';
import { chunks, joined, known, streamed, together, utf8, whole } from './texts.ts';

/** The key of these tests and of the vectors. */
const KEY = 'a key for tests, and for no log!!';

const drawn = (value: string, key = KEY): string => new MarkerKey(key).marker(utf8(value));

const drawing = (options: Options = {}): Redactor => new Redactor({ markerKey: KEY, ...options });

/**
 * `text` redacted, checked to be redacted once however often it is, and to come out of a stream the
 * same a byte at a time and cut anywhere.
 */
function once(redactor: Redactor, text: string): string {
    const answer = whole(redactor, text);
    const [written] = answer;
    expect(whole(redactor, written)).toEqual([written, {}]);
    const bytes = utf8(text);
    for (let cut = 0; cut <= bytes.length; cut++) {
        const pieces = [bytes.subarray(0, cut), bytes.subarray(cut)];
        expect(streamed(redactor.stream(), pieces), `cut at ${cut}`).toEqual(answer);
    }
    expect(streamed(redactor.stream(), chunks(bytes, 1))).toEqual(answer);
    return written;
}

test('a marker is drawn from the value and the key', () => {
    expect(drawn('hunter2')).toBe('[REDACTED:~d1c32dd6]');
    expect(drawn('swordfish')).toBe('[REDACTED:~1d03eece]');
    expect(drawn('')).toBe('[REDACTED:~e47f2a46]');
    expect(drawn('hunter2')).toHaveLength(DRAWN_LENGTH);
});

test.each([
    [32, '[REDACTED:~c21bb2c9]'],
    [64, '[REDACTED:~3400f2a3]'],
    [100, '[REDACTED:~c9e37b3f]'],
])('a key of %i bytes is read as an HMAC reads one', (length, marker) => {
    expect(drawn('hunter2', 'k'.repeat(length))).toBe(marker);
});

test('a scheme before a value is no part of it', () => {
    for (const value of ['Bearer hunter2', 'BASIC  hunter2', 'dpop \thunter2']) {
        expect(drawn(value), value).toBe(drawn('hunter2'));
    }
    for (const value of ['hunter2 ', 'word hunter2', 'Bearer', 'Bearer-hunter2']) {
        expect([drawn('hunter2'), drawn('')], value).not.toContain(drawn(value));
    }
});

test('a key is as long as the hash or longer, and shows nothing', () => {
    for (const markerKey of ['', 'k'.repeat(31)]) {
        const error = thrown(() => new Redactor({ markerKey }));
        expect(error).toBeInstanceOf(RuleError);
        expect(error).toMatchObject({
            kind: 'marker_key',
            message: 'the key markers are drawn with is shorter than 32 bytes',
        });
    }
    // Bytes of UTF-8, and not characters.
    expect(new Redactor({ markerKey: 'é'.repeat(16) }).text('token=a')).toContain(DRAWN);
    for (const shown of [new MarkerKey(KEY), drawing()]) {
        expect(inspect(shown, { showHidden: true })).not.toContain('a key for');
        expect(JSON.stringify(shown)).not.toContain('a key for');
    }
});

test('a drawn marker is told from what looks like one', () => {
    expect(drawnAt(utf8('a [REDACTED:~0189abef] b'), 2)).toEqual([2, 22]);
    expect(drawnAt(utf8('[REDACTED:~0189abef]'), 0)).toEqual([0, 20]);
    for (const text of [
        '[REDACTED:~0189abef',
        '[REDACTED:~0189abe]',
        '[REDACTED:~0189abefa]',
        '[REDACTED:~0189ABEF]',
        '[REDACTED:~0189abeg]',
        '[REDACTED:-0189abef]',
        'x[REDACTED:~0189abef]',
        '[REDACTED]',
        '',
    ]) {
        expect(drawnAt(utf8(text), 0), text).toBeUndefined();
    }
});

test('one secret has one marker whatever rule takes it and wherever it stands', () => {
    const acme = drawing({ shapes: [{ name: 'acme', pattern: 'acme_[a-z]{8}' }] });
    const marker = drawn('acme_abcdefgh');
    expect(
        once(
            acme,
            '?token=acme_abcdefgh&x=1\nAuthorization: Bearer acme_abcdefgh\nit is acme_abcdefgh',
        ),
    ).toBe(`?token=${marker}&x=1\nAuthorization: ${marker}\nit is ${marker}`);
    expect(once(acme, 'password=hunter2 password=swordfish')).toBe(
        `password=${drawn('hunter2')} password=${drawn('swordfish')}`,
    );
    // A number keeps the quotes its marker is written between, and is drawn from without them.
    expect(once(acme, '{"secret":1234}')).toBe(`{"secret":"${drawn('1234')}"}`);
    expect(acme.taken('{"secret":1234} password=hunter2').map((secret) => secret.expose())).toEqual(
        ['1234', 'hunter2'],
    );
});

test('a document has the markers its text has, and the marker for what is no text', () => {
    const redactor = drawing();
    const marker = drawn('hunter2');
    const report: Report = new Map();
    const written = redactor.value(
        {
            password: 'hunter2',
            authorization: 'Bearer hunter2',
            note: 'password=hunter2',
            secret: 1234,
            client_secret: ['hunter2'],
        },
        report,
    );
    expect(written).toEqual({
        password: marker,
        authorization: marker,
        note: `password=${marker}`,
        secret: '[REDACTED]',
        client_secret: '[REDACTED]',
    });
    expect(Array.from(report.values()).reduce((sum, times) => sum + times, 0)).toBe(5);
    const again: Report = new Map();
    expect(redactor.value(written, again)).toEqual(written);
    expect(again.size).toBe(0);
});

test('a text that is more than a marker is drawn from in a document', () => {
    const more = `${drawn('hunter2')}x`;
    expect(drawing().value({ password: more })).toEqual({ password: drawn(more) });
    // As long as one, and none.
    const long = 'x'.repeat(DRAWN_LENGTH);
    expect(drawing().value({ password: long })).toEqual({ password: drawn(long) });
    // Without a key, a drawn marker is a text as any other is.
    const report: Report = new Map();
    expect(new Redactor().value({ password: drawn('hunter2') }, report)).toEqual({
        password: '[REDACTED]',
    });
    expect(Object.fromEntries(report)).toEqual({ 'key:password': 1 });
});

test('a named value is written by its name and any other is drawn', () => {
    const redactor = drawing({
        namedKnown: true,
        known: [{ value: 'hunter2', name: 'DB' }, { value: 'swordfish' }],
    });
    expect(once(redactor, 'hunter2 swordfish token=abc [REDACTED:DB]')).toBe(
        `[REDACTED:DB] ${drawn('swordfish')} token=${drawn('abc')} [REDACTED:DB]`,
    );
});

test('a drawn marker is a wall beside the named ones', () => {
    // Its digits hold the value of no name.
    const marker = drawn('hunter2');
    const redactor = drawing({
        namedKnown: true,
        known: [{ value: 'swordfish', name: 'DB' }, { value: marker.slice(12, 16) }],
    });
    expect(once(redactor, `x ${marker} y`)).toBe(`x ${marker} y`);
});

test('a drawn marker is a wall, whichever key drew it and whatever the marker is', () => {
    const elsewhere = drawn('hunter2', 'k'.repeat(32));
    const text = `password=${elsewhere} [REDACTED:~0] (gone) token=abc`;
    expect(once(drawing({ marker: '(gone)' }), text)).toBe(
        `password=${elsewhere} [REDACTED:~0] (gone) token=${drawn('abc')}`,
    );
    // Without a key to draw with, it is a value under a key.
    expect(new Redactor().text(`password=${elsewhere}`)).toBe('password=[REDACTED]');
});

test('a marker is drawn from the longest taken where it starts', () => {
    // What follows is enough for a stream to let go of what is before it.
    const after = ' '.repeat(40);
    for (const [values, value] of [
        [['abcd', 'cdef'], 'abcd'],
        [['abc', 'abcdef'], 'abcdef'],
        [['abcdef', 'abc'], 'abcdef'],
        [['abcdef', 'cd'], 'abcdef'],
    ] as const) {
        const redactor = drawing({ keys: {}, shapes: [], known: known(...values) });
        expect(once(redactor, `x abcdef${after}`), values.join()).toBe(`x ${drawn(value)}${after}`);
    }
});

test('a drawn marker cut by a buffer is left', () => {
    // The known value is in the marker, which is a wall all the same.
    const marker = drawn('hunter2');
    const within = marker.slice(12, 16);
    const redactor = drawing({ keys: {}, shapes: [], known: known(within) });
    const after = ' '.repeat(40);
    expect(once(redactor, `x ${marker} y ${within} ${after}`)).toBe(
        `x ${marker} y ${drawn(within)} ${after}`,
    );
});

test('what is held back leaves room for a drawn marker only where markers are drawn', () => {
    const held = (options: Options) => {
        const stream = new Redactor({
            marker: '[X]',
            keys: {},
            shapes: [],
            known: known('ab'),
            ...options,
        }).stream();
        return 60 - together([stream.push(utf8('x'.repeat(60)))]).length;
    };
    // Read by its bytes, `ab` may be escaped as long as this, and an escape cut there is read whole.
    const escaped = 2 * MOST_PER_BYTE + MOST_ESCAPE_BYTES;
    expect(held({})).toBe(escaped + 3);
    expect(held({ markerKey: KEY })).toBe(escaped + DRAWN_LENGTH);
});

test('a private key that goes on past its line is written as the marker', () => {
    const redactor = drawing();
    const begins = joined('-----BEGIN RSA PRIV<>ATE KEY-----');
    const ends = joined('-----END RSA PRIV<>ATE KEY-----');
    const body = 'bm90IGEgcmVhbCBrZXkgYnV0IG1hZGUgdXA=';
    const all = String.raw`${begins}\n${body}\n${ends}`;
    for (const text of [
        `${begins}\n${body}\n${ends}\n`,
        `private_key=${begins}`,
        `${begins}\n`,
        begins,
    ]) {
        const written = once(redactor, text);
        expect(written).toContain('[REDACTED]');
        expect(written).not.toContain(DRAWN);
    }
    // Nor is one drawn where a rule of the caller's takes as much.
    const own = { name: 'own', pattern: '-----BEGIN[A-Z -]+' };
    for (const both of [
        [...shapes, own],
        [own, ...shapes],
    ]) {
        expect(once(drawing({ shapes: both }), begins)).toBe('[REDACTED]');
    }
    // One that is whole on its line is a value like any other, and so is the first of two.
    expect(once(redactor, all)).toBe(drawn(all));
    expect(once(redactor, `${all} ${begins}\n${body}\n`)).toBe(`${drawn(all)} [REDACTED]`);
});

test('a line too long to read is written as the marker', () => {
    const stream = drawing().stream({ longestLine: 12 });
    expect(streamed(stream, [utf8('password=hunter2\ntoken=abc\n')])[0]).toBe(
        `[REDACTED]\ntoken=${drawn('abc')}\n`,
    );
    // Nor is one drawn where the line comes after one that was read.
    const later = drawing().stream({ longestLine: 12 });
    expect(streamed(later, [utf8('ok\npassword=hunter2\ntoken=abc\n')])[0]).toBe(
        `ok\n[REDACTED]\ntoken=${drawn('abc')}\n`,
    );
});

test('a line left after the last reading is written as the marker', () => {
    const redactor = drawing({ keys: {}, shapes: [{ name: 'end', pattern: 'x$' }] });
    expect(once(redactor, `a${'x'.repeat(9)}`)).toBe('[REDACTED]');
    expect(once(redactor, 'axx')).toBe(`a${drawn('x')}${drawn('x')}`);
});

test('a redactor that hands a value draws the others', () => {
    expect(once(drawing().handing(['abc']), 'token=abc token=hunter2')).toBe(
        `token=abc token=${drawn('hunter2')}`,
    );
});

test('a scan says which rule found a secret and where', () => {
    const redactor = new Redactor({
        shapes: [{ name: 'acme', pattern: 'acme_[a-z]{8}' }],
        known: [{ value: 'hunter2', name: 'SMTP_PASSWORD' }, { value: 'swordfish' }],
    });
    // Bytes, and lines as an editor counts them: `\r\n` is one end.
    const text = 'é hunter2\r\n?token=abc&x=1\racme_abcdefgh [REDACTED]\nswordfish';
    expect(redactor.scan(text)).toEqual([
        { rule: 'known:SMTP_PASSWORD', offset: 3, line: 1 },
        { rule: 'key:token', offset: 19, line: 2 },
        { rule: 'shape:acme', offset: 27, line: 3 },
        { rule: 'known', offset: 52, line: 4 },
    ]);
    expect(redactor.scan('an ordinary line [REDACTED]')).toEqual([]);
    // A secret that begins between the two halves of a line's end is on the line that ends there.
    const across = new Redactor({ known: known('\nfoo'), keys: {}, shapes: [] });
    expect(across.scan('a\r\nfoo\r\nfoo')).toEqual([
        { rule: 'known', offset: 2, line: 1 },
        { rule: 'known', offset: 7, line: 2 },
    ]);
});

test('a secret is of the rule its marker counts for, and placed in the text as it was given', () => {
    const redactor = new Redactor({ known: known('hunter2') });
    expect(redactor.scan('password=hunter2')).toEqual([{ rule: 'known', offset: 9, line: 1 }]);
    expect(redactor.scan('password=xhunter2')).toEqual([
        { rule: 'key:password', offset: 9, line: 1 },
    ]);
    const end = new Redactor({ keys: {}, shapes: [{ name: 'end', pattern: 'x$' }] });
    expect(end.scan('ok\naxx\nok')).toEqual([
        { rule: 'shape:end', offset: 4, line: 2 },
        { rule: 'shape:end', offset: 5, line: 2 },
    ]);
});
