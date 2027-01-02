import { expect, test, vi } from 'vitest';

import { MOST_EDGE_BYTES, MOST_RUN } from '../src/block.ts';
import { Redactor, shapes } from '../src/index.ts';
import { MOST_HELD_BYTES, MOST_READINGS, Rules } from '../src/rules.ts';
import { Spared } from '../src/spared.ts';
import { Compiled } from '../src/shape.ts';
import { chunks, joined, known, streamed, together, utf8, whole } from './texts.ts';

/** Rules that spare nothing. */
const unspared = new Spared(undefined, []);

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

/**
 * A known value may be escaped, which writes a byte in as many as six, and an escape is read whole:
 * so much is held, and no more.
 */
test('with known values alone only their escaped length is held back', () => {
    const only = { marker: '[X]', shapes: [], keys: {}, known: known('abcd') };
    const reach = 4 * 6 + 12 + 3;
    const stream = new Redactor(only).stream();
    const push = (text: string) => together([stream.push(utf8(text))]);
    expect(push(`${'x'.repeat(reach + 2)}ab`)).toBe('xxxx');
    expect(push('cd')).toBe('xx');
    // The marker is written when the value's start is let go of, and once.
    expect(push('y'.repeat(reach + 1))).toBe(`${'x'.repeat(reach - 4)}[X]y`);
    expect(together([stream.finish()])).toBe('y'.repeat(reach));
    // An escape that the reach ends within is held whole.
    const escaped = new Redactor(only).stream();
    expect(together([escaped.push(utf8(`x%61${'x'.repeat(reach - 2)}`))])).toBe('x');
    // A marker that is there is let go of whole, and what follows it with it at the end.
    const marked = new Redactor(only).stream();
    expect(streamed(marked, [utf8('x[X'), utf8(']\n')])).toEqual(['x[X]\n', {}]);
});

test('with shapes a line is held until it ends', () => {
    const stream = new Redactor().stream();
    const push = (text: string) => together([stream.push(utf8(text))]);
    expect([push('one\ntwo'), push(' three'), push('\n')]).toEqual(['one\n', '', 'two three\n']);
    expect(stream.finish()).toHaveLength(0);
    // A marker that begins the line held is let go of with that line.
    const marked = new Redactor({ marker: '[X]' }).stream();
    const pushed = (text: string) => together([marked.push(utf8(text))]);
    expect([pushed('a\n[X]'), pushed('b\n')]).toEqual(['a\n', '[X]b\n']);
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

test('a value below its key is removed to its last line, however many and however it arrives', () => {
    const redactor = new Redactor();
    for (const lines of [1, 32, 33, 64, 65, 300]) {
        const block = '    word\n'.repeat(lines);
        const marked = '    [REDACTED]\n'.repeat(lines);
        // The first line that is no further from the margin than the key is shown, and what is
        // under it. A blank line ends nothing.
        const after = '  next: shown\n    shown\n';
        const text = `a:\n  token: |\n${block}\n  \r\n${block}${after}`;
        const expected = [
            `a:\n  token: |\n${marked}\n  \r\n${marked}${after}`,
            { 'key:token': 2 * lines },
        ];
        expect(whole(redactor, text), String(lines)).toEqual(expected);
        for (const size of [1, 2, 7, 64, 1000]) {
            const answer = streamed(redactor.stream(), chunks(utf8(text), size));
            expect(answer, `${lines} by ${size}`).toEqual(expected);
        }
    }
});

test('a value below its key goes on after a line too long, wherever it is cut', () => {
    const redactor = new Redactor();
    const text = `token: |\n  a\n  ${'x'.repeat(400)}\n  b\nnext: 1`;
    for (let size = 1; size <= text.length; size++) {
        const stream = redactor.stream({ longestLine: 20 });
        expect(streamed(stream, chunks(utf8(text), size)), `by ${size}`).toEqual([
            'token: |\n  [REDACTED]\n[REDACTED]\n  [REDACTED]\nnext: 1',
            { 'key:token': 2, overlong: 1 },
        ]);
    }
});

test('a line written on one of a value below its key is of it, as when the text is read again', () => {
    const redactor = new Redactor({ known: known('one\ntwo', 'next', 'x\n\n\ny') });
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    for (const [text, expected] of [
        ['token: |\n  a one\ntwo c\n  b\nlast: 1', 'token: |\n  [REDACTED]\n  [REDACTED]\nlast: 1'],
        ['token: |\n  a x\n\n\ny\n  b\nlast: 1', 'token: |\n  [REDACTED]\n  [REDACTED]\nlast: 1'],
        [
            `token: |\n  ${begin}\n  QUJD\nb c\n  d\nlast: 1`,
            'token: |\n  [REDACTED][REDACTED]\n  [REDACTED]\nlast: 1',
        ],
        // One that a match begins on is where it began.
        ['token: |\n  a\nnext: 1\n  b', 'token: |\n  [REDACTED]\n[REDACTED]: 1\n  b'],
        ['a one\ntwo\ntoken: |\n  a\nlast: 1', 'a [REDACTED]\ntoken: |\n  [REDACTED]\nlast: 1'],
    ] as const) {
        const once = whole(redactor, text);
        expect(once[0]).toBe(expected);
        expect(redactor.text(expected), text).toBe(expected);
        for (let size = 1; size <= text.length; size++) {
            const answer = streamed(redactor.stream(), chunks(utf8(text), size));
            expect(answer, `${text} by ${size}`).toEqual(once);
        }
    }
});

test('a stream that finished can begin again', () => {
    const stream = new Redactor().stream({ longestLine: 3 });
    expect(together([stream.push(utf8('12345'))])).toBe('[REDACTED]');
    expect(stream.finish()).toHaveLength(0);
    expect(together([stream.push(utf8('123\n'))])).toBe('123\n');
    // A key that only a reading after the first found is not open in the next text.
    const again = new Redactor({ known: known('abab') }).stream();
    const key = utf8(joined('ababMIIEvQIB<>ADANBgkqhki\n'));
    expect(together([again.push(key)])).toBe('[REDACTED][REDACTED]');
    expect(again.finish()).toHaveLength(0);
    expect(together([again.push(utf8('EvQ\n'))])).toBe('EvQ\n');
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

test('the lines of a body are held until one that is not', () => {
    const full = `${'QUJD'.repeat(16)}\n`;
    const stream = new Redactor().stream();
    const push = (text: string) => together([stream.push(utf8(joined(text)))]);
    expect(push('a b\n')).toBe('a b\n');
    for (let line = 0; line < MOST_RUN; line++) {
        expect(push(full)).toBe('');
    }
    expect(push(full)).toBe(full);
    // Any line that ends in a word may be the short last line of a body.
    expect(push('the log goes on\n')).toBe(full);
    expect(push('and on.\n')).toBe(`${full.repeat(MOST_RUN - 1)}the log goes on\nand on.\n`);
    const again = new Redactor().stream();
    expect(together([again.push(utf8(full))])).toBe('');
    const end = utf8(joined('-----END PRIV<>ATE KEY-----\n'));
    expect(together([again.push(end)])).toBe('[REDACTED]\n');
});

test('a stream holds back the lines of a body an end could run back over, and none of a key', () => {
    const rules = new Rules(
        '[X]',
        [],
        [],
        shapes.map((shape) => new Compiled(shape)),
        false,
        unspared,
    );
    const full = 'QUJD'.repeat(16);
    const held = (text: string, open?: { before: number }) =>
        rules.heldBack(utf8(text), text.length, open && { open });
    expect(held(`a b\n${full}\n${full}\nQUI=\n`)).toBe(4);
    expect(held(`a b\n${full}\n`)).toBe(4);
    // A long line of a body is held as a short one is, and so are the lines an end in it runs back
    // over.
    const long = 'QUJD'.repeat(129);
    expect(held(`${full}\n${long}\n${full}\n`)).toBe(0);
    const ending = joined(`-----END PRIV<>ATE KEY----- ${long}`);
    expect(held(`a b\n${full}\n${ending}\n`)).toBe(4);
    // No more bytes of them than MOST_HELD_BYTES are held, and of each line above those, the word
    // stands in for itself.
    const wide = `${'QUJD'.repeat(500)}\n`;
    const text = wide.repeat(40);
    const standIn: [number, number][] = [];
    const lines = Math.floor(MOST_HELD_BYTES / wide.length);
    expect(rules.heldBack(utf8(text), text.length, undefined, undefined, standIn)).toBe(
        (40 - lines) * wide.length,
    );
    const words = Array.from({ length: 40 - lines }, (_, line) => line * wide.length);
    expect(standIn).toEqual(words.map((start) => [start, start + 2000]));
    expect(held(wide.repeat(lines))).toBe(0);
    // Exactly as many bytes are held, and a byte more is not.
    const even = `${'QUJD'.repeat(512).slice(1)}\n`;
    const most = even.repeat(MOST_HELD_BYTES / even.length);
    const stoodIn = (body: string): [number, [number, number][]] => {
        const words: [number, number][] = [];
        const to = rules.heldBack(utf8(body), body.length, undefined, undefined, words);
        return [to, words];
    };
    expect(stoodIn(most)).toEqual([0, []]);
    expect(stoodIn(`Q${most}`)).toEqual([even.length + 1, [[0, even.length]]]);
    expect(held('a b\nQUI=\n')).toBe(9);
    expect(held(`a b\nQUI=\n${full}\n`)).toBe(9);
    expect(held(`a b\n${full}\nQUI=\n${full}\n`)).toBe(74);
    expect(held(`1 w ${full}\n`)).toBe(0);
    expect(held(`${full}\n`.repeat(MOST_RUN + 1))).toBe(full.length + 1);
    // The end of a word may be of a body, once what is before it is taken, and then nothing above it
    // is. A quote written around what was taken is of the word too.
    expect(held(`a b\n-[X]${full}\n`)).toBe(4);
    expect(held(`a b\n[X]-${full}\n`)).toBe(4);
    expect(held(`a b\n[X]${full} -\n`)).toBe(74);
    expect(held(`-${full}\n`)).toBe(0);
    expect(held(`a b\n${full}\nx-${full}\n`)).toBe(69);
    expect(held(`x-${full.slice(0, 39)}\n`)).toBe(0);
    expect(held(`x-${full.slice(0, 38)}\n`)).toBe(41);
    expect(held(`a ${full.slice(0, 39)}\n`)).toBe(42);
    // An end that is held runs back over lines above it, as many as one end does and the nearest of
    // them short, and what is held is no more than twice that.
    const end = joined('-----END PRIV<>ATE KEY-----');
    const ended = `${end}[X]${full}\n`;
    expect(held(`a b\n${full}\nQUI=\n${ended}`)).toBe(4);
    expect(held(`a b\n${full}\n${end} next ${full}\n`)).toBe(4);
    expect(held(`a b\n${full}\n${end} QUI=\n${full}\n`)).toBe(100);
    const many = `${full}\n`.repeat(MOST_RUN);
    expect(held(`a b\n${many}${ended}`)).toBe(4);
    expect(held(`a b\n${full}\n${many}${ended}`)).toBe(69);
    expect(held(ended.repeat(2 * MOST_RUN + 1))).toBe(ended.length);
    // The lines after a key that begins in a line are its own, but not those an end before it takes.
    const begin = joined(`-----BEGIN PRIV<>ATE KEY-----${full}\n`);
    expect(held(begin)).toBe(begin.length);
    expect(held(`${end}${begin}`)).toBe(0);
    // The lines of a key that is open are its own, and the line that is not one of them may be of
    // another.
    expect(held(`${full}\n${full}\n1 ${full}\n${full}\n`, { before: 0 })).toBe(130);
    expect(held(`${full}\n${full}\n`, { before: 0 })).toBe(130);
    // A key goes on past no marker, and where another begins in it, that one goes on.
    expect(held(`${full}\n${full}[X]${full}\n`, { before: 0 })).toBe(65);
    expect(held(`[X]Version: 1${full}\n${full}\n`, { before: 0 })).toBe(0);
    const bare = joined('MIIEvQIB<>ADANBg') + 'QUJD'.repeat(12);
    expect(held(`${bare}\n`)).toBe(0);
    expect(held(`${bare}",\n${full}\n`, { before: 0 })).toBe(bare.length + 3);
    expect(held(`${bare}\n${full}\n`, { before: 0 })).toBe(bare.length + 66);
    expect(held(`${full}\n${full}\n`, undefined)).toBe(0);
    const none = new Rules('[X]', [], [], [], false, unspared);
    expect(none.heldBack(utf8(`${full}\n`), 65, undefined)).toBe(65);
});

test('a stream holds a body of long lines to a bound, and shows none of it', () => {
    const redactor = new Redactor();
    const line = `${'QUJD'.repeat(500)}\n`;
    const end = joined('-----END PRIV<>ATE KEY-----\n');
    const heldBack = vi.spyOn(Rules.prototype, 'heldBack');
    const stream = redactor.stream();
    const out: Uint8Array[] = [];
    for (let turn = 0; turn < 40; turn++) {
        out.push(stream.push(utf8(line)));
    }
    const held = heldBack.mock.calls.map(([text]) => text.length);
    heldBack.mockRestore();
    expect(Math.max(...held)).toBeGreaterThan(line.length);
    expect(Math.max(...held)).toBeLessThanOrEqual(MOST_HELD_BYTES + line.length);
    // What is let go of before the end arrives is the marker in place of each word.
    const early = Math.ceil(40 - MOST_HELD_BYTES / line.length);
    expect(together(out)).toBe('[REDACTED]\n'.repeat(early));
    out.push(stream.push(utf8(end)), stream.finish());
    expect(together(out)).toBe('[REDACTED]\n'.repeat(early + 1));
    expect(Object.fromEntries(stream.report)).toEqual({ overlong: early, 'shape:private_key': 1 });
    // Where the lines fit, the stream answers as the whole text does.
    const text = line.repeat(30) + end;
    expect(streamed(redactor.stream(), text.split(/(?<=\n)/u).map(utf8))).toEqual(
        whole(redactor, text),
    );
});

test('a key a later reading finds in lines let go of takes the lines after it', () => {
    // A known value right before the start of a private key hides the key from the first reading,
    // and a later one finds it. The words of its lines that a stream lets go of past what it holds
    // are read by every reading first, so the key goes on over the lines after them, as in the whole
    // text.
    const redactor = new Redactor({ known: known('hunter2') });
    const line = `${'QUJD'.repeat(500)}\n`;
    const text = joined('log hunter2MIIEvQIB<>ADANBgQUJD\n') + line.repeat(40);
    const answer = streamed(redactor.stream(), text.split(/(?<=\n)/u).map(utf8));
    expect(answer[0]).toBe('log [REDACTED][REDACTED]');
    expect(answer).toEqual(whole(redactor, text));
    // A word let go of beside what a rule took is the marker beside its own.
    const beside = `hunter2 ${line}${line.repeat(39)}`;
    const [out, report] = streamed(redactor.stream(), beside.split(/(?<=\n)/u).map(utf8));
    expect(out).toBe(`[REDACTED] [REDACTED]\n${'[REDACTED]\n'.repeat(7)}${line.repeat(32)}`);
    expect(report).toEqual({ known: 1, overlong: 8 });
    // And at the start of a word, within one and at its end, with all the words at once.
    const body = 'QUJD'.repeat(499);
    const inner = `${line}hunter2${body}\nQUJDhunter2${body}\n${body}hunter2\n${line.repeat(36)}`;
    const [split, parts] = streamed(redactor.stream(), [utf8(inner)]);
    const marked = '[REDACTED]\n[REDACTED][REDACTED]\n[REDACTED][REDACTED][REDACTED]\n';
    const ends = `[REDACTED][REDACTED]\n${'[REDACTED]\n'.repeat(4)}`;
    expect(split).toBe(`${marked}${ends}${line.repeat(32)}`);
    expect(parts).toEqual({ known: 3, overlong: 9 });
    // And so is one after where the key ends, in what a later reading starts to write past it.
    const key = joined('log hunter2MIIEvQIB<>ADANBgQUJD\n');
    const rest = joined('-----END PRIV<>ATE KEY-----\n') + line.repeat(40);
    const [after, counted] = streamed(redactor.stream(), [utf8(key), utf8(rest)]);
    expect(after).toBe(`log [REDACTED][REDACTED]\n${'[REDACTED]\n'.repeat(8)}${line.repeat(32)}`);
    expect(counted).toEqual({ known: 1, overlong: 8, 'shape:private_key': 1 });
});

test('an end runs back over what is let go of, and over none of it past a marker', () => {
    const rules = new Rules(
        '[X]',
        [],
        [],
        shapes.map((shape) => new Compiled(shape)),
        false,
        unspared,
    );
    const above = `${'QUJD'.repeat(16)}\n`;
    const end = joined('-----END PRIV<>ATE KEY-----');
    const starts = (below: string) =>
        rules.spans(utf8(above + below), above.length, {}).map(({ start }) => start);
    expect(starts(`${end}\n`)).toEqual([0]);
    // The marker is where the lines after `above` begin, and nothing past it is read for them.
    expect(starts(`[X]${end}\n`)).toEqual([]);
});

test('the lines of a body are read back once, and not again for each piece after them', () => {
    const heldBack = vi.spyOn(Rules.prototype, 'heldBack');
    const stream = new Redactor().stream();
    for (const piece of [`${'QUJD'.repeat(16)}\n`, 'a', ' ', 'b']) {
        expect(stream.push(utf8(piece))).toHaveLength(0);
    }
    expect(heldBack).toHaveBeenCalledTimes(1);
    heldBack.mockRestore();
});

test('the longest line is a whole number of bytes that fits in 32 bits', () => {
    const redactor = new Redactor({ marker: '[X]' });
    const answered = (longestLine: number | null | undefined, text: string) =>
        streamed(redactor.stream({ longestLine }), [utf8(text)])[0];
    // Eight bytes are read whole and nine are not, whatever follows the point.
    for (const longest of [8, 8.2, 8.9, 2 ** 32 + 8]) {
        expect(answered(longest, '12345678\n123456789')).toBe('12345678\n[X]');
    }
    // What is no number is nothing, and then every line that holds anything is too long.
    for (const longest of [0, 0.9, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 32]) {
        expect(answered(longest, '1\n\n2')).toBe('[X]\n\n[X]');
    }
    // Below nothing is no length, and is refused rather than read as the most there is.
    for (const longest of [-1, -0.5, Number.NEGATIVE_INFINITY]) {
        expect(() => redactor.stream({ longestLine: longest })).toThrow(
            new RangeError(
                `a stream reads lines of 0 bytes or more whole, and ${String(longest)} is fewer`,
            ),
        );
    }
    // Left out, it is 64 KiB.
    for (const longest of [undefined, null]) {
        expect(answered(longest, '1'.repeat(65_536))).toBe('1'.repeat(65_536));
        expect(answered(longest, '1'.repeat(65_537))).toBe('[X]');
    }
});

test('what nothing is found in is read again once for each letting go', () => {
    // Where a private key can be found, a reading after the first is read only where the one before
    // it changed something or it has a key open. A text with nothing in it, let go of a line at a
    // time, is read again once for each line and once at its end, and not as often as a text can be.
    const reading = vi.spyOn(Rules.prototype, 'reading');
    const stream = new Redactor().stream();
    for (const piece of chunks(utf8('a plain line\n'.repeat(20)), 13)) {
        stream.push(piece);
    }
    stream.finish();
    expect(reading).toHaveBeenCalledTimes(21);
    reading.mockRestore();
});

test('with keys or shapes, a known value is held back for only where it may cross a line', () => {
    const one = new Redactor({ marker: '[X]', known: known('abcdefghijklmnopqrst') }).stream();
    expect(together([one.push(utf8('one\ntwo\n'))])).toBe('one\ntwo\n');
    const across = new Redactor({ marker: '[X]', known: known('ab\ncd') }).stream();
    expect(together([across.push(utf8('xx ab\n'))])).toBe('');
    expect(together([across.push(utf8('cd\n')), across.finish()])).toBe('xx [X]\n');
    // Lines held back for a value that could begin in them are let go of once more text follows,
    // though none of it ends a line.
    const later = new Redactor({ marker: '[X]', known: known('ab\ncd') }).stream();
    expect(together([later.push(utf8('1\n2\n3\n4\n5\n'))])).toBe('1\n');
    expect(together([later.push(utf8('xxxxxxxx'))])).toBe('2\n3\n4\n5\n');
    // A line is let go of with its break, which a value could begin with.
    const first = new Redactor({ marker: '[X]', known: known('ab\ncd') }).stream();
    expect(first.push(utf8('1\nxxxxxxx'))).toHaveLength(0);
});

test('the last reading takes each line in which something starts, wherever it is found', () => {
    const rules = new Rules(
        '[X]',
        known('hunter2', '\nfoo'),
        [],
        shapes.map((shape) => new Compiled(shape)),
        false,
        unspared,
    );
    const last = (text: string) =>
        together([rules.reading(utf8(text), MOST_READINGS, {}, new Map()) ?? new Uint8Array()]);
    expect(last('Authorization: Bearer abcdef\nhunter2\n')).toBe('[X]\n[X]\n');
    // A value that starts with a break starts in the line before it.
    expect(last('a\nfoo\nb')).toBe('[X]\nfoo\nb');
    // A key goes on into what follows the last break, a line of nothing.
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    expect(last(`${begin}\n${'QUJD'.repeat(16)}\n`)).toBe('[X]\n[X]\n[X]');
});

test('a reading that finds nothing but markers answers nothing', () => {
    const rules = new Rules('[X]', [], [], [], false, unspared);
    expect(rules.reading(utf8('a [X] b'), 0, {}, new Map())).toBeUndefined();
    expect(rules.reading(utf8(''), 0, {}, new Map())).toBeUndefined();
});

test('a key after a line too long is read the same wherever the text is cut', () => {
    const redactor = new Redactor({ marker: '[X]' });
    const begin = joined('-----BEGIN RSA PRIV<>ATE KEY-----');
    const end = joined('-----END RSA PRIV<>ATE KEY-----');
    const body = 'QUJD'.repeat(16);
    for (const text of [
        `${'x'.repeat(30)}\n${begin}\n${body}\n${end}\nb c`,
        `${'x '.repeat(30)}${begin}\n${body}\n${end}\nok\n${begin}\n${body}\nb c\n`,
    ]) {
        const once = streamed(redactor.stream({ longestLine: 20 }), [utf8(text)]);
        for (let size = 1; size < text.length; size++) {
            const stream = redactor.stream({ longestLine: 20 });
            expect(streamed(stream, chunks(utf8(text), size)), `${text} by ${size}`).toEqual(once);
        }
    }
});

test('a line too long to read is forgotten as it comes, but for what may begin a value', () => {
    const settled = vi.spyOn(Rules.prototype, 'settled');
    const stream = new Redactor({ marker: '[X]' }).stream({ longestLine: 1_000 });
    const out = [stream.push(utf8('ok\n'))];
    const piece = utf8('x'.repeat(50));
    for (let turn = 0; turn < 200; turn++) {
        out.push(stream.push(piece));
    }
    out.push(stream.push(utf8('\nok\n')), stream.finish());
    expect(together(out)).toBe('ok\n[X]\nok\n');
    // Long after the line became too long, what is held is what may begin a value, and a piece.
    const held = settled.mock.calls.slice(-100).map(([text]) => text.length);
    expect(Math.max(...held)).toBeGreaterThanOrEqual(piece.length);
    expect(Math.max(...held)).toBeLessThanOrEqual(MOST_EDGE_BYTES + piece.length);
    settled.mockRestore();
});

test('what is held grows into the room it has, and is copied only when that is full', () => {
    const settled = vi.spyOn(Rules.prototype, 'settled');
    const stream = new Redactor().stream();
    for (const piece of ['a', 'b', 'c', 'd']) {
        stream.push(utf8(piece));
    }
    const [first, second, third, fourth] = settled.mock.calls.map(([text]) => text.buffer);
    // Room for twice what is held: two bytes, then six.
    expect([first === second, second === third, third === fourth]).toEqual([true, false, true]);
    settled.mockRestore();
});

test('a word cut where a line too long is forgotten begins no body', () => {
    const redactor = new Redactor();
    // What is kept of the line starts at the `M`, which the `A` before it keeps from beginning a
    // body in the line as a whole.
    const text = utf8(`${joined('a AMIIEvQIB<>AD ')}${'y'.repeat(MOST_EDGE_BYTES)}\nb c`);
    const stream = () => redactor.stream({ longestLine: 24 });
    expect(streamed(stream(), [text])).toEqual(['[REDACTED]\nb c', { overlong: 1 }]);
    for (let at = 0; at <= text.length; at++) {
        const [out] = streamed(stream(), [text.subarray(0, at), text.subarray(at)]);
        expect(out, `cut at ${at}`).toBe('[REDACTED]\nb c');
    }
    for (let size = 1; size < text.length; size++) {
        const [out] = streamed(stream(), chunks(text, size));
        expect(out, `in pieces of ${size}`).toBe('[REDACTED]\nb c');
    }
});

test('a line too long after one that was cut is read from its start', () => {
    const redactor = new Redactor();
    // The key that begins the second line goes on into the line after it, which only the start of
    // the second line tells. The first ends as no body does, so it is let go of before the second
    // begins.
    const text = utf8(
        joined(
            `${'x'.repeat(100)}.\nMIIEvQIB<>ADANBgkq${'Q'.repeat(60)}\n${'QUJD'.repeat(16)}\nb c`,
        ),
    );
    const stream = () => redactor.stream({ longestLine: 70 });
    const once = streamed(stream(), [text]);
    expect(once[0]).toBe('[REDACTED]\n[REDACTED]b c');
    for (let size = 1; size < text.length; size++) {
        expect(streamed(stream(), chunks(text, size)), `in pieces of ${size}`).toEqual(once);
    }
});

test('where nothing is settled, nothing is held back or answered for', () => {
    const heldBack = vi.spyOn(Rules.prototype, 'heldBack');
    const spans = vi.spyOn(Rules.prototype, 'spans');
    const stream = new Redactor().stream();
    expect(stream.push(utf8('a line'))).toHaveLength(0);
    expect([heldBack.mock.calls.length, spans.mock.calls.length]).toEqual([0, 0]);
    heldBack.mockRestore();
    spans.mockRestore();
});

test('a named marker longer than the marker is held back whole, however the text is cut', () => {
    const name = `hunter2_${'Z'.repeat(40)}`;
    const redactor = new Redactor({
        marker: '[X]',
        shapes: [],
        keys: {},
        known: [{ value: 'hunter2', name }],
        namedKnown: true,
    });
    const wall = `[REDACTED:${name}]`;
    const text = `a ${wall} b hunter2`;
    const expected = whole(redactor, text);
    expect(expected).toEqual([`a ${wall} b ${wall}`, { [`known:${name}`]: 1 }]);
    for (let size = 1; size < text.length; size++) {
        expect(streamed(redactor.stream(), chunks(utf8(text), size)), `by ${size}`).toEqual(
            expected,
        );
    }
});

/** Known values, each a name and what it names. */
const naming = (...values: readonly (readonly [string, string])[]) => ({
    known: values.map(([name, value]) => ({ name, value })),
    namedKnown: true,
});

/** `text` redacted whole, and answered the same however a stream is cut. */
function cutAnywhere(redactor: Redactor, text: string): string {
    const expected = whole(redactor, text);
    const bytes = utf8(text);
    for (let at = 0; at <= bytes.length; at++) {
        const pieces = [bytes.subarray(0, at), bytes.subarray(at)];
        expect(streamed(redactor.stream(), pieces), `cut at ${at}`).toEqual(expected);
    }
    for (let size = 1; size < 40; size++) {
        expect(streamed(redactor.stream(), chunks(bytes, size)), `by ${size}`).toEqual(expected);
    }
    return expected[0];
}

test('a named marker waits for what may start within it', () => {
    const named = naming(['A', 'abcd'], ['B', 'cdef'], ['A', 'dgh'], ['B', 'fij']);
    // Enough after them that a stream lets go of each byte in turn.
    const after = ' '.repeat(60);
    for (const redactor of [
        new Redactor({ ...named, keys: {}, shapes: [] }),
        new Redactor(named),
    ]) {
        for (const [text, expected] of [
            ['abcdef', '[REDACTED]'],
            ['abcd', '[REDACTED:A]'],
            ['abcdgh', '[REDACTED:A]'],
            ['cdefij', '[REDACTED:B]'],
            ['abcdefij', '[REDACTED]'],
            ['abcdabcd', '[REDACTED:A][REDACTED:A]'],
            ['abcdcdef', '[REDACTED:A][REDACTED:B]'],
            ['abcd cdef', '[REDACTED:A] [REDACTED:B]'],
            ['abcdefabcd', '[REDACTED][REDACTED:A]'],
        ] as const) {
            expect(cutAnywhere(redactor, `x ${text}${after}`)).toBe(`x ${expected}${after}`);
            expect(cutAnywhere(redactor, text)).toBe(expected);
        }
    }
});

test('what is before a named marker that waits is let go of, and the marker once it is settled', () => {
    const stream = new Redactor({ ...naming(['A', 'aaaa']), keys: {}, shapes: [] }).stream();
    const push = (text: string) => together([stream.push(utf8(text))]);
    // Held back are the value escaped, the longest escape and the marker that names it.
    const reach = 4 * 6 + 12 + '[REDACTED:A]'.length;
    expect(push('x'.repeat(16))).toBe('');
    expect(push('a'.repeat(reach + 1))).toBe('x'.repeat(16));
    for (let again = 0; again < 40; again++) {
        expect(push('a')).toBe('');
    }
    expect(stream.report.size).toBe(0);
    expect(push(' '.repeat(20)) + together([stream.finish()])).toBe(
        `[REDACTED:A]${' '.repeat(20)}`,
    );
    expect(Object.fromEntries(stream.report)).toEqual({ 'known:A': 1 });
});

test('what is before a named marker that waits across lines is read again before it', () => {
    const redactor = new Redactor({
        ...naming(['A', 'a\nbcd'], ['B', 'cdef']),
        shapes: [
            { name: 'end', pattern: 'z$' },
            { name: 'start', pattern: '^y' },
        ],
    });
    const after = '\nx'.repeat(20);
    for (const [text, expected] of [
        ['a\nbcd', '[REDACTED:A]'],
        ['a\nbcdef', '[REDACTED]'],
        ['ok\nxza\nbcdef yz', 'ok\nx[REDACTED][REDACTED] y[REDACTED]'],
        ['xz a\nbcdy', 'xz [REDACTED:A][REDACTED]'],
    ] as const) {
        expect(cutAnywhere(redactor, text + after), text).toBe(expected + after);
    }
});

test('a name is not settled by a key whose next line is still to come', () => {
    const redactor = new Redactor(naming(['A', 'a\nb'], ['B', 'b'], ['C', 'c\nd']));
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    const after = '\nq'.repeat(30);
    expect(cutAnywhere(redactor, `${begin}a\nb x${after}`)).toBe(`[REDACTED] x${after}`);
    expect(cutAnywhere(redactor, `${begin}c\nd x${after}`)).toBe(`[REDACTED:C] x${after}`);
});

test('a body right after a marker is held until its end may have come', () => {
    const redactor = new Redactor({ known: known('x-', 'cd', '\n~') });
    const body = 'QUJD'.repeat(16);
    const end = joined('-----END PRIV<>ATE KEY-----');
    const after = '\nq'.repeat(60);
    for (const [text, expected] of [
        [`ok\n[REDACTED]${body}\n${end}`, 'ok\n[REDACTED][REDACTED]'],
        [`ok\nx-${body}\n${end}`, 'ok\n[REDACTED][REDACTED]'],
        [`ok\nx-x-cd${body} \n${end}`, `ok\n${'[REDACTED]'.repeat(4)}`],
        [`ok\n~${body}\n${end}`, 'ok[REDACTED][REDACTED]'],
        // The end of one key, and a body of the next right after it.
        [`${body}\nb\n${end}[REDACTED]${body}\n${end}`, '[REDACTED][REDACTED][REDACTED]'],
        [`ok\nx-${body}\nno end`, `ok\n[REDACTED]${body}\nno end`],
    ] as const) {
        expect(cutAnywhere(redactor, text + after), text).toBe(expected + after);
    }
});

test('a body right after what a key or a shape took is held until its end may have come', () => {
    const redactor = new Redactor();
    const body = 'QUJD'.repeat(16);
    const end = joined('-----END PRIV<>ATE KEY-----');
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    const after = '\nq'.repeat(60);
    for (const [text, expected] of [
        [`${body}\n${end}${body}\n${end}`, '[REDACTED][REDACTED]'],
        [`${begin}\n${body}\n${end}${body}\n${end}`, '[REDACTED][REDACTED]'],
        [`${begin}QUJD${end}${body}\nQUI=\n${end}`, '[REDACTED][REDACTED]'],
        // What is glued to a value goes with it, and leaves nothing for a body to begin with.
        [`password="hunter2"${body}\n${end}"`, `password="[REDACTED]"[REDACTED]\n${end}"`],
        [`password="hunter2"${body}\nno end`, 'password="[REDACTED]"[REDACTED]\nno end'],
        // A key that a marker ends, beside a word that would be a header of it.
        [
            `${begin}\n[REDACTED]Authorization: Bearer Version: 1${body}\n${end}`,
            '[REDACTED][REDACTED]Authorization: [REDACTED] [REDACTED]',
        ],
        // And what is glued to a list.
        [`"password":["a"]${body.slice(0, 39)}\n${end}"`, `"password":[REDACTED]\n${end}"`],
    ] as const) {
        expect(cutAnywhere(redactor, text + after), text).toBe(expected + after);
    }
});

test('the lines an end runs back over go with it, though they are let go of before it', () => {
    const redactor = new Redactor();
    const lines = (count: number) => `${'QUJD'.repeat(16)}\n`.repeat(count);
    const end = joined('-----END PRIV<>ATE KEY-----');
    // Two ends with a body after each on its line, and more lines than are held.
    const several = (before: string, after: string) =>
        `ok\n[REDACTED]${lines(MOST_RUN)}${before}${end}${after}${lines(60)}${end}${after}${lines(MOST_RUN - 1)}`;
    expect(redactor.text(several('', '[REDACTED]') + end)).toBe(`ok\n${'[REDACTED]'.repeat(6)}`);
    const worded = `a b c ${'QUJD'.repeat(16)}\n`.repeat(MOST_RUN);
    for (const text of [
        several('', '[REDACTED]'),
        several('', ' next '),
        // An end after a marker runs back over nothing before it.
        several('[REDACTED]', ' next '),
        // An end that as many words stand before runs back past another.
        `ok\n${worded}${end} ${lines(1)}x y z `,
    ]) {
        for (const whole of [text + end, `${text}no.`]) {
            for (const size of [1, 65, 4096]) {
                const [shown] = streamed(redactor.stream(), chunks(utf8(whole), size));
                expect(shown).toBe(redactor.text(whole));
            }
        }
    }
});

test('an end is read with the lines before it only where it is a line the stream reads', () => {
    const redactor = new Redactor();
    const lines = (count: number) => `${'QUJD'.repeat(16)}\n`.repeat(count);
    const end = joined('-----END PRIV<>ATE KEY-----');
    const long = `${end}${' .'.repeat(20)} ${lines(1)}`;
    const text = `ok\n${lines(MOST_RUN)}${long}${lines(60)}${end} ${lines(MOST_RUN)}no.`;
    for (const size of [1, 65, 4096]) {
        const stream = redactor.stream({ longestLine: 100 });
        const [shown] = streamed(stream, chunks(utf8(text), size));
        expect(shown).toBe(`ok\n${lines(MOST_RUN)}[REDACTED]\n[REDACTED] ${lines(MOST_RUN)}no.`);
    }
});

test('a named marker on every line break holds no more than one, and is shown when it is settled', () => {
    const redactor = new Redactor(naming(['A', 'a\nb']));
    const stream = redactor.stream();
    const out = [stream.push(utf8('b a\n'.repeat(8)))];
    for (let line = 0; line < 200; line++) {
        const shown = stream.push(utf8('b a\n'));
        expect(together([shown])).toBe('[REDACTED:A] ');
        out.push(shown);
    }
    out.push(stream.finish());
    expect([together(out), Object.fromEntries(stream.report)]).toEqual(
        whole(redactor, 'b a\n'.repeat(208)),
    );
});

test('what the last reading takes beside a value of several lines is its own side', () => {
    const edges = {
        shapes: [
            { name: 'end', pattern: 'z$' },
            { name: 'start', pattern: '^y' },
        ],
    };
    const after = '\nx'.repeat(20);
    const text = `ok\nzzzzzzzzza\nbcdy${after}`;
    const one = `ok\n[REDACTED]${after}`;
    for (const [redactor, apart] of [
        [
            new Redactor({ ...naming(['A', 'a\nbcd']), ...edges }),
            '[REDACTED][REDACTED:A][REDACTED]',
        ],
        [new Redactor({ known: known('a\nbcd'), ...edges }), '[REDACTED][REDACTED]'],
    ] as const) {
        expect(redactor.text(text)).toBe(one);
        expect(streamed(redactor.stream(), [utf8(text)])[0]).toBe(one);
        expect(streamed(redactor.stream(), chunks(utf8(text), 1))[0]).toBe(`ok\n${apart}${after}`);
    }
});

test('a private key is named by the line it begins on', () => {
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    const body = 'QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=';
    const end = joined('-----END PRIV<>ATE KEY-----');
    const past = `${begin}\n${body}\nlog abcd`;
    const after = 'a line of the log\n'.repeat(12);
    for (const [named, text, expected] of [
        [
            naming(['K', 'QUJDREVG'], ['A', 'abcd'], ['B', 'cdef']),
            `${begin}\n${body}\n${body}\n${end}\nx abcdef y abcd\n`,
            '[REDACTED]\nx [REDACTED] y [REDACTED:A]\n',
        ],
        [
            naming(['P', `${begin}\n${body}`], ['K', 'QUJDREVG']),
            `${begin}\n${body}\n${body}\n${end}\n`,
            '[REDACTED:P]\n',
        ],
        [naming(['P', past], ['B', 'cdef']), `${past}ef\n`, '[REDACTED:P]\n'],
    ] as const) {
        expect(cutAnywhere(new Redactor(named), text + after)).toBe(expected + after);
    }
});

test('a line too long to read is never named, whichever piece it came in', () => {
    const named = naming(['A', 'one\ntwo'], ['N', 'abcd']);
    const long = 'x'.repeat(40);
    for (const [text, expected, reported] of [
        [`ok\nx abcd${long}\nok`, 'ok\n[REDACTED]\nok', { overlong: 1 }],
        [`ok one\ntwo${long}\nok`, 'ok [REDACTED]\nok', { 'known:A': 1 }],
        [`one\ntwo\n${long}\nok`, '[REDACTED:A]\n[REDACTED]\nok', { 'known:A': 1, overlong: 1 }],
    ] as const) {
        const markerKey = 'a key for tests, and for no log!!';
        const drawing = new Redactor({ ...named, markerKey });
        const once = streamed(drawing.stream({ longestLine: 10 }), [utf8(text)]);
        for (let size = 1; size <= text.length; size++) {
            const pieces = chunks(utf8(text), size);
            const stream = new Redactor(named).stream({ longestLine: 10 });
            expect(streamed(stream, pieces), `by ${size}`).toEqual([expected, reported]);
            // What is not named is drawn, where markers are.
            const drawn = drawing.stream({ longestLine: 10 });
            expect(streamed(drawn, pieces), `by ${size}`).toEqual(once);
        }
    }
});

test('a marker that waits is let go of as soon as its line is too long to read', () => {
    const stream = new Redactor(naming(['A', 'one\ntwo'])).stream({ longestLine: 60 });
    const push = (text: string) => together([stream.push(utf8(text))]);
    // What it is of is known where a line ends, so it waits, and nothing before it does.
    expect(push(`ok one\ntwo${'x'.repeat(30)}`)).toBe('ok ');
    expect(push('x'.repeat(40))).toBe('[REDACTED]');
    expect(push('\nok') + together([stream.finish()])).toBe('\nok');
    expect(Object.fromEntries(stream.report)).toEqual({ 'known:A': 1 });
});

test('markers side by side share no text, and each is let go of as soon as it is whole', () => {
    const stream = new Redactor({
        marker: '[X]',
        shapes: [],
        keys: {},
        known: known('abcd'),
    }).stream();
    const text = `[X][X]abcd[X]${'z'.repeat(40)}`;
    const pushed = chunks(utf8(text), 4).map((piece) => together([stream.push(piece)]));
    expect([...pushed, together([stream.finish()])]).toEqual([
        ...Array.from({ length: 9 }, () => ''),
        ...['[X]', '[X]', '[X]', '[X]', 'z', 'z'.repeat(39)],
    ]);
});

test('a value that goes on past its line is read as it is written without what is gone', () => {
    const redactor = new Redactor({ known: known('one\ntwo') });
    for (const [text, expected] of [
        ['token: one\ntwo rest\n  more\nnext: 1', 'token: [REDACTED] rest\n  [REDACTED]\nnext: 1'],
        [
            'token: one\ntwo token: "a\n  b" c\n  d\nnext: 1',
            'token: [REDACTED] token: "[REDACTED]\n  [REDACTED]" c\n  [REDACTED]\nnext: 1',
        ],
        [
            'token: | # one\ntwo token = "a\n  more\nnext: 1',
            'token: | # [REDACTED] token = "[REDACTED]\n  [REDACTED]\nnext: 1',
        ],
        [
            'token = <<EOT one\ntwo token = "a\nmore\nEOT\n"next',
            'token = <<EOT [REDACTED] token = "[REDACTED]\n[REDACTED]\nEOT\n"next',
        ],
        ['token:\n  one\ntwo a\n  b\nnext: 1', 'token:\n  [REDACTED]\n  [REDACTED]\nnext: 1'],
        ["it's one\ntwo token='a''b\nc' d", "it's [REDACTED] token='[REDACTED]\n[REDACTED]' d"],
        [
            "it's\none\ntwo token='a''b\nc' d\nnext",
            "it's\n[REDACTED] token='[REDACTED]\n[REDACTED]' d\nnext",
        ],
        [
            "its one\ntwo token='a''b\nc' d\nnext",
            "its [REDACTED] token='[REDACTED]\n[REDACTED]' d\nnext",
        ],
        ['token=one\ntwo\\\nthree\nfour', 'token=[REDACTED]\\\n[REDACTED]\nfour'],
        ['token=one\ntwo a\\\nthree', 'token=[REDACTED] a\\\nthree'],
        ['token=\\\n\none\ntwo\nthree', 'token=\\\n\n[REDACTED]\nthree'],
        ['token=\\\n \t\n  a\nthree', 'token=\\\n \t\n  [REDACTED]\nthree'],
        ['token = "a\\\n" b', 'token = "[REDACTED]\n" b'],
        ['token = "a one\ntwo" b "c', 'token = "[REDACTED]" b "c'],
        ['- token: a\n  b\n   c\nd', '- token: [REDACTED]\n  b\n   c\nd'],
        ['token = <<EOT\none\ntwo\nEOT x\ny', 'token = <<EOT\n[REDACTED]\n[REDACTED]\n[REDACTED]'],
        ['token: "a" b\n  c', 'token: "[REDACTED]" b\n  c'],
        ['token=one\ntwo a\n  b', 'token=[REDACTED] a\n  b'],
        ['token=one\ntwo\n  b', 'token=[REDACTED]\n  [REDACTED]'],
        ['token:\n- one\ntwo\n- b\n c\nd', 'token:\n- [REDACTED]\n- [REDACTED]\n [REDACTED]\nd'],
        ['token=$(a one\ntwo <<EOT\nb\nEOT\nc', 'token=[REDACTED]\n[REDACTED]\nEOT\nc'],
        ['token=$(one\ntwo c\nd <<EOT', 'token=[REDACTED]\nd <<EOT'],
        ['--token <<<"one\ntwo b\nc" d', '--token <<<[REDACTED]\n[REDACTED]'],
        ['token=<<<one\ntwo\\\nb\nc', 'token=<<<[REDACTED][REDACTED]\n[REDACTED]\nc'],
        ['token:one\ntwo\n b\n\n\n c\nd', 'token:[REDACTED]\n [REDACTED]\n\n\n [REDACTED]\nd'],
    ] as const) {
        expect(cutAnywhere(redactor, text), text).toBe(expected);
        expect(redactor.text(expected), text).toBe(expected);
    }
});

test('a line too long to be read ends no value that goes on', () => {
    const text = `token = "a\n${'x'.repeat(30)}" y\nb" c\n  d`;
    for (let size = 1; size <= text.length; size++) {
        const stream = new Redactor().stream({ longestLine: 20 });
        expect(streamed(stream, chunks(utf8(text), size)), `by ${size}`).toEqual([
            'token = "[REDACTED]\n[REDACTED]\n[REDACTED]" c\n  d',
            { 'key:token': 2, overlong: 1 },
        ]);
    }
});
