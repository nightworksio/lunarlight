import { inspect } from 'node:util';

import { expect, test, vi } from 'vitest';

import { tables } from '../../tools/files.ts';

import {
    CsvError,
    type Delimiter,
    DELIMITERS,
    KINDS,
    Limits,
    MARK,
    MOST_BYTES,
    MOST_CELL_BYTES,
    MOST_CELLS,
    MOST_FILE_CELLS,
    MOST_ROW_BYTES,
    MOST_ROWS,
    Reading,
    SIGNS,
    Writer,
    guarded,
    says,
    unguarded,
} from '../src/index.ts';

/** What `read` refuses, as its kind, line, byte and limit. */
function refused(read: () => unknown): unknown {
    try {
        read();
    } catch (error) {
        if (error instanceof CsvError) {
            return [error.kind, error.line, error.at, error.most];
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

/** What `read` throws, in words. */
function said(read: () => unknown): string {
    try {
        read();
    } catch (error) {
        return (error as Error).message;
    }
    throw new Error('nothing was thrown');
}

test("the bounds, signs, delimiters, mark and kinds are the crate's own", () => {
    const { KINDS: kinds, ...rest } = tables('csv');
    expect(rest).toEqual({
        DELIMITERS,
        LIMITS: {
            bytes: MOST_BYTES,
            cell_bytes: MOST_CELL_BYTES,
            cells: MOST_CELLS,
            file_cells: MOST_FILE_CELLS,
            row_bytes: MOST_ROW_BYTES,
            rows: MOST_ROWS,
        },
        MARK,
        SIGNS,
    });
    expect(kinds).toEqual(KINDS.map((kind) => [kind, says(kind)]));
    expect(says('unclosed')).toBe('a quoted cell has no closing quote');
});

test('a refusal says its reason within its limit and its line, and holds its byte beside', () => {
    const unread = new CsvError('not_text', 2, 5);
    expect([unread.line, unread.at, unread.message]).toEqual([
        2,
        5,
        'line 2: a byte is not text in an encoding that is read',
    ]);
    expect(JSON.parse(JSON.stringify(unread.said))).toEqual({
        id: 'lines.on_line',
        arguments: { line: 2, fault: { id: 'csv.kind.not_text', arguments: {} } },
    });
    const passed = [
        ['too_large', 'byte', 'bytes'],
        ['too_many_rows', 'row', 'rows'],
        ['row_too_long', 'byte', 'bytes'],
        ['too_many_cells', 'cell', 'cells'],
        ['too_many_file_cells', 'cell', 'cells'],
        ['cell_too_long', 'byte', 'bytes'],
    ] as const;
    for (const [kind, one, many] of passed) {
        const [first, second] = [new CsvError(kind, 1, 0, 1), new CsvError(kind, 3, 0, 2)];
        expect(first.message).toBe(`line 1: ${says(kind)}, which is 1 ${one}`);
        expect(second.message).toBe(`line 3: ${says(kind)}, which is 2 ${many}`);
        const said = JSON.parse(JSON.stringify(second.said)) as { arguments: { fault: unknown } };
        // A file larger than is read is said as every reader says it.
        const id = kind === 'too_large' ? 'said.refused.file_too_large' : `csv.kind.${kind}`;
        expect(said.arguments.fault).toEqual({
            id: `csv.part.${many}`,
            arguments: { what: { id, arguments: {} }, most: 2 },
        });
    }
    expect(new CsvError('unclosed', 1, 0).said.id).toBe('lines.on_line');
});

test('each limit is set by its name and answered by most', () => {
    const limits = new Limits().bytes(1).rows(2).rowBytes(3).cellBytes(4);
    expect([
        limits.mostBytes(),
        limits.mostRows(),
        limits.mostRowBytes(),
        limits.mostCellBytes(),
    ]).toEqual([1, 2, 3, 4]);
    const defaults = new Limits();
    expect([
        defaults.mostBytes(),
        defaults.mostRows(),
        defaults.mostRowBytes(),
        defaults.mostCellBytes(),
    ]).toEqual([16 * 1024 * 1024, 100_000, 65_536, 16_384]);
    expect(() => new Limits().rows(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => new Limits().cellBytes(1.5)).toThrow(RangeError);
});

test('a delimiter is one of the four a reading finds', () => {
    expect(new Reading().delimiter(';').text('a;b').delimiter()).toBe(';');
    for (const delimiter of ['', ';;', 'X', '"', '\n', '\r']) {
        expect(() => new Reading().delimiter(delimiter as Delimiter)).toThrow(
            new RangeError('a delimiter is one of `,`, `;`, a tab and `|`'),
        );
        expect(() => new Writer(delimiter as Delimiter)).toThrow(
            new RangeError('a delimiter is one of `,`, `;`, a tab and `|`'),
        );
        expect(() => new Writer().delimiter(delimiter as Delimiter)).toThrow(RangeError);
    }
});

test('a quoted carriage return before the line end is a character of its cell', () => {
    const cells = (text: string): unknown =>
        new Reading()
            .delimiter(',')
            .text(text)
            .rows()
            .map((row) => row.cells());
    expect(cells('"a\r"\nb')).toEqual([['a\r'], ['b']]);
    expect(cells('"a\r"\r\nb')).toEqual([['a\r'], ['b']]);
    expect(cells('a\r\nb')).toEqual([['a'], ['b']]);
    expect(cells('a\r')).toEqual([['a\r']]);
    expect(cells('a\r,b')).toEqual([['a\r', 'b']]);
});

test('a doubled quote is one byte of its cell', () => {
    const one = new Reading(new Limits().cellBytes(1), ',');
    expect(one.text('""""').rows()[0]?.cells()).toEqual(['"']);
    expect(refused(() => one.text('""""""'))).toEqual(['cell_too_long', 1, 0, 1]);
});

test('a file past its rows is refused at the row past them, before the rest is read', () => {
    const one = new Reading(new Limits().rows(1).rowBytes(1), ',');
    expect(refused(() => one.text('a\nb\nccc'))).toEqual(['too_many_rows', 2, 2, 1]);
    const two = new Reading(new Limits().rows(2), ',');
    for (const text of ['a\nb\nc\n', 'a\nb\nc', 'a\nb\nc\nd']) {
        expect(refused(() => two.text(text))).toEqual(['too_many_rows', 3, 4, 2]);
    }
    expect(refused(() => new Reading(new Limits().rows(0)).text('a'))).toEqual([
        'too_many_rows',
        1,
        0,
        0,
    ]);
});

test('a line end counts toward no bound, whether it is crlf or lf', () => {
    for (const limits of [new Limits().rowBytes(2), new Limits().cellBytes(2)]) {
        const reading = new Reading(limits, ',');
        expect(reading.text('ab\n').rows()).toHaveLength(1);
        expect(reading.text('ab\r\n').rows()).toHaveLength(1);
        expect(reading.text('ab\r\ncd').rows()).toHaveLength(2);
        for (const text of ['ab\r', 'ab\rc', '"ab\r"\n']) {
            expect(() => reading.text(text)).toThrow(CsvError);
        }
    }
});

test('a row of more cells than are read is refused on its line', () => {
    const three = new Reading(new Limits().cells(3), ',');
    expect(three.text('a,b,c\nd,e,f').rows()).toHaveLength(2);
    expect(refused(() => three.text('a\nb,c,d,e'))).toEqual(['too_many_cells', 2, 2, 3]);
    expect(refused(() => three.text(',,,'))).toEqual(['too_many_cells', 1, 0, 3]);
    const both = new Reading(new Limits().cells(3).rowBytes(3), ',');
    expect(refused(() => both.text('a,b,c'))).toEqual(['row_too_long', 1, 0, 3]);
    expect(new CsvError('too_many_cells', 4, 0, 3).message).toBe(
        'line 4: a row has more cells than are read, which is 3 cells',
    );
});

test('a file of more cells than are read is refused at the row that passes them', () => {
    const five = new Reading(new Limits().fileCells(5), ',');
    expect(five.text('a,b\nc,d\ne').rows()).toHaveLength(3);
    expect(refused(() => five.text('a,b\nc,d\ne,f'))).toEqual(['too_many_file_cells', 3, 8, 5]);
    expect(refused(() => five.text('a,b\nc,d\n\n,'))).toEqual(['too_many_file_cells', 4, 9, 5]);
    const both = new Reading(new Limits().cells(2).fileCells(2), ',');
    expect(refused(() => both.text('a,b,c'))).toEqual(['too_many_cells', 1, 0, 2]);
    expect(new Limits().mostFileCells()).toBe(1_048_576);
    expect(new CsvError('too_many_file_cells', 3, 8, 7).message).toBe(
        'line 3: the file has more cells than are read, which is 7 cells',
    );
});

test('a text is held to its size before it is read', () => {
    const small = new Reading(new Limits().bytes(2));
    expect(refused(() => small.text('\ud800\ud800'))).toEqual(['too_large', 1, 2, 2]);
    expect(refused(() => small.text('\u{1f469}'))).toEqual(['too_large', 1, 2, 2]);
    // The limit is on the line a line end before it ends.
    expect(refused(() => small.text('\na\n'))).toEqual(['too_large', 2, 2, 2]);
    expect(refused(() => small.read(Uint8Array.of(0x0a, 0x0a, 0x80)))).toEqual([
        'too_large',
        3,
        2,
        2,
    ]);
    expect(refused(() => new Reading().text('a\n\ud800'))).toEqual(['not_text', 2, 2, undefined]);
});

test('each refusal says what, where and how much, without the file', () => {
    const cases: [string, () => unknown][] = [
        [
            'line 1: the file is larger than is read, which is 1 byte',
            () => new Reading(new Limits().bytes(1)).read(Uint8Array.of(1, 2)),
        ],
        [
            'line 1: the file is larger than is read, which is 2 bytes',
            () => new Reading(new Limits().bytes(2)).read(Uint8Array.of(1, 2, 3)),
        ],
        [
            'line 2: a byte is not text in an encoding that is read',
            () => new Reading().read(Uint8Array.of(0x61, 0x0a, 0xff)),
        ],
        ['line 3: a quoted cell has no closing quote', () => new Reading().text('a\nb\n"c')],
        [
            'line 2: the file has more rows than are read, which is 1 row',
            () => new Reading(new Limits().rows(1)).text('a\nb'),
        ],
        [
            'line 2: the file has more rows than are read, which is 1 row',
            () => new Reading(new Limits().rows(1)).text('a\nb\nc'),
        ],
        [
            'line 3: the file has more rows than are read, which is 2 rows',
            () => new Reading(new Limits().rows(2)).text('a\nb\nc'),
        ],
        [
            'line 1: a row has more cells than are read, which is 1 cell',
            () => new Reading(new Limits().cells(1)).text('a,b'),
        ],
        [
            'line 1: a row has more cells than are read, which is 2 cells',
            () => new Reading(new Limits().cells(2)).text('a,b,c'),
        ],
        [
            'line 2: the file has more cells than are read, which is 1 cell',
            () => new Reading(new Limits().fileCells(1)).text('a\nb'),
        ],
        [
            'line 1: a row is longer than is read, which is 1 byte',
            () => new Reading(new Limits().rowBytes(1)).text('ab'),
        ],
        [
            'line 1: a row is longer than is read, which is 2 bytes',
            () => new Reading(new Limits().rowBytes(2)).text('abc'),
        ],
        [
            'line 1: a cell is longer than is read, which is 2 bytes',
            () => new Reading(new Limits().cellBytes(2)).text('abc'),
        ],
    ];
    for (const [message, read] of cases) {
        expect(said(read)).toBe(message);
    }
    const error = new CsvError('too_large', Uint8Array.of(0x0a, 0x61, 0x62, 0x63), 3, 3);
    expect([error.name, error.kind, error.line, error.at, error.most]).toEqual([
        'CsvError',
        'too_large',
        2,
        3,
        3,
    ]);
    // A lone carriage return is a character of its cell, and ends no line.
    expect(new CsvError('unclosed', Uint8Array.of(0x61, 0x0d, 0x62), 2).line).toBe(1);
});

test('a text with half of a surrogate pair is no text', () => {
    expect(refused(() => new Reading().text('a\né\ud800'))).toEqual(['not_text', 2, 4, undefined]);
    expect(refused(() => new Reading().text('\udc00'))).toEqual(['not_text', 1, 0, undefined]);
    expect(new Reading().text('\u{1f469},ࠀ').rows()[0]?.cells()).toEqual(['\u{1f469}', 'ࠀ']);
    expect(refused(() => new Reading(new Limits().bytes(6)).text('\u{1f469}ࠀ'))).toEqual([
        'too_large',
        1,
        6,
        6,
    ]);
});

test('utf-16 is read in either byte order', () => {
    const low = Uint8Array.of(
        0xff,
        0xfe,
        0x61,
        0,
        9,
        0,
        0x62,
        0,
        0x0d,
        0,
        0x0a,
        0,
        0x3d,
        0xd8,
        0x69,
        0xdc,
        9,
        0,
        0x63,
        0,
    );
    const high = Uint8Array.of(
        0xfe,
        0xff,
        0,
        0x61,
        0,
        9,
        0,
        0x62,
        0,
        0x0d,
        0,
        0x0a,
        0xd8,
        0x3d,
        0xdc,
        0x69,
        0,
        9,
        0,
        0x63,
    );
    for (const [bytes, encoding] of [
        [low, 'utf-16le'],
        [high, 'utf-16be'],
    ] as const) {
        const table = new Reading().read(bytes);
        expect([table.encoding(), table.marked(), table.delimiter()]).toEqual([
            encoding,
            true,
            '\t',
        ]);
        expect(table.rows()[1]?.cells()).toEqual(['\u{1f469}', 'c']);
    }
    expect(new Reading().read(Uint8Array.of(0xff, 0xfe)).rows()).toEqual([]);
});

test('a runtime that decodes UTF-8 alone reads every encoding', async () => {
    const low = Uint8Array.of(0xff, 0xfe, 0x61, 0, 0x3d, 0xd8, 0x69, 0xdc, 0x0a, 0);
    const high = Uint8Array.of(0xfe, 0xff, 0, 0x61, 0xd8, 0x3d, 0xdc, 0x69, 0, 0x0a);
    const old = Uint8Array.of(0x80, 0x61, 0xe9);
    const Decoder = globalThis.TextDecoder;
    // A runtime that reads UTF-8 alone, as one built without the other encodings is.
    vi.stubGlobal(
        'TextDecoder',
        class extends Decoder {
            constructor(encoding?: string, options?: TextDecoderOptions) {
                if (encoding !== 'utf-8') {
                    throw new RangeError(`no ${encoding}`);
                }
                super(encoding, options);
            }
        },
    );
    vi.resetModules();
    try {
        const bare = await import('../src/index.ts');
        expect(new bare.Reading().decode(low)).toBe('a\u{1f469}\n');
        expect(new bare.Reading().decode(high)).toBe('a\u{1f469}\n');
        expect(new bare.Reading().windows1252().decode(old)).toBe('\u20aca\u00e9');
    } finally {
        vi.unstubAllGlobals();
        vi.resetModules();
    }
});

test('the text of bytes is what a reading reads them as', () => {
    expect(new Reading().decode(Uint8Array.of(0xfe, 0xff, 0, 0x61, 0, 0x0a, 0, 0x62))).toBe('a\nb');
    expect(new Reading().decode(Uint8Array.of(0xef, 0xbb, 0xbf, 0x61, 0x62))).toBe('ab');
    expect(new Reading().windows1252().decode(Uint8Array.of(0xe9))).toBe('\u00e9');
    expect(refused(() => new Reading().decode(Uint8Array.of(0x61, 0x0a, 0xe9)))).toEqual([
        'not_text',
        2,
        2,
        undefined,
    ]);
    expect(refused(() => new Reading(new Limits().bytes(1)).decode(Uint8Array.of(1, 2)))).toEqual([
        'too_large',
        1,
        1,
        1,
    ]);
});

test('half of a pair or of a unit is refused', () => {
    const cases: [number[], number, number][] = [
        [[0xff, 0xfe, 0, 0xdc], 1, 2],
        [[0xff, 0xfe, 0, 0xd8, 0x61, 0], 1, 2],
        [[0xff, 0xfe, 0x61, 0, 0x0a, 0, 0x0a, 0, 0, 0xd8], 3, 8],
        [[0xff, 0xfe, 0x3d, 0xd8, 0x69, 0xdc, 0x69, 0xdc], 1, 6],
        [[0xff, 0xfe, 0x61, 0, 0x62], 1, 4],
        [[0xfe, 0xff, 0, 0x61, 0], 1, 4],
    ];
    for (const [bytes, line, at] of cases) {
        expect(refused(() => new Reading().read(Uint8Array.from(bytes)))).toEqual([
            'not_text',
            line,
            at,
            undefined,
        ]);
    }
});

test('windows-1252 has a character for every byte', () => {
    const high = Uint8Array.from({ length: 0x80 }, (_, at) => 0x80 + at);
    const table = new Reading().windows1252().read(high);
    expect(table.encoding()).toBe('windows-1252');
    const read = table.rows()[0]?.cell(0) ?? '';
    expect(read.slice(0, 33)).toBe('€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008dŽ\u008f\u0090‘’“”•–—˜™š›œ\u009džŸ ');
    expect(read.endsWith('þÿ')).toBe(true);
    expect(refused(() => new Reading().read(Uint8Array.of(0xef, 0xbb, 0xbf, 0x61, 0xe9)))).toEqual([
        'not_text',
        1,
        4,
        undefined,
    ]);
});

test('a row is refused at the byte of the file it starts at', () => {
    const one = (reading: Reading): Reading => reading.delimiter(',').limits(new Limits().cells(1));
    // A byte order mark is a byte of the file, read or handed over as text.
    const marked = Uint8Array.of(0xef, 0xbb, 0xbf, 0x61, 0x0a, 0x62, 0x2c, 0x63);
    expect(refused(() => one(new Reading()).read(marked))).toEqual(['too_many_cells', 2, 5, 1]);
    expect(refused(() => one(new Reading()).text('\ufeffa\nb,c'))).toEqual([
        'too_many_cells',
        2,
        5,
        1,
    ]);
    // UTF-16 counts the bytes it was sent in, and Windows-1252 one byte for each character.
    const utf16 = Uint8Array.of(0xff, 0xfe, 0x61, 0, 0x0a, 0, 0x62, 0, 0x2c, 0, 0x63, 0);
    expect(refused(() => one(new Reading()).read(utf16))).toEqual(['too_many_cells', 2, 6, 1]);
    const old = Uint8Array.of(0xe9, 0x0a, 0x62, 0x2c, 0x63);
    expect(refused(() => one(new Reading().windows1252()).read(old))).toEqual([
        'too_many_cells',
        2,
        2,
        1,
    ]);
    // A doubled quote is two bytes of the file, and a row that starts on a line it does not end on
    // is refused where it starts.
    expect(refused(() => one(new Reading()).text('"a""b"\nc,d'))).toEqual([
        'too_many_cells',
        2,
        7,
        1,
    ]);
    expect(refused(() => one(new Reading()).text('a\n"b\nc",d'))).toEqual([
        'too_many_cells',
        2,
        2,
        1,
    ]);
});

test('a row answers its cells and whether it holds anything', () => {
    const rows = new Reading().text(' ,　\nx,y').rows();
    expect(rows[0]?.isBlank()).toBe(true);
    expect(rows[1]?.isBlank()).toBe(false);
    expect([rows[1]?.cell(0), rows[1]?.cell(1), rows[1]?.cell(2), rows[1]?.line()]).toEqual([
        'x',
        'y',
        '',
        2,
    ]);
});

test('nothing shows a cell', () => {
    const table = new Reading().text('﻿secret;word\n');
    expect(table.marked()).toBe(true);
    expect(inspect(table)).not.toContain('secret');
    expect(inspect(table.rows())).not.toContain('secret');
});

test('the delimiter found is the one that cuts the first row into the most cells', () => {
    const cases: [string, string][] = [
        ['a;b;c\n1,5;2;3', ';'],
        ['a\tb\tc,d', '\t'],
        ['a|b|c;d', '|'],
        ['a;b,c', ','],
        ['a|b;c', ';'],
        ['name\na;b', ','],
        ['', ','],
        ['"a;b;c",d', ','],
    ];
    for (const [text, delimiter] of cases) {
        expect(new Reading().text(text).delimiter()).toBe(delimiter);
    }
    expect(refused(() => new Reading().text('"a;b'))).toEqual(['unclosed', 1, 0, undefined]);
    expect(new Reading(new Limits().rowBytes(4)).text('a;b\n').delimiter()).toBe(';');
});

test('a plain decimal number is written as it is', () => {
    for (const cell of ['-5', '+5.5', '-0', '+00.10', '-12,50', '+0,5']) {
        expect([guarded(cell), unguarded(cell)]).toEqual([cell, cell]);
    }
    for (const cell of [
        '-5e3',
        '- 5',
        '-5+1',
        '-.5',
        '-5.',
        '-5.5.5',
        ' -5',
        '-5\n',
        '+-5',
        '-1,2,3',
        '-1,000.50',
        '-1.000,50',
        '-,5',
        '-5,',
    ]) {
        expect(guarded(cell)).toBe(`'${cell}`);
    }
    expect([guarded("'-5"), unguarded("'-5")]).toEqual(["'-5", "'-5"]);
    // A number with no sign is no formula, and a `'` inside one makes it no number.
    expect([guarded('5'), guarded('5.5'), guarded("-'5"), guarded("-5'")]).toEqual([
        '5',
        '5.5',
        "'-'5",
        "'-5'",
    ]);
});

test('a sign after spaces, tabs and line ends, or after guards, is guarded too', () => {
    for (const cell of [' =1', ' \t=1', ' \r=1', '\n=1', '  \n @x', "''=1", "'''+a"]) {
        expect(guarded(cell), cell).toBe(`'${cell}`);
        expect(unguarded(`'${cell}`), cell).toBe(cell);
    }
    for (const cell of ['', ' ', ' \n', 'a =1', "a'=1", "''a"]) {
        expect(guarded(cell), cell).toBe(cell);
    }
});

test('a writer guards and quotes each cell', () => {
    const writer = new Writer();
    expect(writer.cell('Café')).toBe('Café');
    expect(writer.cell('')).toBe('');
    expect(writer.cell('\t=1')).toBe('"\'\t=1"');
    expect(writer.delimiter(';').row(['a', 'b;c'])).toBe('a;"b;c"\r\n');
    expect(writer.row([])).toBe('\r\n');
    expect(writer.row(new Set(['a', 'b']))).toBe('a,b\r\n');
});

test('a writer writes half a character as the U+FFFD UTF-8 holds in its place', () => {
    const writer = new Writer();
    expect(writer.cell('a\ud800b')).toBe('a\ufffdb');
    expect(writer.cell('\udc00=1,')).toBe('"\ufffd=1,"');
    // A pair is one character, and kept.
    expect(writer.cell('\u{1f469}')).toBe('\u{1f469}');
    // What is written reads back, where a text with half a character is no text.
    const row = writer.row(['\ud800', 'b']);
    expect(new Reading().text(row).rows()[0]?.cells()).toEqual(['\ufffd', 'b']);
});

test("a cell that starts with a mark is quoted, so no reader takes it for the file's", () => {
    const writer = new Writer();
    expect(writer.cell('\ufeffa')).toBe('"\ufeffa"');
    expect(writer.cell('a\ufeff')).toBe('a\ufeff');
    // The bytes a fuzzer found: UTF-16 whose first character after its mark is a second mark.
    const bytes = Uint8Array.of(0xfe, 0xff, 0xfe, 0xff, 0xd1, 0xd5, 0xef, 0xbb, 0xbf, 0xbb);
    const first = new Reading().delimiter('\t').read(bytes).rows()[0]?.cells() ?? [];
    expect(first).toEqual(['\ufeff\ud1d5\uefbb\ubfbb']);
    const again = new Reading().delimiter(',').text(writer.row(first));
    expect(again.marked()).toBe(false);
    expect(again.rows()[0]?.cells()).toEqual(first);
});

test('every cell reads back as it was written', () => {
    const pieces = ['', "'", '=', ' ', '\t', '\r', '\n', 'a', '-', '＠', '5', '.'];
    for (const first of pieces) {
        for (const second of pieces) {
            for (const third of pieces) {
                const cell = first + second + third;
                expect(unguarded(guarded(cell))).toBe(cell);
            }
        }
    }
    const cells = ['=1', 'a,b;c\t|d', '"', '\r\n', "'tis", '-5', ' @x', ''];
    for (const delimiter of DELIMITERS as readonly (',' | ';' | '\t' | '|')[]) {
        const writer = new Writer(delimiter);
        const file =
            MARK + writer.row(['h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'h7', 'h8']) + writer.row(cells);
        const table = new Reading().text(file);
        expect(table.delimiter()).toBe(delimiter);
        expect(table.rows()[1]?.cells().map(unguarded)).toEqual(cells);
    }
});
