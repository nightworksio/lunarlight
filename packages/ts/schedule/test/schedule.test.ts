import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { fromSeconds, seconds, weekday } from '../src/calendar.ts';
import {
    Cron,
    Interval,
    MOST_BYTES,
    MOST_MINUTES,
    Quiet,
    SHORTCUTS,
    Schedule,
    ScheduleError,
    Stretch,
} from '../src/index.ts';
import { MOST_STEPS } from '../src/error.ts';
import { DAYS_AHEAD } from '../src/quiet.ts';
import { formatter, instant, wallOf } from '../src/zone.ts';

const utc = (written: string): Date => new Date(written);

function refusal(read: () => unknown): ScheduleError {
    try {
        read();
    } catch (error) {
        if (error instanceof ScheduleError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was read');
}

test("the constants are the crate's", () => {
    const table = tables('schedule');
    expect(table['MOST_BYTES']).toBe(MOST_BYTES);
    expect(table['MOST_MINUTES']).toBe(MOST_MINUTES);
    expect(table['MOST_STEPS']).toEqual(Object.entries(MOST_STEPS));
    expect(table['SHORTCUTS']).toEqual(Object.entries(SHORTCUTS));
    expect(table['QUIET_DAYS_AHEAD']).toBe(DAYS_AHEAD);
});

describe('Cron', () => {
    test('an expression names the minutes it fires in', () => {
        const cron = Cron.parse('*/15 9-17 * * 1-5');
        expect(cron.names({ year: 2025, month: 3, day: 3, hour: 9, minute: 45 })).toBe(true);
        expect(cron.names({ year: 2025, month: 3, day: 3, hour: 18, minute: 0 })).toBe(false);
        expect(cron.names({ year: 2025, month: 3, day: 2, hour: 9, minute: 45 })).toBe(false);
        expect(cron.names({ year: 2025, month: 3, day: 3, hour: 9, minute: 44 })).toBe(false);
        expect(Cron.parse('0 0 * * 7').values('weekday')).toEqual([0]);
        expect(Cron.parse('0 0 13 * 5').eitherDay()).toBe(true);
        expect(Cron.parse('0 0 13 * */2').eitherDay()).toBe(false);
    });

    test('fields are read as the crate reads them', () => {
        expect(Cron.parse(' \t@hourly \t').values('minute')).toEqual([0]);
        expect(Cron.parse('@yearly').values('month')).toEqual([1]);
        expect(Cron.parse('@annually').values('day')).toEqual([1]);
        expect(Cron.parse('@midnight').values('hour')).toEqual([0]);
        expect(Cron.parse('10-59/20 * * * *').values('minute')).toEqual([10, 30, 50]);
        expect(Cron.parse('*/59 * * * *').values('minute')).toEqual([0, 59]);
        expect(Cron.parse('00000000005 * * * *').values('minute')).toEqual([5]);
        // A day its months never have is enough where a day of the week is too.
        expect(Cron.parse('0 0 30 2 1').eitherDay()).toBe(true);
        // One month or one day that has one is enough.
        expect(Cron.parse('0 0 31 2,3 *').values('month')).toEqual([2, 3]);
        expect(Cron.parse('0 0 1,30 2 *').values('day')).toEqual([1, 30]);
    });

    test('a text past the bound is refused before it is read, by its bytes', () => {
        expect(refusal(() => Cron.parse(`${'0,'.repeat(520)}0 * * * *`)).kind).toBe('too_long');
        expect(refusal(() => Cron.parse(`* * * * * ${'é'.repeat(508)}`)).kind).toBe('too_long');
        expect(Cron.parse('* * * * *'.padEnd(MOST_BYTES)).values('hour')).toHaveLength(24);
    });

    test.each([
        ['99999999999 * * * *', 'out_of_bounds', 'minute'],
        ['*/99999999999 * * * *', 'step', 'minute'],
        ['* * * * 9-1', 'out_of_bounds', 'weekday'],
        ['* * * 1-13 *', 'out_of_bounds', 'month'],
        ['* * 0-5 * *', 'out_of_bounds', 'day'],
        ['* * * * 1-fri', 'name', 'weekday'],
        ['* * * * 5L', 'special', 'weekday'],
        ['* * LW * *', 'special', 'day'],
        ['* * * * Wed', 'name', 'weekday'],
        ['* * 5-0 * *', 'out_of_bounds', 'day'],
        ['* 1- * * *', 'value', 'hour'],
        ['@Yearly', 'shortcut', undefined],
        ['10/20 * * * *', 'step', 'minute'],
        ['70/5 * * * *', 'step', 'minute'],
        ['0 0 1/2 * *', 'step', 'day'],
        ['*/2,5/2 * * * *', 'step', 'minute'],
        ['70-80/5 * * * *', 'out_of_bounds', 'minute'],
        ['0 0 30 2 *', 'never', undefined],
    ])('%s is refused for its reason', (written, kind, field) => {
        const error = refusal(() => Cron.parse(written));
        expect([error.kind, error.field, error.name]).toEqual([kind, field, 'ScheduleError']);
    });

    test('each reason says what it means', () => {
        expect(refusal(() => Cron.parse('60 * * * *')).message).toBe(
            'the minute field holds a number outside 0 to 59',
        );
        expect(refusal(() => Cron.parse('* * */32 * *')).message).toBe(
            'the day field holds a step that is not 1 to 31, or one after a single number',
        );
        expect(refusal(() => Cron.parse('@reboot')).message).toBe(
            'the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually',
        );
        expect(refusal(() => Quiet.parse('22:00-22:00', 'UTC')).message).toBe(
            'the window starts and ends at the same minute',
        );
        expect(refusal(() => Cron.parse('')).message).toBe(
            'the expression has 0 fields where it needs five',
        );
        expect(refusal(() => Cron.parse('1  2\t\t3 4')).message).toBe(
            'the expression has 4 fields where it needs five',
        );
        expect(refusal(() => Cron.parse('1')).message).toBe(
            'the expression has 1 field where it needs five',
        );
    });

    test('each reason says what it means as the crate says it', () => {
        const said: [ScheduleError, string][] = [
            [new ScheduleError('too_long'), 'the text is longer than 1024 bytes'],
            [
                new ScheduleError('fields', undefined, 6),
                'the expression has 6 fields where it needs five',
            ],
            [
                new ScheduleError('shortcut'),
                'the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually',
            ],
            [
                new ScheduleError('name', 'weekday'),
                'the weekday field names a word where it needs a number',
            ],
            [
                new ScheduleError('special', 'day'),
                'the day field holds L, W, # or ?, which this cron does not read',
            ],
            [
                new ScheduleError('value', 'minute'),
                'the minute field holds a part that is no number, range or step',
            ],
            [
                new ScheduleError('out_of_bounds', 'hour'),
                'the hour field holds a number outside 0 to 23',
            ],
            [
                new ScheduleError('backwards', 'month'),
                'the month field holds a range that starts after it ends',
            ],
            [
                new ScheduleError('step', 'minute'),
                'the minute field holds a step that is not 1 to 60, or one after a single number',
            ],
            [new ScheduleError('never'), 'the expression names only days its months never have'],
            [new ScheduleError('window'), 'the window is not two times of day joined by -'],
            [new ScheduleError('time'), 'the window holds an hour past 23 or a minute past 59'],
            [new ScheduleError('no_width'), 'the window starts and ends at the same minute'],
            [new ScheduleError('days'), 'the days are not names of days joined by , and -'],
            [new ScheduleError('always'), 'the window holds every minute of the week'],
            [new ScheduleError('interval'), 'the interval is not 1 to 525600 minutes'],
        ];
        expect(JSON.parse(JSON.stringify(new ScheduleError('step', 'day').said))).toEqual({
            id: 'schedule.kind.step',
            arguments: { field: { id: 'schedule.field.day', arguments: {} }, high: 31 },
        });
        for (const [error, message] of said) {
            expect(error.message).toBe(message);
            // A text longer than is read is said as every reader says it.
            expect(error.said.id).toBe(
                error.kind === 'too_long'
                    ? 'said.refused.text_too_long'
                    : `schedule.kind.${error.kind}`,
            );
        }
    });
});

describe('Schedule', () => {
    test('the next time is read from the clock', () => {
        const daily = new Schedule(Cron.parse('@daily'), 'UTC');
        expect(daily.next(new StoppedClock(utc('2026-01-15T00:00:00Z')))).toEqual(
            utc('2026-01-16T00:00:00Z'),
        );
        expect([daily.zone, daily.cron.values('hour')]).toEqual(['UTC', [0]]);
    });

    test('the times end where the wall clock does', () => {
        const daily = new Schedule(Cron.parse('@daily'), 'UTC');
        expect(daily.nextAfter(utc('9999-12-29T12:00:00Z'))).toEqual(utc('9999-12-30T00:00:00Z'));
        expect(daily.nextAfter(utc('9999-12-30T12:00:00Z'))).toBeUndefined();
        expect([...daily.fires(utc('9999-12-30T12:00:00Z'))]).toEqual([]);
        expect(daily.nextAfter(utc('9999-12-31T23:59:00Z'))).toBeUndefined();
        expect(daily.nextAfter(utc('+010000-01-02T00:00:00Z'))).toBeUndefined();
        const leap = new Schedule(Cron.parse('0 0 29 2 *'), 'UTC');
        expect(leap.nextAfter(utc('9997-03-01T00:00:00Z'))).toBeUndefined();
    });

    test("a zone's formatter is made once, and kept by the zone's name whatever its spelling", () => {
        expect(formatter('Europe/Amsterdam')).toBe(formatter('Europe/Amsterdam'));
        expect(formatter('europe/AMSTERDAM')).toBe(formatter('Europe/Amsterdam'));
        expect(formatter('america/new_york')).toBe(formatter('America/New_York'));
    });

    test('a zone Intl does not know is refused as Intl refuses it', () => {
        expect(() => new Schedule(Cron.parse('@daily'), 'Nowhere/Atall')).toThrow(RangeError);
    });
});

describe('Interval', () => {
    test('the next instant is read from the clock and is never the one asked about', () => {
        const every = new Interval(90);
        expect(every.minutes).toBe(90);
        const at = utc('2026-01-01T01:30:00Z');
        expect(every.next(new StoppedClock(utc('2026-01-01T01:29:59.999Z')))).toEqual(at);
        expect(every.nextAfter(at)).toEqual(utc('2026-01-01T03:00:00Z'));
        expect(new Interval(1).nextAfter(utc('9999-12-30T22:00:00Z'))).toBeUndefined();
    });

    test('an interval is a whole number of minutes, one to those of a year', () => {
        for (const minutes of [0, -1, 1.5, MOST_MINUTES + 1, Number.NaN, Infinity]) {
            expect(refusal(() => new Interval(minutes)).kind).toBe('interval');
        }
        expect([new Interval(1).minutes, new Interval(MOST_MINUTES).minutes]).toEqual([1, 525_600]);
    });
});

describe('Quiet', () => {
    test('a window reads as two times of day', () => {
        const window = Quiet.parse('7:05-9:30', 'UTC');
        expect([window.from, window.to, window.zone, String(window)]).toEqual([
            425,
            570,
            'UTC',
            '07:05-09:30',
        ]);
        expect(String(Quiet.parse(' 22:00\t-07:00 ', 'UTC'))).toBe('22:00-07:00');
        // A time with a blank after it and no `-` is no window, and not one of no width.
        expect(refusal(() => Quiet.parse('7:05 ', 'UTC')).kind).toBe('window');
        expect(refusal(() => Quiet.parse('-7:05', 'UTC')).kind).toBe('window');
        expect(() => Quiet.parse('22:00-07:00', 'Nowhere/Atall')).toThrow(RangeError);
        expect(refusal(() => Quiet.parse(`22:00-07:00${' '.repeat(MOST_BYTES)}`, 'UTC')).kind).toBe(
            'too_long',
        );
    });

    test('a window holds between its ends and says when it ends', () => {
        const window = Quiet.parse('22:00-07:00', 'UTC');
        expect(window.holds(utc('2026-01-15T23:00:00Z'))).toBe(true);
        expect(window.holds(utc('2026-01-15T06:59:59.500Z'))).toBe(true);
        expect(window.holds(utc('2026-01-15T07:00:00Z'))).toBe(false);
        expect(window.ends(utc('2026-01-15T23:00:00Z'))).toEqual(utc('2026-01-16T07:00:00Z'));
        expect(window.ends(utc('2026-01-15T12:00:00Z'))).toBeUndefined();
        expect(window.holdsNow(new StoppedClock(utc('2026-01-15T23:00:00Z')))).toBe(true);
        expect(window.holdsNow(new StoppedClock(utc('2026-01-15T12:00:00Z')))).toBe(false);
        const stretch = new Stretch(utc('2026-01-15T22:00:00Z'), utc('2026-01-16T07:00:00Z'));
        expect(window.stretch(utc('2026-01-15T22:00:00Z'))).toEqual(stretch);
        expect(stretch.holds(utc('2026-01-15T21:59:59.900Z'))).toBe(false);
        expect(stretch.holds(stretch.start)).toBe(true);
        expect(stretch.holds(stretch.end)).toBe(false);
    });

    test('a stretch the clocks skip is passed over for the one two days on', () => {
        // Samoa skipped the 30th of December 2011, a Friday, going from UTC−10 to UTC+14.
        const window = Quiet.parse('10:00-11:00', 'Pacific/Apia');
        expect(window.stretch(utc('2011-12-29T22:00:00Z'))).toEqual(
            new Stretch(utc('2011-12-30T20:00:00Z'), utc('2011-12-30T21:00:00Z')),
        );
    });

    test('there is no stretch before the year -9999', () => {
        const window = Quiet.parse('12:00-13:00', 'UTC');
        expect(window.stretch(utc('-010000-12-31T12:00:00Z'))).toBeUndefined();
    });

    test('there is no stretch past the year 9999', () => {
        const window = Quiet.parse('22:00-07:00', 'UTC');
        expect(window.stretch(utc('9999-12-30T08:00:00Z'))).toBeUndefined();
        expect(window.holds(utc('+010000-01-02T00:00:00Z'))).toBe(false);
        const late = Quiet.parse('00:00-07:00', 'UTC').stretch(utc('9999-12-29T03:00:00Z'));
        expect(late?.start).toEqual(utc('9999-12-29T00:00:00Z'));
    });
});

describe('the calendar and the zones', () => {
    test('a wall clock is counted in seconds both ways across every century', () => {
        for (const [year, month, day, count] of [
            [1970, 1, 1, 0],
            [2000, 3, 1, 11_017],
            [1969, 12, 31, -1],
            [-1, 12, 31, -719_529],
            [-9999, 1, 1, -4_371_587],
        ] as const) {
            const wall = { year, month, day, hour: 0, minute: 0, second: 0 };
            expect(seconds(wall)).toBe(count * 86_400);
            expect(fromSeconds(count * 86_400)).toEqual(wall);
        }
        expect([weekday(1970, 1, 1), weekday(2032, 2, 29), weekday(-9999, 1, 1)]).toEqual([
            4, 0, 1,
        ]);
    });

    test('a date the calendar does not have is refused, not counted as another', () => {
        expect(() => weekday(2023, 2, 29)).toThrow('2023 2 29 is no date');
        expect(() => weekday(2024, 13, 1)).toThrow(RangeError);
        const wall = { year: 2024, month: 4, day: 31, hour: 0, minute: 0 };
        expect(() => seconds(wall)).toThrow('2024 4 31 is no date');
        expect(seconds({ ...wall, day: 30 })).toBe(19_843 * 86_400);
    });

    test('a wall clock is read before the common era and stays in the years jiff holds', () => {
        expect(wallOf('UTC', utc('-000001-12-31T23:59:30Z'))).toEqual({
            year: -1,
            month: 12,
            day: 31,
            hour: 23,
            minute: 59,
            second: 30,
        });
        const first = { year: -9999, month: 1, day: 2, hour: 1, minute: 59, second: 59 };
        expect(instant('UTC', first, 'shift')).toBe(-377_705_023_201);
        expect(instant('UTC', { ...first, second: 58 }, 'jump')).toBeUndefined();
        expect(
            instant('UTC', { year: 10_000, month: 1, day: 1, hour: 0, minute: 0 }, 'jump'),
        ).toBeUndefined();
        expect(
            instant('UTC', { year: -10_000, month: 1, day: 1, hour: 0, minute: 0 }, 'jump'),
        ).toBeUndefined();
        // A year past what a date of JavaScript holds is answered as one past the bounds.
        for (const year of [300_000, -300_000]) {
            expect(
                instant('UTC', { year, month: 1, day: 1, hour: 0, minute: 0 }, 'jump'),
            ).toBeUndefined();
        }
        expect(wallOf('UTC', utc('+010000-01-01T00:00:00Z'))).toBeUndefined();
        expect(fromSeconds(253_402_300_800)).toBeUndefined();
    });

    test('a wall clock is a time the calendar has', () => {
        const day = { year: 2026, month: 1, day: 1, hour: 0, minute: 0 };
        for (const wall of [
            { ...day, month: 0 },
            { ...day, month: 13 },
            { ...day, day: 0 },
            { ...day, month: 2, day: 29 },
            { ...day, hour: -1 },
            { ...day, hour: 24 },
            { ...day, minute: -1 },
            { ...day, minute: 60 },
            { ...day, second: -1 },
            { ...day, second: 60 },
            { ...day, second: 0.5 },
        ]) {
            expect(() => instant('UTC', wall, 'jump')).toThrow(RangeError);
        }
        expect(() => instant('UTC', { ...day, day: 32 }, 'jump')).toThrow(
            '2026 1 32 0 0 0 is no time on a wall clock',
        );
        expect(instant('UTC', { ...day, month: 2, day: 28, second: 59 }, 'jump')).toBe(
            Date.UTC(2026, 1, 28, 0, 0, 59) / 1000,
        );
    });

    test('a time the clocks skip shifts by the gap or happens at the jump', () => {
        const at = (written: string): number => utc(written).getTime() / 1000;
        const skipped = { year: 2026, month: 3, day: 29, hour: 2, minute: 30, second: 15 };
        expect(instant('Europe/Amsterdam', skipped, 'shift')).toBe(at('2026-03-29T01:30:15Z'));
        expect(instant('Europe/Amsterdam', skipped, 'jump')).toBe(at('2026-03-29T01:00:00Z'));
        const repeated = { year: 2026, month: 10, day: 25, hour: 2, minute: 30 };
        for (const gap of ['jump', 'shift'] as const) {
            expect(instant('Europe/Amsterdam', repeated, gap)).toBe(at('2026-10-25T00:30:00Z'));
        }
        const apia = { year: 2011, month: 12, day: 30, hour: 12, minute: 0 };
        expect(instant('Pacific/Apia', apia, 'shift')).toBe(at('2011-12-30T22:00:00Z'));
    });
});
