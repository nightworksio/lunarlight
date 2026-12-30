// The refusals every reader's error extends: at a byte, and at a byte on its line.
import { expect, test } from 'vitest';

import { firstLineEnd, lineAt, RefusedAt, RefusedOnLine, utf8 } from '../src/index.ts';

test('a refusal at a byte says its kind, the sentence and the byte', () => {
    const refused = new RefusedAt('wrong', 'the text is wrong', 3);
    expect([refused.kind, refused.at, refused.message]).toEqual([
        'wrong',
        3,
        'the text is wrong, at byte 3',
    ]);
    expect(refused).toBeInstanceOf(Error);
});

test('a refusal on a line counts the line ends wholly before its byte', () => {
    const on = (text: string, at: number): number =>
        new RefusedOnLine('wrong', 'no', utf8(text), at, 'all').line;
    expect([on('ab', 0), on('ab', 2), on('a\nb', 1), on('a\nb', 2)]).toEqual([1, 1, 1, 2]);
    // A lone return ends a line, and so does a return and a line feed, once.
    expect([on('a\rb', 2), on('a\r\nb', 3), on('\r\r\n\n', 4)]).toEqual([2, 2, 4]);
    // A byte between the two halves of `\r\n` is not past the end they make.
    expect(on('a\r\nb', 2)).toBe(1);
    // A byte past the end is on the last line.
    expect([on('a\nb', 10), on('a\n', 10)]).toEqual([2, 2]);
    // A byte that is no text ends no line and hides none, as the Rust crates count it: `d` is on
    // the fourth line.
    const broken = Uint8Array.of(0x61, 0x0a, 0x62, 0xff, 0x0a, 0x63, 0x0a, 0x64);
    expect(new RefusedOnLine('wrong', 'no', broken, 7, 'all').line).toBe(4);
});

test('a line counted without a lone return ends at `\n` alone, `\r\n` once', () => {
    const on = (text: string, at: number): number => lineAt(utf8(text), at, false);
    expect([on('a\rb', 2), on('a\r\nb', 3), on('\r\r\n\n', 4)]).toEqual([1, 2, 3]);
    expect([on('a\r\nb', 2), on('a\nb', 1), on('a\nb', 2)]).toEqual([1, 1, 2]);
    expect([on('a\nb', 10), on('a\nb', -1)]).toEqual([2, 1]);
    expect(lineAt(utf8('a\rb'), 2)).toBe(2);
});

test('a refusal on a line counts it by the line ends of its format', () => {
    const on = (text: string, at: number): number =>
        new RefusedOnLine('wrong', 'no', utf8(text), at, 'newline').line;
    // A lone return is a character of its line, and a return and a line feed end one, once.
    expect([on('a\rb', 2), on('a\r\nb', 3), on('\r\r\n\n', 4)]).toEqual([1, 2, 3]);
    expect(new RefusedOnLine('wrong', 'no', utf8('a\rb'), 2, 'all').line).toBe(2);
});

test('a refusal on a line says its kind, the byte and the line, and never the text', () => {
    const refused = new RefusedOnLine(
        'secret',
        'the text holds a secret',
        utf8('a\nkey'),
        3,
        'all',
    );
    expect([refused.kind, refused.at, refused.line, refused.message]).toEqual([
        'secret',
        3,
        2,
        'line 2: the text holds a secret',
    ]);
    expect(refused).toBeInstanceOf(Error);
});

test('a text is written with the line end of its first line', () => {
    for (const lone of [true, false]) {
        expect(firstLineEnd('a\nb\r\n', lone)).toBe('\n');
        expect(firstLineEnd('a\r\nb\n', lone)).toBe('\r\n');
        expect(firstLineEnd('\n', lone)).toBe('\n');
        expect(firstLineEnd('\r\n', lone)).toBe('\r\n');
        expect(firstLineEnd('a', lone)).toBeUndefined();
        expect(firstLineEnd('', lone)).toBeUndefined();
    }
    expect(firstLineEnd('a\nb')).toBe('\n');
});

test('a lone return is the line end of a text only where it ends a line', () => {
    expect([firstLineEnd('a\rb\n'), firstLineEnd('a\rb\n', false)]).toEqual(['\r', '\n']);
    expect([firstLineEnd('a\rb\r\n'), firstLineEnd('a\rb\r\n', false)]).toEqual(['\r', '\r\n']);
    expect([firstLineEnd('a\r'), firstLineEnd('a\r', false)]).toEqual(['\r', undefined]);
    expect([firstLineEnd('\r\r\n'), firstLineEnd('\r\r\n', false)]).toEqual(['\r', '\r\n']);
});

test('the characters of a text are read as the text is', () => {
    expect(firstLineEnd(['é', '👩', '\r', '\n', 'x', '\n'])).toBe('\r\n');
    expect(firstLineEnd(['a', '\r'], false)).toBeUndefined();
});

test('a return and the line feed after it are one line end, and the other way round two', () => {
    for (const lone of [true, false]) {
        expect(firstLineEnd('a\r\nb', lone)).toBe('\r\n');
        expect(firstLineEnd('a\r\n', lone)).toBe('\r\n');
        expect(firstLineEnd('a\n\rb', lone)).toBe('\n');
    }
});

test('a text with no line end shows none, and a return at its end is one where it ends a line', () => {
    expect([firstLineEnd('ab c'), firstLineEnd('ab c', false)]).toEqual([undefined, undefined]);
    expect([firstLineEnd('\r'), firstLineEnd('\r', false)]).toEqual(['\r', undefined]);
    expect([firstLineEnd('a\rb'), firstLineEnd('a\rb', false)]).toEqual(['\r', undefined]);
});
