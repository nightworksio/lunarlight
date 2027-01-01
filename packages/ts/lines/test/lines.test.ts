import { utf8 } from '@nightworksio/lunarlight-shared';
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import {
    type Ends,
    Lines,
    LinesError,
    Position,
    type Unit,
    lineOf,
    onLine,
    split,
} from '../src/index.ts';

const UNITS: readonly Unit[] = ['byte', 'char', 'utf16'];
const ENDS: readonly Ends[] = ['all', 'newline'];

/** The kind `run` throws, or what it answers. */
function answered<T>(run: () => T): T | string {
    try {
        return run();
    } catch (error) {
        expect(error).toBeInstanceOf(LinesError);
        expect((error as LinesError).name).toBe('LinesError');
        return (error as LinesError).kind;
    }
}

/**
 * The position of `offset` worked out the slow way: the line from every line end before it, and the
 * column by counting the line's text before it in `unit`.
 */
function slowly(text: string, ends: Ends, offset: number, unit: Unit): Position | undefined {
    const bytes = utf8(text);
    const inside = offset < bytes.length && ((bytes[offset] ?? 0) & 0xc0) === 0x80;
    if (offset > bytes.length || (unit !== 'byte' && inside)) {
        return undefined;
    }
    const line = [...split(text, ends)].find(
        ({ content, whole }) =>
            (whole[0] <= offset && offset < whole[1]) || content[1] === whole[1],
    );
    if (line === undefined) {
        return undefined;
    }
    const before = new TextDecoder().decode(bytes.subarray(line.whole[0], offset));
    const column = {
        byte: offset - line.whole[0],
        char: Array.from(before).length,
        utf16: before.length,
    };
    return new Position(line.number, column[unit] + 1);
}

/** Texts whose lines and characters fall across the steps every way. */
function texts(): string[] {
    return [
        '',
        'a',
        '\n',
        '\r',
        '\r\n',
        'ab\ncd\n\nef',
        'a\nb\r\nc\rd',
        '\r\r\n\n\r',
        'é👩x\r\né\u{1f469}\n€',
        'éàüïöç\n'.repeat(40),
        'x'.repeat(64),
        'x'.repeat(65),
        `${'x'.repeat(62)}👩${'y\r'.repeat(40)}`,
        '👩é\r\n'.repeat(30),
    ];
}

test('every offset has the position counted the slow way, and leads back to it', () => {
    for (const text of texts()) {
        for (const ends of ENDS) {
            const lines = new Lines(text, ends);
            const length = utf8(text).length;
            for (let offset = 0; offset <= length + 1; offset++) {
                for (const unit of UNITS) {
                    const expected = slowly(text, ends, offset, unit);
                    const found = answered(() => lines.position(offset, unit));
                    const shown = `${JSON.stringify(text)} ${ends} ${offset} ${unit}`;
                    if (expected === undefined) {
                        expect(found, shown).toBeTypeOf('string');
                        continue;
                    }
                    expect(found, shown).toEqual(expected);
                    expect(lines.offset(expected, unit), shown).toBe(offset);
                }
            }
        }
    }
});

test('every offset is on the line the lines put it on', () => {
    for (const text of texts()) {
        for (const ends of ENDS) {
            const lines = new Lines(text, ends);
            expect(lines.count()).toBe([...split(text, ends)].length);
            for (let offset = 0; offset <= utf8(text).length + 2; offset++) {
                expect(lines.lineOf(offset)).toBe(lineOf(text, ends, offset));
            }
            for (const line of split(text, ends)) {
                expect(lines.line(line.number)).toEqual(line);
            }
        }
    }
});

test('lines and columns start at one', () => {
    const lines = new Lines('ab\ncd\n\nef', 'newline');
    const at = (offset: number) => lines.position(offset, 'char').toString();
    expect([0, 1, 2, 3, 8].map(at)).toEqual(['1:1', '1:2', '1:3', '2:1', '4:2']);
    const crlf = new Lines('ab\r\ncd', 'newline');
    expect(crlf.position(5, 'char')).toEqual(new Position(2, 2));
});

test('a column counts its unit', () => {
    const lines = new Lines('éé\né\u{1f469}x');
    const x = utf8(lines.text()).length - 1;
    expect(lines.position(x, 'char')).toEqual(new Position(2, 3));
    expect(lines.position(x, 'utf16')).toEqual(new Position(2, 4));
    expect(lines.position(x, 'byte')).toEqual(new Position(2, 7));
});

test('a column is right wherever it falls among the steps', () => {
    const lines = new Lines('éàüïöç\n'.repeat(40));
    for (let nth = 0; nth < 280; nth++) {
        const expected = new Position(Math.floor(nth / 7) + 1, (nth % 7) + 1);
        // Two bytes to each character but the line end, which is one.
        const start = Math.floor(nth / 7) * 13 + (nth % 7) * 2;
        expect(lines.position(start, 'char')).toEqual(expected);
        expect(lines.offset(expected, 'char')).toBe(start);
    }
});

test('the end of a text has a position at any length', () => {
    for (const length of [0, 1, 63, 64, 65, 128]) {
        const lines = new Lines('x'.repeat(length));
        for (const unit of UNITS) {
            expect(lines.position(length, unit)).toEqual(new Position(1, length + 1));
            expect(lines.offset(new Position(1, length + 1), unit)).toBe(length);
        }
    }
});

test('an offset past the end has no position and is on the last line', () => {
    const lines = new Lines('ab\ncd');
    for (const unit of UNITS) {
        expect(() => lines.position(6, unit)).toThrow(
            'byte 6 is past the end of a text of 5 bytes',
        );
        expect(() => new Lines('a').position(2, unit)).toThrow(
            'byte 2 is past the end of a text of 1 byte',
        );
        expect(answered(() => lines.position(6, unit))).toBe('past_end');
    }
    expect(lines.lineOf(6)).toBe(2);
    expect(lines.lineOf(Number.MAX_SAFE_INTEGER)).toBe(2);
});

test('what is no offset has no line', () => {
    const lines = new Lines('a\nb');
    for (const offset of [-1, 0.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        const said = `an offset is a count, not ${offset}`;
        expect(() => lines.lineOf(offset)).toThrow(new RangeError(said));
        expect(() => lineOf('a\nb', 'all', offset)).toThrow(new RangeError(said));
    }
    expect([lines.lineOf(0), lineOf('a\nb', 'all', 0)]).toEqual([1, 1]);
    expect(() => lines.position(-1, 'byte')).toThrow(RangeError);
});

test('an offset inside a character has a column in bytes alone', () => {
    const lines = new Lines('a\né👩');
    for (const [offset, start] of [
        [3, 2],
        [5, 4],
        [6, 4],
        [7, 4],
    ] as const) {
        for (const unit of ['char', 'utf16'] as const) {
            expect(() => lines.position(offset, unit)).toThrow(
                `the place is inside the character at byte ${start}`,
            );
        }
        expect(lines.position(offset, 'byte')).toEqual(new Position(2, offset - 1));
        expect(lines.offset(new Position(2, offset - 1), 'byte')).toBe(offset);
    }
});

test('no column falls between the halves of a surrogate pair', () => {
    const lines = new Lines('a👩b');
    expect(lines.offset(new Position(1, 2), 'utf16')).toBe(1);
    expect(() => lines.offset(new Position(1, 3), 'utf16')).toThrow(
        'the place is inside the character at byte 1',
    );
    expect(answered(() => lines.offset(new Position(1, 3), 'utf16'))).toBe('inside_character');
    expect(lines.offset(new Position(1, 4), 'utf16')).toBe(5);
    expect(lines.offset(new Position(1, 3), 'char')).toBe(5);
});

test('a line the text does not have is refused', () => {
    const lines = new Lines('a\nb');
    for (const line of [0, 3, Number.MAX_SAFE_INTEGER]) {
        for (const unit of UNITS) {
            expect(() => lines.offset(new Position(line, 1), unit)).toThrow(
                `the text has no line ${line}, only 2`,
            );
            expect(answered(() => lines.offset(new Position(line, 1), unit))).toBe('no_line');
        }
        expect(lines.line(line)).toBeUndefined();
    }
});

test('a column its line does not have is refused', () => {
    const lines = new Lines('ab\r\ncd');
    for (const unit of UNITS) {
        for (const [line, column] of [
            [1, 0],
            [1, 5],
            [2, 4],
            [2, Number.MAX_SAFE_INTEGER],
        ] as const) {
            const refused = () => lines.offset(new Position(line, column), unit);
            expect(refused).toThrow(`line ${line} has no column ${column}`);
            expect(answered(refused)).toBe('no_column');
        }
        // The columns of a line run through its line end.
        expect(lines.offset(new Position(1, 3), unit)).toBe(2);
        expect(lines.offset(new Position(1, 4), unit)).toBe(3);
        expect(lines.offset(new Position(2, 3), unit)).toBe(6);
    }
});

test('a column far along a long line is found', () => {
    const text = `${'é'.repeat(500)}\n${'👩'.repeat(500)}`;
    const lines = new Lines(text);
    expect(lines.offset(new Position(1, 400), 'char')).toBe(798);
    expect(lines.offset(new Position(2, 801), 'utf16')).toBe(1001 + 1600);
    expect(() => lines.offset(new Position(2, 802), 'utf16')).toThrow(
        `the place is inside the character at byte ${1001 + 1600}`,
    );
    expect(answered(() => lines.offset(new Position(2, 1002), 'utf16'))).toBe('no_column');
    expect(lines.offset(new Position(2, 1001), 'utf16')).toBe(utf8(text).length);
});

test('a line has its bytes with and without its line end', () => {
    const lines = new Lines('a\nb\r\nc\rd');
    expect(lines.line(2)).toEqual({ number: 2, content: [2, 3], whole: [2, 5] });
    expect(lines.line(4)?.whole).toEqual([7, 8]);
    expect(new Lines('a\rb', 'newline').line(1)?.content).toEqual([0, 3]);
});

test('the lines know their text and their line ends', () => {
    const lines = new Lines('a\rb', 'newline');
    expect(lines.text()).toBe('a\rb');
    expect(lines.ends()).toBe('newline');
    expect(lines.count()).toBe(1);
    expect(new Lines('a\rb').ends()).toBe('all');
    expect(new Lines('a\rb').count()).toBe(2);
});

test('the lines never show the text', () => {
    const lines = new Lines('password=hunter2\nnext');
    expect(String(lines)).toBe('Lines { lines: 2, bytes: 21, ends: all }');
    expect(JSON.stringify(lines)).toBe('{}');
});

test('a position is written as line colon column', () => {
    expect(new Position(3, 7).toString()).toBe('3:7');
    expect(new Position(3, 7)).toEqual({ line: 3, column: 7 });
});

test('a fault on a line is one message with the line and the fault in it', () => {
    const message = onLine(3, new Message('acme.off', 'it is off'));
    expect(message.english).toBe('line 3: it is off');
    expect(JSON.parse(JSON.stringify(message.said))).toEqual({
        id: 'lines.on_line',
        arguments: { line: 3, fault: { id: 'acme.off', arguments: {} } },
    });
});
