// How a number and a list are written in a locale, from the lines of `data.ts`, where the vectors
// do not ask: each answered as ICU4X answers it.
import { expect, test } from 'vitest';

import { Formatter, Message } from '../src/index.ts';

/** What `message` is written as in `locale`, with `$x` where it is given. */
function written(locale: string, message: string, x?: number | readonly string[]): string {
    return new Formatter(locale, { isolate: false })
        .format(Message.parse(message), x === undefined ? {} : { x })
        .toString();
}

test('a locale is looked up with its script and region, then without them', () => {
    const locales = [
        'az-Latn-IQ',
        'az-IQ',
        'az-Arab',
        'az-Arab-DE',
        'az',
        'pt-AO',
        'pt-Latn-AO',
        'pt-Latn-BR',
        'pt',
        'x-ours',
    ];
    expect(locales.map((locale) => written(locale, '{$x :number}', -1234567.5))).toEqual([
        '-1.234.567,5',
        '-1,234,567.5',
        '-1,234,567.5',
        '-1,234,567.5',
        '-1.234.567,5',
        '-1\u00a0234\u00a0567,5',
        '-1\u00a0234\u00a0567,5',
        '-1.234.567,5',
        '-1.234.567,5',
        '-1,234,567.5',
    ]);
});

test('a numbering system is the value of the keyword nu, where it has one', () => {
    const locales = [
        'en-t-ja',
        'en-u-ca-buddhist',
        'en-u-nu',
        'en-u-nu-arab',
        'en-u-nu-arab-latn',
        'en-u-attr-nu-thai-ca-gregory',
        'en-u-nu-abcd',
        'ar-EG-u-nu-latn',
        'ug-MN-u-nu-arabext',
        'en-u-ca-buddhist-z-nu-arab',
        'en-u-nu-arabext-latn',
        'en-u-nu-arabx-latn',
        'en-u-xnu-thai',
    ];
    expect(locales.map((locale) => written(locale, '{$x :number}', -1234.5))).toEqual([
        '-1,234.5',
        '-1,234.5',
        '-1,234.5',
        '-١,٢٣٤.٥',
        '-1,234.5',
        '-๑,๒๓๔.๕',
        '-1,234.5',
        '\u200e-1,234.5',
        '-۱,۲۳۴.۵',
        '-1,234.5',
        '-1,234.5',
        '-1,234.5',
        '-1,234.5',
    ]);
});

test('the groups of a number are those of the locale, and as many as are asked', () => {
    const groupings = ['auto', 'always', 'min2', 'never'];
    expect(
        groupings.map((grouping) => written('hi', `{$x :number useGrouping=${grouping}}`, 1234567)),
    ).toEqual(['12,34,567', '12,34,567', '12,34,567', '1234567']);
    expect(written('en', '{$x :number useGrouping=min2}', 12345)).toBe('12,345');
    expect(written('pl', '{$x :number}', 1234)).toBe('1234');
    expect(written('en', '{$x :number signDisplay=always}', 12345)).toBe('+12,345');
    expect(written('ar-EG', '{$x :number signDisplay=always}', 1.5)).toBe('\u061c+١٫٥');
});

test('a list is written in its style, with as many items as it has', () => {
    const lists: [string, string, readonly string[], string][] = [
        ['en', '', [], ''],
        ['en', '', ['a'], 'a'],
        ['en', '', ['a', 'b'], 'a and b'],
        ['en', 'or', ['a', 'b', 'c', 'd', 'e'], 'a, b, c, d, or e'],
        ['en', 'unit', ['a', 'b', 'c'], 'a, b, c'],
        ['en', 'x', ['a', 'b', 'c'], 'a, b, and c'],
        ['x-ours', 'unit', ['a', 'b', 'c'], 'a, b, c'],
    ];
    expect(
        lists.map(([locale, style, items]) =>
            written(
                locale,
                style === '' ? '{$x :icu:list}' : `{$x :icu:list style=${style}}`,
                items,
            ),
        ),
    ).toEqual(lists.map(([, , , text]) => text));
});

test('a pattern of a list can depend on the item after it', () => {
    const lists: [string, string, readonly string[], string][] = [
        ['es', '', ['Juan', 'Isabel'], 'Juan e Isabel'],
        ['es', '', ['agua', 'hielo'], 'agua y hielo'],
        ['es', '', ['a', 'b', 'Ignacio'], 'a, b e Ignacio'],
        ['es', '', ['a', 'b', 'Hilario'], 'a, b e Hilario'],
        ['es', 'or', ['siete', 'ocho'], 'siete u ocho'],
        ['es', 'or', ['7', '11.000'], '7 u 11.000'],
        ['es', 'or', ['7', '11,5'], '7 u 11,5'],
        ['es', 'or', ['7', '11.0000'], '7 o 11.0000'],
        ['es', 'or', ['7', '110'], '7 o 110'],
        ['es', 'or', ['7', '11,5.'], '7 o 11,5.'],
        ['es', 'or', ['7', '11 y 12'], '7 u 11 y 12'],
        ['es', 'or', ['a', 'b'], 'a o b'],
        ['es', 'or', ['a', 'año 11'], 'a o año 11'],
        ['es', 'or', ['7', '11,25'], '7 u 11,25'],
        ['es', 'or', ['7', '11,5,'], '7 o 11,5,'],
        ['es', 'or', ['7', '11,25.'], '7 o 11,25.'],
        ['es', 'or', ['7', '11 de 1.000'], '7 u 11 de 1.000'],
        ['es', 'or', ['a', 'hora'], 'a u hora'],
        ['he', '', ['א', 'ב'], 'א וב'],
        ['he', '', ['א', 'Bob'], 'א ו\u2011Bob'],
        ['he', '', ['א', ''], 'א ו'],
    ];
    expect(
        lists.map(([locale, style, items]) =>
            written(
                locale,
                style === '' ? '{$x :icu:list}' : `{$x :icu:list style=${style}}`,
                items,
            ),
        ),
    ).toEqual(lists.map(([, , , text]) => text));
});

test('each condition of a pattern holds for what starts as it says', () => {
    const i = ['i', 'I', 'hi', 'Hi', 'hI', 'HI', 'hio'];
    const noI = ['hia', 'hie', 'hiA', 'hiE', 'hIa', 'a', 'Mario', 'h'];
    expect([...i, ...noI].map((item) => written('es', '{$x :icu:list}', ['a', item]))).toEqual([
        ...i.map((item) => `a e ${item}`),
        ...noI.map((item) => `a y ${item}`),
    ]);
    const o = ['o', 'O', '8', 'ho', 'Ho', 'hO', 'HO'];
    const noO = ['h', 'a', 'Mario'];
    expect(
        [...o, ...noO].map((item) => written('es', '{$x :icu:list style=or}', ['a', item])),
    ).toEqual([...o.map((item) => `a u ${item}`), ...noO.map((item) => `a o ${item}`)]);
    // A letter or a mark of each of the ranges of Hebrew, at its ends, and what is between them.
    const hebrew = [
        '\u0591',
        '\u05c9',
        '\u05d0',
        '\u05ea',
        '\u05ef',
        '\u05f4',
        '\ufb1d',
        '\ufb36',
        '\ufb38',
        '\ufb3c',
        '\ufb3e',
        '\ufb40',
        '\ufb41',
        '\ufb43',
        '\ufb44',
        '\ufb46',
        '\ufb4f',
    ];
    const other = [
        '\u0590',
        '\u05ca',
        '\u05eb',
        '\u05f5',
        '\ufb37',
        '\ufb3d',
        '\ufb42',
        '\ufb45',
        'B',
        'B\u05d0',
    ];
    expect(
        [...hebrew, ...other].map((item) => written('he', '{$x :icu:list}', ['\u05d0', item])),
    ).toEqual([
        ...hebrew.map((item) => `\u05d0 \u05d5${item}`),
        ...other.map((item) => `\u05d0 \u05d5\u2011${item}`),
    ]);
});
