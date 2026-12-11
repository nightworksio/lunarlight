// The times a rule names from a start, as the Rust crate's tests of its walk hold them.
import { days } from '@nightworksio/lunarlight-bytes';
import { expect, test } from 'vitest';

import { Rule } from '../src/rule.ts';
import { CYCLE, DAY, type Ends, MOST_TIMES, walk } from '../src/walk.ts';

/** The wall clock of the day and time given, as seconds from 1970 as if it were UTC's. */
const wall = (year: number, month: number, day: number, hour = 0, minute = 0, second = 0): number =>
    Date.UTC(year, month - 1, day, hour, minute, second) / 1000;

/** The walk's ends: the last day, the day it skips to, and no `UNTIL`. */
function ends(last: readonly [number, number, number], skipTo?: number): Ends {
    return { lastDay: days(...last), skipTo, pastUntil: () => false };
}

/** The times `text` names from `start` up to the end of `last`, as ISO 8601 text. */
function named(
    text: string,
    start: number,
    last: readonly [number, number, number],
    skipTo?: number,
) {
    const walked = walk(Rule.parse(text), start, ends(last, skipTo));
    return {
        times: walked.times.map((time) => new Date(time * 1000).toISOString().slice(0, 19)),
        cutShort: walked.cutShort,
    };
}

test('the start is not among the times but counts', () => {
    expect(named('FREQ=DAILY;COUNT=3', wall(2026, 1, 1, 9), [2027, 1, 1])).toEqual({
        times: ['2026-01-02T09:00:00', '2026-01-03T09:00:00'],
        cutShort: false,
    });
    // A start the rule does not name counts all the same.
    expect(
        named('FREQ=MONTHLY;BYMONTHDAY=15;COUNT=2', wall(2026, 1, 1), [2027, 1, 1]).times,
    ).toEqual(['2026-01-15T00:00:00']);
    // A walk that has named its count ends there, however far its last day.
    expect(named('FREQ=DAILY;COUNT=3', wall(2026, 1, 1), [9999, 1, 1]).cutShort).toBe(false);
    expect(named('FREQ=HOURLY;COUNT=3', wall(2026, 1, 1), [9999, 1, 1])).toEqual({
        times: ['2026-01-01T01:00:00', '2026-01-01T02:00:00'],
        cutShort: false,
    });
    // A rule of a count of one names no time past the start.
    expect(named('FREQ=DAILY;COUNT=1', wall(2026, 1, 1), [2027, 1, 1]).times).toEqual([]);
});

test('a walk without a count starts at the period of the day it skips to', () => {
    const start = wall(2000, 1, 1);
    const skip = days(2026, 6, 15);
    const monthly = named('FREQ=MONTHLY', start, [2026, 9, 1], skip).times;
    // June, July, August, and the 1st of September, the last day.
    expect(monthly).toEqual([
        '2026-06-01T00:00:00',
        '2026-07-01T00:00:00',
        '2026-08-01T00:00:00',
        '2026-09-01T00:00:00',
    ]);
    const counted = named('FREQ=MONTHLY;COUNT=400', start, [2026, 9, 1], skip).times;
    expect(counted[0]).toBe('2000-02-01T00:00:00');
    // Every third week from the first of January 2000, a Saturday, of weeks from Monday: the walk
    // starts at the last such week that begins on or before the day it skips to, that of the 8th.
    const weekly = named('FREQ=WEEKLY;INTERVAL=3', start, [2026, 9, 1], skip).times;
    expect(weekly.slice(0, 2)).toEqual(['2026-06-13T00:00:00', '2026-07-04T00:00:00']);
    // Every second month from January: the walk starts in May, the second before June.
    expect(named('FREQ=MONTHLY;INTERVAL=2', start, [2026, 9, 1], skip).times).toEqual([
        '2026-05-01T00:00:00',
        '2026-07-01T00:00:00',
        '2026-09-01T00:00:00',
    ]);
    // Every second year from 2000: 2026 is one of them, and its first day is named.
    expect(named('FREQ=YEARLY;INTERVAL=2', start, [2027, 9, 1], skip).times).toEqual([
        '2026-01-01T00:00:00',
    ]);
    expect(named('FREQ=YEARLY;INTERVAL=2;BYMONTH=7', start, [2029, 9, 1], skip).times).toEqual([
        '2026-07-01T00:00:00',
        '2028-07-01T00:00:00',
    ]);
    // A day to skip to before the start skips nothing.
    expect(
        named('FREQ=DAILY;INTERVAL=2', wall(2026, 6, 15), [2026, 6, 19], days(2026, 1, 1)).times,
    ).toEqual(['2026-06-17T00:00:00', '2026-06-19T00:00:00']);
});

test('the days examined end a walk at a cycle of the calendar', () => {
    const start = wall(2026, 1, 1);
    expect(named('FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30', start, [9999, 1, 1])).toEqual({
        times: [],
        cutShort: true,
    });
    expect(named('FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30', start, [9999, 1, 1]).cutShort).toBe(true);
    // Four hundred years of periods are examined, and the 401st is not.
    const yearly = named('FREQ=YEARLY', start, [9999, 1, 1]);
    expect([yearly.times.length, yearly.cutShort]).toEqual([399, true]);
    expect(CYCLE).toBe(days(2426, 1, 1) - days(2026, 1, 1));
    // A walk that ends on its last day within the cycle was not cut short.
    expect(named('FREQ=YEARLY', start, [2425, 1, 1])).toEqual({
        times: expect.any(Array) as unknown,
        cutShort: false,
    });
});

test('a walk names at most its bound of times', () => {
    const walked = walk(Rule.parse('FREQ=SECONDLY'), wall(2026, 1, 1), ends([2027, 1, 1]));
    expect([walked.times.length, walked.cutShort]).toEqual([MOST_TIMES, true]);
    expect(walked.times.at(-1)).toBe(wall(2026, 1, 1) + MOST_TIMES);
    // A rule of days is held to the same bound.
    const daily = walk(Rule.parse('FREQ=DAILY'), wall(2026, 1, 1), ends([9999, 1, 1]));
    expect([daily.times.length, daily.cutShort]).toEqual([MOST_TIMES, true]);
});

test('a walk stops at its until and at the end of the years', () => {
    const start = wall(2026, 1, 1);
    const bounded: Ends = {
        lastDay: days(2027, 1, 1),
        skipTo: undefined,
        pastUntil: (at) => at > wall(2026, 1, 3),
    };
    expect(walk(Rule.parse('FREQ=DAILY'), start, bounded).times).toEqual([
        wall(2026, 1, 2),
        wall(2026, 1, 3),
    ]);
    const late = wall(9999, 12, 30);
    expect(named('FREQ=DAILY', late, [10_000, 2, 1])).toEqual({
        times: ['9999-12-31T00:00:00'],
        cutShort: false,
    });
    expect(named('FREQ=HOURLY;INTERVAL=25', late, [10_000, 2, 1]).times).toEqual([
        '9999-12-31T01:00:00',
    ]);
    // A time on the last day is named, and one past it is not, within a period as across them.
    expect(named('FREQ=MONTHLY;BYMONTHDAY=1,10,11', start, [2026, 1, 10]).times).toEqual([
        '2026-01-10T00:00:00',
    ]);
    expect(named('FREQ=HOURLY;INTERVAL=12', start, [2026, 1, 2]).times).toEqual([
        '2026-01-01T12:00:00',
        '2026-01-02T00:00:00',
        '2026-01-02T12:00:00',
    ]);
});

test('a rule of hours finds its places however long its interval', () => {
    const start = wall(2026, 1, 1);
    expect(named('FREQ=MINUTELY;INTERVAL=1500;COUNT=3', start, [2027, 1, 1]).times).toEqual([
        '2026-01-02T01:00:00',
        '2026-01-03T02:00:00',
    ]);
    expect(named('FREQ=MINUTELY;BYSECOND=60', start, [2026, 1, 2])).toEqual({
        times: [],
        cutShort: false,
    });
    // Every 25 hours is nine o'clock again 24 times later, and each day between holds an hour the
    // rule counts that BYHOUR does not name.
    expect(
        named('FREQ=HOURLY;INTERVAL=25;BYHOUR=9', wall(2026, 1, 1, 9), [2026, 2, 1]).times,
    ).toEqual(['2026-01-26T09:00:00']);
    // An interval that is a whole day is the same time each day.
    expect(
        named('FREQ=HOURLY;INTERVAL=24;COUNT=3', wall(2026, 1, 1, 7), [2027, 1, 1]).times,
    ).toEqual(['2026-01-02T07:00:00', '2026-01-03T07:00:00']);
    // A day to skip to before the start skips nothing, and one after it starts the walk there.
    expect(
        named('FREQ=HOURLY;INTERVAL=5', wall(2026, 1, 1, 7), [2026, 1, 1], days(2025, 1, 1)).times,
    ).toEqual(['2026-01-01T12:00:00', '2026-01-01T17:00:00', '2026-01-01T22:00:00']);
    expect(
        named('FREQ=HOURLY;INTERVAL=5', wall(2026, 1, 1, 7), [2026, 1, 2], days(2026, 1, 2)).times,
    ).toEqual([
        '2026-01-02T03:00:00',
        '2026-01-02T08:00:00',
        '2026-01-02T13:00:00',
        '2026-01-02T18:00:00',
        '2026-01-02T23:00:00',
    ]);
});

test('a day a rule of hours counts no place on is passed over, and is not examined', () => {
    // Every second day: the days between are none of the 400 years' worth a walk examines.
    expect(
        named('FREQ=HOURLY;INTERVAL=48;BYMONTH=2;BYMONTHDAY=30', wall(2026, 1, 1), [2526, 1, 1]),
    ).toEqual({ times: [], cutShort: false });
});

test('a start before 1970 has its time of day as one after it', () => {
    const start = wall(1969, 12, 31, 7, 30, 15);
    expect(named('FREQ=HOURLY;COUNT=3', start, [2027, 1, 1]).times).toEqual([
        '1969-12-31T08:30:15',
        '1969-12-31T09:30:15',
    ]);
    expect(named('FREQ=DAILY;COUNT=2', start, [2027, 1, 1]).times).toEqual(['1970-01-01T07:30:15']);
});

test('a rule of minutes or seconds takes the start’s smaller parts where it names none', () => {
    const start = wall(2026, 1, 1, 7, 30, 15);
    expect(named('FREQ=MINUTELY;INTERVAL=20;COUNT=4', start, [2027, 1, 1]).times).toEqual([
        '2026-01-01T07:50:15',
        '2026-01-01T08:10:15',
        '2026-01-01T08:30:15',
    ]);
    expect(named('FREQ=HOURLY;COUNT=3', start, [2027, 1, 1]).times).toEqual([
        '2026-01-01T08:30:15',
        '2026-01-01T09:30:15',
    ]);
    expect(named('FREQ=SECONDLY;INTERVAL=30;COUNT=3', start, [2027, 1, 1]).times).toEqual([
        '2026-01-01T07:30:45',
        '2026-01-01T07:31:15',
    ]);
    // Of each hour's minutes and seconds, BYSETPOS takes the places it names.
    expect(
        named(
            'FREQ=HOURLY;BYMINUTE=0,20,40;BYSECOND=0,30;BYSETPOS=2,-1;COUNT=5',
            wall(2026, 1, 1),
            [2027, 1, 1],
        ).times,
    ).toEqual([
        '2026-01-01T00:00:30',
        '2026-01-01T00:40:30',
        '2026-01-01T01:00:30',
        '2026-01-01T01:40:30',
    ]);
});

test('a rule of days takes the start’s time of day where it names none, and a second of 60 is none', () => {
    const start = wall(2026, 1, 1, 7, 30, 15);
    expect(named('FREQ=DAILY;COUNT=2', start, [2027, 1, 1]).times).toEqual(['2026-01-02T07:30:15']);
    expect(
        named('FREQ=DAILY;BYHOUR=8,9;BYMINUTE=5;BYSECOND=59,60;COUNT=3', start, [2027, 1, 1]).times,
    ).toEqual(['2026-01-01T08:05:59', '2026-01-01T09:05:59']);
    // BYSETPOS takes places of the period's times, the days' and the times of day's together.
    expect(
        named(
            'FREQ=WEEKLY;BYDAY=MO,TU;BYHOUR=8,9;BYSETPOS=2,-1,-9,5;COUNT=4',
            wall(2026, 1, 5, 8),
            [2027, 1, 1],
        ).times,
    ).toEqual(['2026-01-05T09:00:00', '2026-01-06T09:00:00', '2026-01-12T09:00:00']);
});

test('a period is a year, a month, a week from its first day, or a day', () => {
    // Every second week of weeks from Sunday, from Wednesday the 7th of January 2026.
    expect(
        named('FREQ=WEEKLY;INTERVAL=2;WKST=SU;BYDAY=SU,WE;COUNT=4', wall(2026, 1, 7), [2027, 1, 1])
            .times,
    ).toEqual(['2026-01-18T00:00:00', '2026-01-21T00:00:00', '2026-02-01T00:00:00']);
    expect(
        named('FREQ=WEEKLY;INTERVAL=2;WKST=MO;BYDAY=SU,WE;COUNT=4', wall(2026, 1, 7), [2027, 1, 1])
            .times,
    ).toEqual(['2026-01-11T00:00:00', '2026-01-21T00:00:00', '2026-01-25T00:00:00']);
    // Every 13 months from the 31st of December: a month of no 31st, as February 2028, is passed over.
    expect(
        named('FREQ=MONTHLY;INTERVAL=13;COUNT=3', wall(2025, 12, 31), [2030, 1, 1]).times,
    ).toEqual(['2027-01-31T00:00:00', '2029-03-31T00:00:00']);
});

test('the parts about days pass the days they name, from the start or the end', () => {
    const start = wall(2026, 1, 1);
    const first = (text: string, count = 4) =>
        named(`${text};COUNT=${String(count + 1)}`, start, [2030, 1, 1]).times.map((time) =>
            time.slice(0, 10),
        );
    expect(first('FREQ=YEARLY;BYYEARDAY=1,-1')).toEqual([
        '2026-12-31',
        '2027-01-01',
        '2027-12-31',
        '2028-01-01',
    ]);
    expect(first('FREQ=YEARLY;BYYEARDAY=-366', 1)).toEqual(['2028-01-01']);
    expect(first('FREQ=MONTHLY;BYMONTHDAY=-1', 2)).toEqual(['2026-01-31', '2026-02-28']);
    // The 31st from the end is the first of a month of 31 days.
    expect(first('FREQ=MONTHLY;BYMONTHDAY=-31', 2)).toEqual(['2026-03-01', '2026-05-01']);
    // An nth weekday is counted in its month, or in its year where a yearly rule names no month.
    expect(first('FREQ=MONTHLY;BYDAY=2MO,-1FR', 3)).toEqual([
        '2026-01-12',
        '2026-01-30',
        '2026-02-09',
    ]);
    expect(first('FREQ=YEARLY;BYDAY=1MO,-1SU', 3)).toEqual([
        '2026-01-05',
        '2026-12-27',
        '2027-01-04',
    ]);
    expect(first('FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU', 2)).toEqual(['2026-03-29', '2027-03-28']);
    // The last Friday of 2026 is six days before its end.
    expect(first('FREQ=YEARLY;BYDAY=-1FR', 1)).toEqual(['2026-12-25']);
    // A week number is counted from the week that holds the 4th of January, from either end.
    // Week 1 of 2026 begins on the 29th of December 2025, that of 2027 on the 4th of January.
    // That of 2030 on the 31st of December 2029.
    expect(first('FREQ=YEARLY;BYWEEKNO=1;BYDAY=MO')).toEqual([
        '2027-01-04',
        '2028-01-03',
        '2029-01-01',
        '2029-12-31',
    ]);
    expect(first('FREQ=YEARLY;BYWEEKNO=-1;BYDAY=TH', 2)).toEqual(['2026-12-31', '2027-12-30']);
    // 2026 has 53 weeks, whose last ends in 2027; 2025 has 52.
    expect(first('FREQ=YEARLY;BYWEEKNO=53;BYDAY=FR', 1)).toEqual(['2027-01-01']);
    expect(first('FREQ=YEARLY;BYWEEKNO=53;BYDAY=SA', 1)).toEqual(['2027-01-02']);
    // Of weeks from Sunday, the first week of 2026 is the one from the 4th of January.
    expect(first('FREQ=YEARLY;BYWEEKNO=1;WKST=SU;BYDAY=SU', 1)).toEqual(['2026-01-04']);
});

test('a day of the week is Monday first, and a weekly rule of no days takes the start’s', () => {
    // The first of January 2026 is a Thursday.
    expect(named('FREQ=WEEKLY;COUNT=3', wall(2026, 1, 1), [2027, 1, 1]).times).toEqual([
        '2026-01-08T00:00:00',
        '2026-01-15T00:00:00',
    ]);
    expect(named('FREQ=WEEKLY;BYDAY=MO;COUNT=2', wall(2026, 1, 1), [2027, 1, 1]).times).toEqual([
        '2026-01-05T00:00:00',
    ]);
    expect(DAY).toBe(86_400);
});

/** Every second of every day, as a rule's `BY` parts name them, the leap second among them. */
const EVERY_SECOND = [
    'BYDAY=MO,TU,WE,TH,FR,SA,SU',
    `BYHOUR=${Array.from({ length: 24 }, (_, at) => at).join(',')}`,
    `BYMINUTE=${Array.from({ length: 60 }, (_, at) => at).join(',')}`,
    `BYSECOND=${Array.from({ length: 61 }, (_, at) => at).join(',')}`,
].join(';');

test('a set position reaches its time without the period’s being listed', () => {
    // Every second of a year is 31 million times a period, and four hundred of them are walked:
    // each pick is found by its place alone.
    const start = wall(2026, 1, 1);
    const first = named(`FREQ=YEARLY;BYSETPOS=1;${EVERY_SECOND}`, start, [9999, 1, 1]);
    expect([first.times.length, first.times[0], first.times.at(-1), first.cutShort]).toEqual([
        399,
        '2027-01-01T00:00:00',
        '2425-01-01T00:00:00',
        true,
    ]);
    expect(named(`FREQ=YEARLY;BYSETPOS=-1;COUNT=3;${EVERY_SECOND}`, start, [9999, 1, 1])).toEqual({
        times: ['2026-12-31T23:59:59', '2027-12-31T23:59:59'],
        cutShort: false,
    });
    // With no position, the times are offered one at a time until the count is reached, and the
    // rest of the year is never reached.
    expect(named(`FREQ=YEARLY;COUNT=3;${EVERY_SECOND}`, start, [9999, 1, 1]).times).toEqual([
        '2026-01-01T00:00:01',
        '2026-01-01T00:00:02',
    ]);
});

test('a set position past either end of a period names nothing', () => {
    const start = wall(2026, 1, 5, 9);
    const last = [2026, 1, 12] as const;
    // A week of Monday, Wednesday and Friday holds three times: the third from either end is its
    // first or its last, and the fourth is none.
    expect(named('FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=3,4', start, last).times).toEqual([
        '2026-01-09T09:00:00',
    ]);
    expect(named('FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=-3,-4', start, last).times).toEqual([
        '2026-01-12T09:00:00',
    ]);
    // A place named twice, from the start and from the end, is one time.
    expect(named('FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=-1,2,3', start, last).times).toEqual([
        '2026-01-07T09:00:00',
        '2026-01-09T09:00:00',
    ]);
    // A day of no time of day holds no place to pick.
    expect(named('FREQ=DAILY;BYSECOND=60;BYSETPOS=1', start, last)).toEqual({
        times: [],
        cutShort: false,
    });
});

test('a set position counts across the days and the times of a period', () => {
    // The Mondays of January 2026 at nine and at five: the second time is the 5th at five, and the
    // second from the end the 26th at nine.
    expect(
        named(
            'FREQ=MONTHLY;BYDAY=MO;BYHOUR=9,17;BYMINUTE=0;BYSETPOS=2,-2',
            wall(2026, 1, 5, 9),
            [2026, 2, 28],
        ).times,
    ).toEqual([
        '2026-01-05T17:00:00',
        '2026-01-26T09:00:00',
        '2026-02-02T17:00:00',
        '2026-02-23T09:00:00',
    ]);
});
