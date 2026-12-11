import { CsvError, Reading } from '@nightworksio/lunarlight-csv';
import { expect, test, vi } from 'vitest';

import { refused, rows } from '../src/own/csv/rows.ts';
import { decode } from '../src/own/text.ts';
import { DEFAULTS } from '../src/own/limit.ts';

test('a file is cut as csv cuts it, within the statement limits', () => {
    const read = rows('a,b\n\nc,"d\ne"\nf', ',', DEFAULTS);
    expect(read.map((row) => row.line())).toEqual([1, 2, 3, 5]);
    expect(read[2]?.cells()).toEqual(['c', 'd\ne']);
    // A text is not held to the file's bytes again.
    expect(rows('ab,cd', ',', { ...DEFAULTS, bytes: 1 })).toHaveLength(1);
});

test('each refusal of csv is the kind this package names it', () => {
    const kind = (read: () => unknown): unknown => {
        try {
            read();
        } catch (error) {
            return (error as { readonly kind?: unknown }).kind;
        }
        return undefined;
    };
    expect(kind(() => rows('a\nb,"c\nd\n', ',', DEFAULTS))).toBe('malformed');
    expect(kind(() => rows('a\nb\nc', ',', { ...DEFAULTS, lines: 2 }))).toBe('too_many_lines');
    expect(kind(() => rows('ab\nab,cde', ',', { ...DEFAULTS, line: 4 }))).toBe('line_too_long');
    expect(kind(() => rows('ab\nab,cde', ',', { ...DEFAULTS, field: 2 }))).toBe('field_too_long');
    expect(kind(() => rows('a,b,c\nd,e,f,g', ',', { ...DEFAULTS, cells: 3 }))).toBe(
        'too_many_cells',
    );
    expect(kind(() => rows('a,b\nc,d', ',', { ...DEFAULTS, file_cells: 3 }))).toBe(
        'too_many_file_cells',
    );
    // A limit past what a number holds exactly is none a text reaches.
    expect(rows('a,b', ',', { ...DEFAULTS, lines: 2 ** 62, cells: 2 ** 62 })).toHaveLength(1);
    // What a text already read cannot be refused for is named all the same.
    expect(refused(new CsvError('too_large', { most: 3 })).kind).toBe('too_large');
    expect(refused(new CsvError('not_text', { line: 1, at: 0 })).kind).toBe('not_text');
});

test('what goes wrong that is no refusal of csv is passed on as it is', () => {
    const broken = new RangeError('out of memory');
    const spies = [
        vi.spyOn(Reading.prototype, 'text').mockImplementation(() => {
            throw broken;
        }),
        vi.spyOn(Reading.prototype, 'windows1252').mockImplementation(() => {
            throw broken;
        }),
    ];
    try {
        expect(() => rows('a,b', ',', DEFAULTS)).toThrow(broken);
        expect(() => decode(Uint8Array.of(0x61))).toThrow(broken);
    } finally {
        for (const spy of spies) {
            spy.mockRestore();
        }
    }
});
