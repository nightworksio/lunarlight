import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test, vi } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Days, MOST_BYTES, Part, ScheduleError, Weekly } from '../src/index.ts';
import { DAYS_AFTER, DAYS_BEFORE } from '../src/weekly.ts';

const utc = (written: string): Date => new Date(written);

function refusal(read: () => unknown): string {
    try {
        read();
    } catch (error) {
        if (error instanceof ScheduleError) {
            return error.kind;
        }
        throw error;
    }
    throw new Error('it was read');
}

/** The stretch `window` answers for `at`, as its start and end written in UTC. */
function stretch(window: Weekly, at: string): [string, string] {
    const found = window.stretch(utc(at));
    if (found === undefined) {
        throw new Error(`${at} has no stretch`);
    }
    return [found.start.toISOString(), found.end.toISOString()];
}

test('a run named many times is placed as often as one named once', () => {
    // How often a zone is read through `Intl` to answer the stretch of `text`.
    const read = (text: string): number => {
        const window = Weekly.parse(text, 'Europe/Amsterdam');
        const parts = vi.spyOn(Intl.DateTimeFormat.prototype, 'formatToParts');
        const found = stretch(window, '2026-01-05T08:30:00Z');
        const times = parts.mock.calls.length;
        parts.mockRestore();
        expect(found).toEqual(['2026-01-05T08:00:00.000Z', '2026-01-05T09:00:00.000Z']);
        return times;
    };
    const once = 'Mon 09:00-10:00';
    expect(read(Array.from({ length: 50 }, () => once).join(';'))).toBe(read(once));
    // Two that overlap are one too, whichever ends last.
    expect(read('Mon 09:00-09:40;Mon 09:20-10:00')).toBe(read(once));
    expect(read('Mon 09:00-10:00;Mon 09:20-09:40')).toBe(read(once));
});

test("the days a stretch is looked for are the crate's", () => {
    const table = tables('schedule');
    expect(table['WEEKLY_DAYS_BEFORE']).toBe(DAYS_BEFORE);
    expect(table['WEEKLY_DAYS_AFTER']).toBe(DAYS_AFTER);
});

describe('Days', () => {
    test('days are named alone or as ranges in any case', () => {
        expect(Days.parse('Mon-Fri')).toEqual(Days.of([1, 2, 3, 4, 5]));
        expect(Days.parse('sat,SUN')).toEqual(Days.of([6, 0]));
        expect(Days.parse('Tue')).toEqual(Days.of([2]));
        expect(Days.parse('Mon-Mon')).toEqual(Days.of([1]));
        expect(Days.parse('Mon,Mon,Wed')).toEqual(Days.of([1, 3]));
        expect(Days.parse('Mon-Sun')).toEqual(Days.EVERY);
    });

    test('a range runs past Sunday as a week does', () => {
        expect(Days.parse('Fri-Mon')).toEqual(Days.of([5, 6, 0, 1]));
        expect(Days.parse('Sun-Sat')).toEqual(Days.EVERY);
        expect(Days.parse('Tue-Mon')).toEqual(Days.EVERY);
    });

    test.each([
        '',
        'Mon,',
        ',Mon',
        'Monday',
        'Mo',
        'Mon-',
        '-Fri',
        'Mon-Tue-Wed',
        'Mon Tue',
        ' Mon',
        '1-5',
        '*',
        'MOＮ',
    ])('%j names no days', (text) => {
        expect(refusal(() => Days.parse(text))).toBe('days');
    });

    test('a set of days says which it holds, Sunday as 0', () => {
        const weekend = Days.parse('Sat,Sun');
        expect([0, 1, 2, 3, 4, 5, 6].map((day) => weekend.holds(day))).toEqual([
            true,
            false,
            false,
            false,
            false,
            false,
            true,
        ]);
        expect(weekend.isEmpty()).toBe(false);
        expect(Days.NONE.isEmpty()).toBe(true);
        expect(Days.of([])).toEqual(Days.NONE);
        // A day given twice is among them once, not taken back out.
        expect(Days.of([1, 1])).toEqual(Days.of([1]));
    });

    test.each([-1, 7, 0.5, Number.NaN])('%d is no day of the week', (day) => {
        expect(() => Days.of([day])).toThrow(`${String(day)} is no day of the week`);
        expect(() => Days.EVERY.holds(day)).toThrow(RangeError);
    });

    test.each([
        ['Mon-Fri', 'Mon-Fri'],
        ['Wed,Mon,Thu', 'Mon,Wed-Thu'],
        ['Fri-Mon', 'Mon,Fri-Sun'],
        ['Sun-Sat', 'Mon-Sun'],
        ['sat,sun', 'Sat-Sun'],
        ['Tue', 'Tue'],
        ['Sun', 'Sun'],
        ['Mon,Wed,Fri', 'Mon,Wed,Fri'],
    ])('%s is written %s', (read, written) => {
        expect(Days.parse(read).toString()).toBe(written);
        expect(Days.parse(written)).toEqual(Days.parse(read));
    });

    test('no day is written as nothing', () => {
        expect(Days.NONE.toString()).toBe('');
    });
});

describe('Part', () => {
    test('a part is days and a window, or the whole of each day', () => {
        const nights = Part.parse('Mon-Fri 22:00-07:00');
        expect(nights.days).toEqual(Days.parse('Mon-Fri'));
        expect(nights.hours).toEqual([22 * 60, 7 * 60]);
        expect(nights.toString()).toBe('Mon-Fri 22:00-07:00');
        const weekend = Part.parse('Sat,Sun');
        expect(weekend.hours).toBeUndefined();
        expect(weekend.toString()).toBe('Sat-Sun');
        expect(Part.parse(' \tsat\t7:05 - 9:30 ').toString()).toBe('Sat 07:05-09:30');
        expect(Part.parse('Mon  22:00-07:00')).toEqual(
            Part.between(Days.parse('Mon'), 22 * 60, 7 * 60),
        );
    });

    test.each([
        ['', 'days'],
        ['Mon,Tue,', 'days'],
        ['Mon, Tue 22:00-07:00', 'days'],
        ['Moon 25:00-07:00', 'days'],
        ['Monday 22:00-07:00', 'days'],
        ['22:00-07:00', 'days'],
        ['Mon 22:00', 'window'],
        ['Mon 22:00-07:00 extra', 'window'],
        ['Mon 24:00-07:00', 'time'],
        ['Mon 22:00-22:00', 'no_width'],
    ])('%j is refused as %s', (text, kind) => {
        expect(refusal(() => Part.parse(text))).toBe(kind);
    });

    test('a part is refused past the bound, by its bytes', () => {
        const long = `Mon${' '.repeat(MOST_BYTES)}`;
        expect(refusal(() => Part.parse(long))).toBe('too_long');
        expect(Part.parse(long.slice(0, MOST_BYTES)).toString()).toBe('Mon');
        expect(refusal(() => Part.parse(`Mon${'é'.repeat(511)}`))).toBe('too_long');
    });

    test('a part is made from days and minutes', () => {
        expect(refusal(() => Part.whole(Days.NONE))).toBe('days');
        expect(refusal(() => Part.between(Days.NONE, 0, 60))).toBe('days');
        expect(refusal(() => Part.between(Days.EVERY, 1440, 60))).toBe('time');
        expect(refusal(() => Part.between(Days.EVERY, 60, 1440))).toBe('time');
        expect(refusal(() => Part.between(Days.EVERY, -1, 60))).toBe('time');
        expect(refusal(() => Part.between(Days.EVERY, 60, 60.5))).toBe('time');
        expect(refusal(() => Part.between(Days.EVERY, 60, 60))).toBe('no_width');
        expect(Part.between(Days.EVERY, 1439, 0).toString()).toBe('Mon-Sun 23:59-00:00');
        expect(Part.between(Days.EVERY, 0, 1439).toString()).toBe('Mon-Sun 00:00-23:59');
        expect(Part.whole(Days.EVERY).hours).toBeUndefined();
    });
});

describe('Weekly', () => {
    test('a window is written as its parts were given', () => {
        const window = Weekly.parse('Mon-Fri 22:00-07:00;sat,sun', 'UTC');
        expect(window.toString()).toBe('Mon-Fri 22:00-07:00; Sat-Sun');
        expect(window.parts).toHaveLength(2);
        expect(window.zone).toBe('UTC');
        expect(Weekly.parse(window.toString(), 'UTC')).toEqual(window);
    });

    test.each([
        ['', 'days'],
        ['Mon-Fri 22:00-07:00;', 'days'],
        ['Mon-Fri 22:00-07:00; Sat 25:00-07:00; Moon', 'time'],
        ['Mon-Fri 22:00-07:00, Sat-Sun', 'window'],
        [`Mon${' '.repeat(MOST_BYTES)}`, 'too_long'],
        // Each part within the bound, and the window past it.
        [Array.from({ length: 300 }, () => 'Mon').join(';'), 'too_long'],
    ])('%j is refused as %s', (text, kind) => {
        expect(refusal(() => Weekly.parse(text, 'UTC'))).toBe(kind);
    });

    test('a zone Intl does not know is refused', () => {
        expect(() => Weekly.parse('Sat', 'Mars/Olympus')).toThrow(RangeError);
    });

    test('parts that touch are one stretch', () => {
        const window = Weekly.parse('Mon-Fri 22:00-07:00; Sat-Sun', 'UTC');
        const weekend = ['2026-01-16T22:00:00.000Z', '2026-01-19T00:00:00.000Z'];
        for (const at of [
            '2026-01-16T22:00:00Z',
            '2026-01-17T06:59:00Z',
            '2026-01-17T07:00:00Z',
            '2026-01-18T12:00:00Z',
            '2026-01-18T23:59:59Z',
        ]) {
            expect(stretch(window, at)).toEqual(weekend);
            expect(window.holds(utc(at))).toBe(true);
            expect(window.ends(utc(at))?.toISOString()).toBe(weekend[1]);
        }
        expect(stretch(window, '2026-01-16T12:00:00Z')).toEqual(weekend);
        expect(window.holds(utc('2026-01-16T12:00:00Z'))).toBe(false);
        expect(window.ends(utc('2026-01-16T12:00:00Z'))).toBeUndefined();
        expect(stretch(window, '2026-01-19T00:00:00Z')).toEqual([
            '2026-01-19T22:00:00.000Z',
            '2026-01-20T07:00:00.000Z',
        ]);
    });

    test('parts that overlap are one stretch as long as both', () => {
        const window = Weekly.parse('Mon 09:00-12:00; Mon 11:00-17:00; Mon 10:00-11:00', 'UTC');
        expect(stretch(window, '2026-01-12T10:00:00Z')).toEqual([
            '2026-01-12T09:00:00.000Z',
            '2026-01-12T17:00:00.000Z',
        ]);
    });

    test('a stretch runs on past the end of the week', () => {
        const joined = ['2026-01-18T22:00:00.000Z', '2026-01-20T00:00:00.000Z'];
        expect(
            stretch(Weekly.parse('Mon; Sun 22:00-07:00', 'UTC'), '2026-01-19T12:00:00Z'),
        ).toEqual(joined);
        expect(
            stretch(Weekly.parse('Mon; Sun 22:00-00:00', 'UTC'), '2026-01-19T12:00:00Z'),
        ).toEqual(joined);
    });

    test.each([
        'Mon-Sun',
        'Fri-Thu',
        'Mon-Sun 00:00-12:00; Mon-Sun 12:00-00:00',
        'Mon 06:00-23:00; Tue-Sun; Sun 23:00-06:00; Mon 22:00-02:00',
        'Sun 12:00-00:00; Mon-Sat; Sun 00:00-12:00',
        'Mon-Sun 12:00-11:59; Mon-Sun 11:59-12:00',
    ])('%j holds the whole week and is refused', (text) => {
        expect(refusal(() => Weekly.parse(text, 'UTC'))).toBe('always');
    });

    test('a window of all but a minute ends at that minute', () => {
        const window = Weekly.parse(
            'Mon 06:00-23:00; Tue-Sun; Sun 23:00-06:00; Mon 22:00-23:59',
            'UTC',
        );
        expect(window.holds(utc('2026-01-19T23:59:30Z'))).toBe(false);
        expect(stretch(window, '2026-01-19T12:00:00Z')).toEqual([
            '2026-01-13T00:00:00.000Z',
            '2026-01-19T23:59:00.000Z',
        ]);
    });

    test('a window of all but a minute of each day is not the whole week', () => {
        const window = Weekly.parse('Mon-Sun 00:00-23:59', 'UTC');
        expect(window.holds(utc('2026-01-19T23:59:30Z'))).toBe(false);
    });

    test('parts are taken in the order of the week, whatever order they are given in', () => {
        const window = Weekly.parse('Mon 10:00-11:00; Mon 00:00-01:00', 'UTC');
        expect(stretch(window, '2026-01-19T00:30:00Z')).toEqual([
            '2026-01-19T00:00:00.000Z',
            '2026-01-19T01:00:00.000Z',
        ]);
    });

    test('a stretch the clocks skip is passed over for the one a week on', () => {
        // Samoa skipped the 30th of December 2011, a Friday, going from UTC−10 to UTC+14.
        const window = Weekly.parse('Fri 10:00-11:00', 'Pacific/Apia');
        expect(stretch(window, '2011-12-23T22:00:00Z')).toEqual([
            '2012-01-05T20:00:00.000Z',
            '2012-01-05T21:00:00.000Z',
        ]);
    });

    test('a window of no part holds nothing', () => {
        const window = Weekly.of([], 'UTC');
        expect(window.stretch(utc('2026-01-19T12:00:00Z'))).toBeUndefined();
        expect(window.holds(utc('2026-01-19T12:00:00Z'))).toBe(false);
        expect(window.ends(utc('2026-01-19T12:00:00Z'))).toBeUndefined();
        expect(window.toString()).toBe('');
    });

    test('whether it holds now is read from the clock', () => {
        const window = Weekly.parse('Sat-Sun', 'UTC');
        expect(window.holdsNow(new StoppedClock(utc('2026-01-17T12:00:00Z')))).toBe(true);
        expect(window.holdsNow(new StoppedClock(utc('2026-01-16T12:00:00Z')))).toBe(false);
    });

    test('a stretch the clocks join starts two weeks back', () => {
        // A week but for a minute on Sunday, 02:30, which is skipped on 29 March 2026, when
        // Amsterdam's clocks go from 02:00 to 03:00: the weeks either side are one stretch.
        const window = Weekly.parse(
            'Sun 02:31-00:00; Mon-Sat; Sun 00:00-02:30',
            'Europe/Amsterdam',
        );
        const joined = ['2026-03-22T01:31:00.000Z', '2026-04-05T00:30:00.000Z'];
        expect(stretch(window, '2026-03-23T12:00:00Z')).toEqual(joined);
        expect(stretch(window, '2026-04-04T23:00:00Z')).toEqual(joined);
    });

    test('parts the clocks bring together are one stretch', () => {
        const window = Weekly.parse('Sat 22:00-02:10; Sun 02:40-08:00', 'Europe/Amsterdam');
        const spring = ['2026-03-28T21:00:00.000Z', '2026-03-29T06:00:00.000Z'];
        expect(stretch(window, '2026-03-28T22:00:00Z')).toEqual(spring);
        expect(stretch(window, '2026-03-29T03:00:00Z')).toEqual(spring);
        expect(stretch(window, '2026-04-04T22:00:00Z')).toEqual([
            '2026-04-04T20:00:00.000Z',
            '2026-04-05T00:10:00.000Z',
        ]);
    });

    test('runs that touch are one from the first, which has no end past the year 9999', () => {
        // The last day there is is a Friday, so the run from Sunday to Friday ends past it: none of
        // its days is a stretch of its own, whether they touch within the week or round its end.
        const from = utc('9999-12-25T12:00:00Z');
        for (const text of ['Mon-Fri', 'Sun-Fri; Sat 10:00-11:00']) {
            expect(Weekly.parse(text, 'UTC').stretch(from), text).toBeUndefined();
        }
        const days = Weekly.parse('Sun-Wed; Sat 10:00-11:00', 'UTC').stretch(from);
        expect(days?.start.toISOString()).toBe('9999-12-26T00:00:00.000Z');
    });

    test('there is no stretch past the year 9999', () => {
        const window = Weekly.parse('Mon-Sun 22:00-07:00', 'UTC');
        expect(window.stretch(utc('9999-12-30T08:00:00Z'))).toBeUndefined();
        expect(window.stretch(utc('+010000-01-02T00:00:00Z'))).toBeUndefined();
        expect(stretch(window, '9999-12-29T23:00:00Z')).toEqual([
            '9999-12-29T22:00:00.000Z',
            '9999-12-30T07:00:00.000Z',
        ]);
    });
});
