// The words a list and a number are written with, by what stands next to them and by the line each
// error is on.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { Tag } from '@nightworksio/lunarlight-locale';

import { PluralForms, type Unreadable } from '../src/index.ts';
import { listText, numberText } from '../src/localize.ts';
import { Starts } from '../src/place.ts';

test('Spanish writes u before 11 alone, in threes with a point or without', () => {
    const es = Tag.parse('es');
    const before = (item: string) => listText(es, ['7', item], 'or');
    for (const eleven of ['11', '11000', '11000000', '11.000', '11.000.000', '11,5', '11000,5']) {
        expect(before(eleven), eleven).toBe(`7 u ${eleven}`);
    }
    for (const other of ['110', '1100', '11.00', '11.0000', '11,5,5', '11.000.00']) {
        expect(before(other), other).toBe(`7 o ${other}`);
    }
});

test('a list of none and a list of one are written with nothing between', () => {
    const en = Tag.parse('en');
    expect([listText(en, []), listText(en, ['a']), listText(en, ['', 'b'])]).toEqual([
        '',
        'a',
        ' and b',
    ]);
});

test('a locale of no language is written as none is', () => {
    const number = (tag: string) => numberText(Tag.parse(tag), '-1234567.5', 1);
    expect([number('x-ours'), number('und')]).toEqual(['-1,234,567.5', '-1,234,567.5']);
    // The digits a locale names, wherever among its extensions it names them.
    expect(number('ar-EG-u-nu-latn')).toContain('234');
    expect(number('en-a-foo-u-nu-deva')).toContain('\u0967');
    expect(number('en-a-foo')).toBe('-1,234,567.5');
});

test('an error is on the line after every end that is wholly before it', () => {
    const starts = Starts.of(utf8('a\nb\r\nc\rd\n'));
    const line = (offset: number) => starts.place(offset).line;
    expect(Array.from({ length: 10 }, (_, offset) => line(offset))).toEqual([
        1, 1, 2, 2, 2, 3, 3, 4, 4, 5,
    ]);
    expect(Starts.NONE.place(3).line).toBe(1);
});

test('a header of a catalog has the lines gettext reads, which a lone carriage return ends none of', () => {
    const line = (header: string): unknown => {
        try {
            PluralForms.fromHeader(header);
            return undefined;
        } catch (error) {
            return (error as Unreadable).errors[0]?.place.line;
        }
    };
    expect(line('X: a\rb\nPlural-Forms: nplurals 2;')).toBe(2);
    expect(line('X: a\r\nY: b\nPlural-Forms: nplurals 2;')).toBe(3);
});
