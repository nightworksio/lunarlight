import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test } from 'vitest';

import { civil, days, daysIn, fromSeconds, leap, weekday } from '../src/calendar.ts';
import { Cron, MOST_BYTES, Quiet, Schedule, ScheduleError, Stretch } from '../src/index.ts';
import { instant, wallOf } from '../src/zone.ts';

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
        ['* 1- * * *', 'value', 'hour'],
        ['@yearly', 'shortcut', undefined],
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
            'the day field holds a step that is not 1 to 31',
        );
        expect(refusal(() => Cron.parse('@reboot')).message).toBe(
            'the shortcut is none of @hourly, @daily, @weekly and @monthly',
        );
        expect(refusal(() => Quiet.parse('22:00-22:00', 'UTC')).message).toBe(
            'the window starts and ends at the same minute',
        );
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

    test('a zone Intl does not know is refused as Intl refuses it', () => {
        expect(() => new Schedule(Cron.parse('@daily'), 'Nowhere/Atall')).toThrow(RangeError);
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

    test('there is no stretch past the year 9999', () => {
        const window = Quiet.parse('22:00-07:00', 'UTC');
        expect(window.stretch(utc('9999-12-30T08:00:00Z'))).toBeUndefined();
        expect(window.holds(utc('+010000-01-02T00:00:00Z'))).toBe(false);
        const late = Quiet.parse('00:00-07:00', 'UTC').stretch(utc('9999-12-29T03:00:00Z'));
        expect(late?.start).toEqual(utc('9999-12-29T00:00:00Z'));
    });
});

describe('the calendar and the zones', () => {
    test('the calendar counts days both ways across every century', () => {
        for (const [year, month, day, count] of [
            [1970, 1, 1, 0],
            [2000, 3, 1, 11_017],
            [1969, 12, 31, -1],
            [-1, 12, 31, -719_529],
            [-9999, 1, 1, -4_371_587],
        ] as const) {
            expect(days(year, month, day)).toBe(count);
            expect(fromSeconds(count * 86_400)).toEqual({
                year,
                month,
                day,
                hour: 0,
                minute: 0,
                second: 0,
            });
            expect(civil(count)).toEqual([year, month, day]);
        }
        expect([weekday(1970, 1, 1), weekday(2032, 2, 29), weekday(-9999, 1, 1)]).toEqual([
            4, 0, 1,
        ]);
        expect([
            daysIn(2000, 2),
            daysIn(2100, 2),
            daysIn(2028, 2),
            daysIn(2026, 4),
            daysIn(2026, 12),
        ]).toEqual([29, 28, 29, 30, 31]);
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
        expect([leap(2000), leap(2100), leap(2028), leap(2026)]).toEqual([
            true,
            false,
            true,
            false,
        ]);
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
