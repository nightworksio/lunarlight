// What `:date`, `:time` and `:datetime` do that the vectors do not ask, in Dutch, whose times have
// no day period: V8 writes a space where CLDR has a narrow one before `PM`, as the vectors' runner
// says.
import { expect, test } from 'vitest';

import { type Call, Formatter, Message } from '../src/index.ts';

/** What `message` is written as in `locale`, with `$d` where it is given, and its errors' kinds. */
function formatted(message: string, d?: string, locale = 'nl'): [string, string[]] {
    const done = new Formatter(locale, { isolate: false }).format(
        Message.parse(message),
        d === undefined ? {} : { d },
    );
    return [done.toString(), done.errors().map(({ kind }) => kind)];
}

test('a date is text in the shape of ISO 8601, with a time and an offset where it has them', () => {
    const refused = [
        '2026-02-30',
        '0000-01-02',
        '2026-13-01',
        '2026-00-10',
        '26-01-02',
        '2026-01',
        '2026-01-02T24:00:00',
        '2026-01-02T15:60:00',
        '2026-01-02T15:04:61',
        '2026-01-02T15:04',
        '2026-01-02T1:04:06',
        '2026-01-02T15:04:06:07',
        '2026-01-02T15:04:06.',
        '2026-01-02T15:04:06.1234',
        '2026-01-02T15:04:06+0200',
        '2026-01-02T15:04:06+02',
        '2026-01-02T15:04:06UTC',
        '2026-01-02-03',
        '+2026-01-02',
        '2026-01-02 ',
    ];
    const message = '{$d :datetime timePrecision=second}';
    expect(refused.map((d) => formatted(message, d))).toEqual(
        refused.map(() => ['{$d}', ['bad_operand']]),
    );
    expect(formatted('{:date}')).toEqual(['{:date}', ['bad_operand']]);
    expect(formatted('{1 :date}')).toEqual(['{|1|}', ['bad_operand']]);
    expect(formatted(message, '2026-01-02T15:04:06.123+01:00')).toEqual([
        '2 jan 2026, 15:04:06',
        [],
    ]);
    expect(formatted(message, '0001-01-01')).toEqual(['1 jan 1, 00:00:00', []]);
    expect(formatted(message, '2024-02-29')).toEqual(['29 feb 2024, 00:00:00', []]);
});

test('a leap second is the 60th, in the digits of the locale', () => {
    const message = '{$d :time precision=second}';
    expect(formatted(message, '2016-12-31T23:59:60Z')).toEqual(['23:59:60', []]);
    expect(formatted(message, '2016-12-31T23:59:60', 'nl-u-nu-arab')).toEqual(['٢٣:٥٩:٦٠', []]);
});

test('each field of a date is written in each length', () => {
    const fields = [
        ['weekday', 'vrijdag', 'vr', 'vr'],
        ['day-weekday', 'vrijdag 2', 'vr 2', 'vr 2'],
        ['month-day', '2 januari', '2 jan', '2-1'],
        ['month-day-weekday', 'vrijdag 2 januari', 'vr 2 jan', 'vr 2-1'],
        ['year-month-day', '2 januari 2026', '2 jan 2026', '02-01-2026'],
        ['year-month-day-weekday', 'vrijdag 2 januari 2026', 'vr 2 jan 2026', 'vr 2-1-2026'],
    ];
    const lengths = ['long', 'medium', 'short'];
    expect(
        fields.map(([field]) =>
            lengths.map(
                (length) =>
                    formatted(
                        `{$d :date fields=${String(field)} length=${length}}`,
                        '2026-01-02',
                    )[0],
            ),
        ),
    ).toEqual(fields.map(([, ...texts]) => texts));
    expect(formatted('{$d :date}', '2026-01-02')).toEqual(['2 jan 2026', []]);
    expect(formatted('{$d :date fields=x length=x}', '2026-01-02')).toEqual([
        '2 jan 2026',
        ['bad_option', 'bad_option'],
    ]);
});

test('a time is written to its precision, beside a date or alone', () => {
    const precisions = ['hour', 'minute', 'second'];
    const at = '2026-01-02T15:04:06';
    expect(
        precisions.map(
            (precision) => formatted(`{$d :datetime timePrecision=${precision}}`, at)[0],
        ),
    ).toEqual(['2 jan 2026, 15', '2 jan 2026, 15:04', '2 jan 2026, 15:04:06']);
    expect(
        formatted('{$d :datetime dateFields=month-day dateLength=long timePrecision=second}', at),
    ).toEqual(['2 januari om 15:04:06', []]);
    expect(formatted('{$d :time precision=x}', at)).toEqual(['15:04', ['bad_option']]);
    expect(formatted('{$d :time hour12=true}', at)).toEqual(['3:04 p.m.', []]);
    expect(formatted('{$d :time hour12=false}', at, 'en')).toEqual(['15:04', []]);
});

test('a date gives its calendar, its hours and its zone to the next function, and no more', () => {
    const datetime = '{|2026-01-02T15:04:06| :datetime hour12=true dateLength=long}';
    expect(formatted(`.local $x = ${datetime} {{{$x :time}}}`)).toEqual(['3:04 p.m.', []]);
    const long = '{|2026-01-02| :date length=long}';
    expect(formatted(`.local $x = ${long} {{{$x :date}}}`)).toEqual(['2 jan 2026', []]);
    const buddhist = '{|2026-01-02| :date calendar=buddhist}';
    expect(formatted(`.local $x = ${buddhist} {{{$x :date}}}`)).toEqual(['2 jan 2569 BE', []]);
    const input = '.local $x = {$d :time timeZone=input} {{{$x :time}}}';
    expect(formatted(input, '2026-01-02T15:04:06')).toEqual([
        '15:04',
        ['bad_operand', 'bad_operand'],
    ]);
    expect(formatted('.local $l = {|long|} {{{|2026-01-02| :date length=$l}}}')).toEqual([
        '2 jan 2026',
        ['bad_option'],
    ]);
    expect(formatted('.local $c = {|buddhist|} {{{|2026-01-02| :date calendar=$c}}}')).toEqual([
        '2 jan 2569 BE',
        [],
    ]);
});

test('the options a date gives on are in the order of their names', () => {
    const given: Call[] = [];
    const functions = {
        'x:show': (call: Call) => {
            given.push(call);
            return 'shown';
        },
    };
    const message = Message.parse(
        '.local $x = {|2026-01-02| :date hour12=true} ' +
            '.local $y = {$x :date calendar=gregory} {{{$y :x:show}}}',
    );
    expect(new Formatter('nl', { functions, isolate: false }).format(message).toString()).toBe(
        'shown',
    );
    expect(Object.keys(given[0]?.operand?.options ?? {})).toEqual(['calendar', 'hour12']);
});

test('a calendar is a keyword of Unicode, and one with no value is none', () => {
    expect(formatted('{$d :date calendar=||}', '2026-01-02')).toEqual(['2 jan 2026', []]);
    const refused = ['ab', '|!abc|', '|abc!|', 'abcdefghi', '|abc-x|'];
    expect(
        refused.map((calendar) => formatted(`{$d :date calendar=${calendar}}`, '2026-01-02')),
    ).toEqual(refused.map(() => ['2 jan 2026', ['bad_option']]));
});

test('a time zone is the one of the value, and no other', () => {
    const at = '2026-01-02T15:04:06';
    expect(formatted('{$d :time timeZone=input}', at)).toEqual(['15:04', ['bad_operand']]);
    expect(formatted('{$d :time timeZone=input}', `${at}+02:00`)).toEqual(['15:04', []]);
    expect(formatted('{$d :time timeZone=|Europe/Amsterdam|}', at)).toEqual(['15:04', []]);
    expect(formatted('{$d :time timeZone=UTC}', at)).toEqual(['15:04', []]);
    expect(formatted('{$d :time timeZone=|+01:00|}', `${at}+02:00`)).toEqual([
        '{$d}',
        ['bad_option'],
    ]);
    expect(formatted('{$d :time timeZone=UTC}', `${at}Z`)).toEqual(['15:04', []]);
    const same = [
        ['Z', 'Z'],
        ['|-00:00|', '+00:00'],
        ['UTC', '-00:00'],
        ['|-02:30|', '-02:30'],
    ];
    expect(
        same.map(([zone, offset]) =>
            formatted(`{$d :time timeZone=${String(zone)}}`, `${at}${String(offset)}`),
        ),
    ).toEqual(same.map(() => ['15:04', []]));
    const other = ['|x+02:00|', '|+02:00x|', '|+0200|'];
    expect(other.map((zone) => formatted(`{$d :time timeZone=${zone}}`, `${at}+02:00`))).toEqual(
        other.map(() => ['{$d}', ['bad_option']]),
    );
    expect(formatted('{$d :time timeZoneStyle=long}', at)).toEqual([
        '15:04',
        ['unsupported_operation'],
    ]);
});

test('a locale the runtime has no dates for is written in English', () => {
    expect(formatted('{$d :date}', '2026-01-02', 'tlh')).toEqual(['Jan 2, 2026', []]);
    expect(formatted('{$d :date}', '2026-01-02', 'x-ours')).toEqual(['Jan 2, 2026', []]);
});
