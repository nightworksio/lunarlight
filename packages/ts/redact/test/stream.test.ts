import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';
import { chunks, joined, known, streamed, together, utf8, whole } from './texts.ts';

test('a credential is removed wherever the text is cut', () => {
    const redactor = new Redactor({ known: known('one\ntwo\nthree', 'hunter2') });
    const text = joined(
        'started\r\nAuthorization: Bea<>rer abcdef, then\n' +
            'één hunter2 one\ntwo\nthree db://u:p@h\n[REDACTED] one\ntwo\n' +
            'sk_te<>st_n0tAr3alK3yF0rAny last',
    );
    const expected = whole(redactor, text);
    for (let size = 1; size < text.length; size++) {
        expect(streamed(redactor.stream(), chunks(utf8(text), size)), `by ${size}`).toEqual(
            expected,
        );
    }
});

test('with known values alone only their length is held back', () => {
    const only = { marker: '[X]', shapes: [], keys: {}, known: known('abcd') };
    const stream = new Redactor(only).stream();
    const push = (text: string) => together([stream.push(utf8(text))]);
    expect(push('0123456ab')).toBe('01');
    expect(push('cd')).toBe('23');
    // The marker is written when the value's start is let go of, and once.
    expect(push('01234')).toBe('456[X]');
    expect(together([stream.finish()])).toBe('01234');
});

test('with shapes a line is held until it ends', () => {
    const stream = new Redactor().stream();
    const push = (text: string) => together([stream.push(utf8(text))]);
    expect([push('one\ntwo'), push(' three'), push('\n')]).toEqual(['one\n', '', 'two three\n']);
    expect(stream.finish()).toHaveLength(0);
});

test('a line too long to read whole becomes one marker however it is cut', () => {
    const redactor = new Redactor({ marker: '[X]', known: known('ab\ncd') });
    // A known value may start within such a line, and end after it.
    for (const [text, expected, reported] of [
        ['12345678', '12345678', 0],
        ['123456789', '[X]', 1],
        ['ok\n123456789\nok', 'ok\n[X]\nok', 1],
        ['123456789ab\ncd ok\n', '[X] ok\n', 1],
        ['123456789012345678901234567890\n\n1', '[X]\n\n1', 1],
        ['ab\ncd56789012345\nok', '[X]\nok', 1],
        ['123456789\n123456789', '[X]\n[X]', 2],
        ['[X]456789\nok', '[X]\nok', 1],
    ] as const) {
        for (let size = 1; size <= text.length; size++) {
            const stream = redactor.stream({ longestLine: 8 });
            const [out, report] = streamed(stream, chunks(utf8(text), size));
            const total = Object.values(report).reduce((sum, count) => sum + count, 0);
            expect([out, total], `${text} by ${size}`).toEqual([expected, reported]);
        }
    }
});

test('a line is read whole up to 64 KiB', () => {
    const stream = new Redactor().stream();
    expect(stream.push(utf8('x'.repeat(64 * 1024)))).toHaveLength(0);
    expect(together([stream.push(utf8('x'))])).toBe('[REDACTED]');
    expect(stream.push(utf8('x'.repeat(99)))).toHaveLength(0);
    expect(Object.fromEntries(stream.report)).toEqual({ overlong: 1 });
});

test('a stream that finished can begin again', () => {
    const stream = new Redactor().stream({ longestLine: 3 });
    expect(together([stream.push(utf8('12345'))])).toBe('[REDACTED]');
    expect(stream.finish()).toHaveLength(0);
    expect(together([stream.push(utf8('123\n'))])).toBe('123\n');
});

test('nothing of a private key is held, and what follows a key that never ends is left', () => {
    const stream = new Redactor().stream();
    const push = (text: string) => together([stream.push(utf8(joined(text)))]);
    expect(push('a\n-----BEGIN PRIV<>ATE KEY-----\n')).toBe('a\n[REDACTED]');
    for (let line = 0; line < 50; line++) {
        expect(push('QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=\n')).toBe('');
    }
    expect(push('the log goes on\n')).toBe('the log goes on\n');
    expect(push('-----BEGIN PRIV<>ATE KEY-----\n')).toBe('[REDACTED]');
    expect(stream.finish()).toHaveLength(0);
    expect(push('another\n')).toBe('another\n');
});

test('a private key that begins in a line too long is followed wherever it is cut', () => {
    const redactor = new Redactor();
    const body = 'QUJD'.repeat(16);
    const before = 'x '.repeat(60);
    const after = 'y '.repeat(60);
    const begin = joined('-----BEGIN RSA PRIV<>ATE KEY-----');
    const end = joined('-----END RSA PRIV<>ATE KEY-----');
    for (const [text, expected] of [
        [`a\n${before}${begin}\n${body}\nQUI=\n${end}\nb c`, 'a\n[REDACTED]\nb c'],
        [`${before}${begin}${after}\r\n${body}\r\n${end}\r\nb c`, '[REDACTED]\r\nb c'],
        [`${before}${begin}\n1 w ${body}\n1 w QUI=\n1 w ${end}\nb c`, '[REDACTED]\nb c'],
        [`${before}${begin} [REDACTED] ${after}\n${body}\nb c`, '[REDACTED]b c'],
        [`${before}${begin}${body}${end}${after}\nword\n`, '[REDACTED]\nword\n'],
    ] as const) {
        for (const size of [1, 2, 3, 7, 22, 64, 99, 100, 101, 130, 999]) {
            const stream = redactor.stream({ longestLine: 100 });
            const [out, report] = streamed(stream, chunks(utf8(text), size));
            expect([out, Object.values(report)], `${text} by ${size}`).toEqual([expected, [1]]);
        }
    }
});

test('without the shape no private key is followed', () => {
    const text = joined('12345678 -----BEGIN PRIV<>ATE KEY-----\nQUJD\n');
    const stream = new Redactor({ shapes: [] }).stream({ longestLine: 8 });
    expect(streamed(stream, [utf8(text)])[0]).toBe('[REDACTED]\nQUJD\n');
});
