// The times a rule names from a start, as the Rust crate's tests of its walk hold them.
import { days } from '@nightworksio/lunarlight-calendar';
import { expect, test } from 'vitest';

import { Rule } from '../src/rule.ts';
import { DAY } from '../src/value.ts';
import {
    Budget,
    CYCLE,
    type Ends,
    MOST_STEPS_OF_AN_EXPANSION,
    MOST_TIMES,
    MOST_TIMES_OF_AN_EXPANSION,
    type Walked,
    walk as walkWithin,
} from '../src/walk.ts';

/** The wall clock of the day and time given, as seconds from 1970 as if it were UTC's. */
const wall = (year: number, month: number, day: number, hour = 0, minute = 0, second = 0): number =>
    Date.UTC(year, month - 1, day, hour, minute, second) / 1000;

/** The walk's ends: to the end of the day `last`, from the wall clock `from`, and no `UNTIL`. */
function ends(last: readonly [number, number, number], from?: number): Ends {
    return { from, last: ((days(...last) ?? Number.NaN) + 1) * DAY - 1, pastUntil: () => false };
}

/** The walk of `rule` from `start` within `ends`, with the whole budget of an expansion. */
const walk = (rule: Rule, start: number, within: Ends): Walked =>
    walkWithin(rule, start, within, new Budget());

/** A wall clock as ISO 8601 text. */
const iso = (time: number): string => new Date(time * 1000).toISOString().slice(0, 19);

/** The times `text` names from `start` up to the end of `last`, as ISO 8601 text. */
function named(
    text: string,
    start: number,
    last: readonly [number, number, number],
    from?: number,
) {
    const walked = walk(Rule.parse(text), start, ends(last, from));
    return { times: walked.times.map(iso), cutShort: walked.cutShort };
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

test('a walk without a count starts at the period of the time it starts from', () => {
    const start = wall(2000, 1, 1);
    const from = wall(2026, 6, 15);
    // July, August, and the 1st of September, the last day: the 1st of June is before the time the
    // walk starts from, and is not named. The walk ends before October's period, past its last day.
    const monthly = walk(Rule.parse('FREQ=MONTHLY'), start, ends([2026, 9, 1], from));
    expect([monthly.times.map(iso), monthly.offered]).toEqual([
        ['2026-07-01T00:00:00', '2026-08-01T00:00:00', '2026-09-01T00:00:00'],
        3,
    ]);
    // Every third week from the first of January 2000, a Saturday, of weeks from Monday: the walk
    // starts at the last such week that begins on or before the 15th, that of the 8th, whose
    // Saturday the 13th is before the 15th.
    const weekly = named('FREQ=WEEKLY;INTERVAL=3', start, [2026, 9, 1], from).times;
    expect(weekly.slice(0, 2)).toEqual(['2026-07-04T00:00:00', '2026-07-25T00:00:00']);
    // Every second month from January: the walk starts in May, whose 1st is before the 15th.
    expect(named('FREQ=MONTHLY;INTERVAL=2', start, [2026, 9, 1], from).times).toEqual([
        '2026-07-01T00:00:00',
        '2026-09-01T00:00:00',
    ]);
    // Every second year from 2000: 2026 is one of them, and the walk starts in it.
    expect(
        named('FREQ=YEARLY;INTERVAL=2;BYMONTH=7', start, [2029, 9, 1], wall(2026, 1, 1)).times,
    ).toEqual(['2026-07-01T00:00:00', '2028-07-01T00:00:00']);
    // A time to start from before the start starts at the start.
    expect(
        named('FREQ=DAILY;INTERVAL=2', wall(2026, 6, 15), [2026, 6, 19], wall(2026, 1, 1)).times,
    ).toEqual(['2026-06-17T00:00:00', '2026-06-19T00:00:00']);
});

test('a walk names a time at either of its ends and none past them', () => {
    const second = (at: number): number => wall(2026, 6, 1, 0, 0, at);
    const within: Ends = { from: second(3), last: second(5), pastUntil: () => false };
    for (const text of ['FREQ=SECONDLY', 'FREQ=SECONDLY;COUNT=100000000']) {
        const walked = walk(Rule.parse(text), wall(2026, 1, 1), within);
        // The time after the last is offered, and ends the walk.
        expect([walked.times, walked.cutShort, walked.offered]).toEqual([
            [second(3), second(4), second(5)],
            false,
            4,
        ]);
    }
    // Ends at one time name it alone.
    const alone = { from: second(3), last: second(3), pastUntil: () => false };
    expect(
        walk(Rule.parse('FREQ=SECONDLY;COUNT=100000000'), wall(2026, 1, 1), alone).times,
    ).toEqual([second(3)]);
    // A period that starts at the last time is walked, and its time named.
    const daily = { from: wall(2026, 1, 1), last: wall(2026, 1, 3), pastUntil: () => false };
    expect(walk(Rule.parse('FREQ=DAILY'), wall(2026, 1, 1), daily).times).toEqual([
        wall(2026, 1, 2),
        wall(2026, 1, 3),
    ]);
});

test('a dense rule names a late window without the times before it', () => {
    // Five months of seconds, of quarter minutes, or of half hours of every day of a year are each
    // more than a walk names: the times from the window on are found all the same, and nothing
    // before them is kept.
    const start = wall(2026, 1, 1);
    const from = wall(2026, 6, 1);
    for (const text of ['FREQ=SECONDLY', 'FREQ=SECONDLY;COUNT=4294967295']) {
        const walked = walk(Rule.parse(text), start, {
            from,
            last: from + 9,
            pastUntil: () => false,
        });
        expect([walked.times.length, walked.times[0], walked.cutShort, walked.offered]).toEqual([
            10,
            from,
            false,
            11,
        ]);
    }
    const quarters = walk(Rule.parse('FREQ=MINUTELY;BYSECOND=0,15,30,45'), start, {
        from,
        last: from + 59,
        pastUntil: () => false,
    });
    expect(quarters.times).toEqual([from, from + 15, from + 30, from + 45]);
    const list = (count: number, first: number): string =>
        Array.from({ length: count }, (_, at) => at + first).join(',');
    const halves = walk(
        Rule.parse(
            `FREQ=YEARLY;BYMONTH=${list(12, 1)};BYMONTHDAY=${list(31, 1)};BYHOUR=${list(24, 0)};BYMINUTE=0,30`,
        ),
        start,
        { from: wall(2026, 12, 31), last: wall(2026, 12, 31, 0, 59, 59), pastUntil: () => false },
    );
    expect([halves.times.map(iso), halves.cutShort]).toEqual([
        ['2026-12-31T00:00:00', '2026-12-31T00:30:00'],
        false,
    ]);
});

test('a count numbers the times before the time a walk starts from', () => {
    const start = wall(2000, 1, 1);
    const from = wall(2026, 6, 1);
    const counted = (count: number) =>
        walk(Rule.parse(`FREQ=MONTHLY;COUNT=${String(count)}`), start, ends([2026, 9, 1], from));
    // The start and the 316 months to May 2026 are 317 times, each month holding one: a count of
    // them is reached by division and names none from June, offering none; one more names June,
    // and three more the summer, each offered and no time before it.
    expect([counted(317).times, counted(317).offered, counted(316).offered]).toEqual([[], 0, 0]);
    expect(counted(318).times.map(iso)).toEqual(['2026-06-01T00:00:00']);
    const summer = counted(320);
    expect([summer.times.map(iso), summer.offered, summer.cutShort]).toEqual([
        ['2026-06-01T00:00:00', '2026-07-01T00:00:00', '2026-08-01T00:00:00'],
        4,
        false,
    ]);
    // A time before the start is not among those counted.
    expect(named('FREQ=DAILY;COUNT=3', wall(2026, 5, 30, 12), [2026, 6, 30], from).times).toEqual([
        '2026-06-01T12:00:00',
    ]);
});

/** The steps the walk of `text` from `start` within `within` takes from an expansion's budget. */
function stepped(text: string, start: number, within: Ends): [number, Walked] {
    const budget = new Budget();
    const walked = walkWithin(Rule.parse(text), start, within, budget);
    return [MOST_STEPS_OF_AN_EXPANSION - budget.steps, walked];
}

test('a count of periods that each hold as many times is reached by division', () => {
    // From 1600 the days to 2026 are 155,594, past a 400-year cycle: each holds one time, so they
    // are counted, not examined, and the 1st of January 2026 is the 155,595th time.
    const start = wall(1600, 1, 1);
    const window = ends([2026, 1, 2], wall(2026, 1, 1));
    const [steps, walked] = stepped('FREQ=DAILY;COUNT=200000', start, window);
    expect([walked.times.map(iso), walked.cutShort, walked.offered, steps]).toEqual([
        ['2026-01-01T00:00:00', '2026-01-02T00:00:00'],
        false,
        2,
        4,
    ]);
    expect(stepped('FREQ=DAILY;COUNT=155595', start, window)[1].times.map(iso)).toEqual([
        '2026-01-01T00:00:00',
    ]);
    const none = stepped('FREQ=DAILY;COUNT=155594', start, window)[1];
    expect([none.times, none.cutShort, none.offered]).toEqual([[], false, 0]);
    // A count reached in the start's period is reached there, and the walk ends at the next time
    // it offers.
    const one = stepped(
        'FREQ=DAILY;COUNT=1',
        wall(2026, 1, 1),
        ends([2026, 1, 9], wall(2026, 1, 2)),
    )[1];
    expect([one.times, one.offered]).toEqual([[], 1]);
});

test('a period before the window is one step once one of its shape was examined', () => {
    // The 29th of February is in some years and not others, so the years from 1981 to 2027 are
    // examined until one of each of the 27 shapes that are not 1980's was, of 9,861 days, and the
    // other 20 are a step each: with the time of day, 1980, the start's, and 2028, in the window.
    const [leap, leapWalked] = stepped(
        'FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=100',
        wall(1980, 2, 29),
        ends([2028, 12, 31], wall(2028, 1, 1)),
    );
    expect([leapWalked.times.map(iso), leap, leapWalked.checked]).toEqual([
        ['2028-02-29T00:00:00'],
        1 + 366 + 9_861 + 20 + 366,
        366 + 9_861 + 366,
    ]);
    // Each year holds one time on the 1st of January: the start's year is examined, the 45 after
    // it are counted, and 2026 is examined.
    const [yearly, yearlyWalked] = stepped(
        'FREQ=YEARLY;COUNT=100',
        wall(1980, 1, 1),
        ends([2026, 12, 31], wall(2026, 1, 1)),
    );
    expect([yearlyWalked.times.map(iso), yearly]).toEqual([['2026-01-01T00:00:00'], 1 + 366 + 365]);
    // A rule with no count takes no period before the window's but the one that holds it, which is
    // examined: April ends before June, its 30 days, and July is past the last day.
    const quarters = ends([2026, 6, 30], wall(2026, 6, 1));
    expect(stepped('FREQ=MONTHLY;INTERVAL=3', wall(2000, 1, 1), quarters)[0]).toBe(1 + 30);
    // Hundreds of counted rules from decades ago leave the budget to the walks after them.
    const budget = new Budget();
    for (let each = 0; each < 300; each += 1) {
        const walked = walkWithin(
            Rule.parse('FREQ=MONTHLY;BYDAY=MO;COUNT=10000'),
            wall(1980, 1, 7, 9),
            ends([2026, 1, 5], wall(2026, 1, 5)),
            budget,
        );
        expect([walked.times.map(iso), walked.cutShort]).toEqual([['2026-01-05T09:00:00'], false]);
    }
});

test('rules of centuries ago that name nothing pay for every day they look at', () => {
    // February has no 30th, so no year is counted by division: those from 1701 to 2025 are
    // examined until one of each shape was, and the rest are a step each, 10,891 steps for 10,592
    // days. 429 of them are walked whole, and the budget cuts short each after them, every day a
    // rule looked at a step taken before.
    const rule = Rule.parse('FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30;COUNT=5');
    const window = ends([2026, 12, 31], wall(2026, 1, 1));
    const budget = new Budget();
    let [whole, checked] = [0, 0];
    for (let each = 0; each < 1000; each += 1) {
        const before = budget.steps;
        const walked = walkWithin(rule, wall(1700, 2, 1), window, budget);
        expect(walked.times).toEqual([]);
        expect(walked.checked).toBeLessThanOrEqual(before - budget.steps);
        if (!walked.cutShort) {
            whole += 1;
            expect([walked.checked, before - budget.steps]).toEqual([10_592, 10_891]);
        }
        checked += walked.checked;
    }
    expect(whole).toBe(429);
    expect(checked).toBeLessThanOrEqual(MOST_STEPS_OF_AN_EXPANSION);
});

test('a period past the until is examined and ends the walk', () => {
    // Each year to 2032 is counted, 5 of them from one of their shape; a year past the until is
    // examined, though 2036 is of 2008's shape, and its 29th of February ends the walk.
    const until = wall(2032, 12, 31, 23, 59, 59);
    const [steps, walked] = stepped(
        'FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=1000',
        wall(2000, 2, 29),
        { from: wall(2100, 1, 1), last: wall(2101, 1, 1), pastUntil: (at) => at > until },
    );
    expect([walked.times, walked.cutShort, steps, walked.checked]).toEqual([
        [],
        false,
        1 + 366 + 9_866 + 3 * 365 + 366,
        366 + 9_861 + 3 * 365 + 366,
    ]);
});

test('a count reached in a period counted from its shape ends the walk there', () => {
    // The 9th 29th of February from 1980 is 2012's, whose year is of 1984's shape: it is counted
    // in one step and the walk ends there, with no year after it taken.
    const [steps, walked] = stepped(
        'FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=9',
        wall(1980, 2, 29),
        ends([2100, 12, 31], wall(2100, 1, 1)),
    );
    expect([walked.times, walked.cutShort, steps, walked.checked]).toEqual([
        [],
        false,
        10_233,
        10_227,
    ]);
});

test('a count reached by division names what a walk from the start names', () => {
    // Each rule from its start to 2030, and from the 10th of June 2013 on: the second names what
    // the first does from that day, whether its periods each hold as many times or not.
    const start = wall(2000, 1, 15, 9);
    const from = wall(2013, 6, 10);
    const rules = [
        'FREQ=DAILY;COUNT=5000',
        'FREQ=DAILY;COUNT=4900',
        'FREQ=DAILY;INTERVAL=3;COUNT=2000',
        'FREQ=DAILY;BYHOUR=9,17;BYSETPOS=2;COUNT=5000',
        'FREQ=DAILY;BYMONTH=1,6;COUNT=1500',
        'FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=2500',
        'FREQ=WEEKLY;BYDAY=MO,MO,FR;BYHOUR=9,12;COUNT=3000',
        'FREQ=WEEKLY;INTERVAL=2;COUNT=500',
        'FREQ=WEEKLY;BYMONTH=6;COUNT=200',
        'FREQ=MONTHLY;COUNT=200',
        'FREQ=MONTHLY;BYMONTHDAY=1,15,28;COUNT=600',
        'FREQ=MONTHLY;BYMONTHDAY=-1,-28;COUNT=400',
        'FREQ=MONTHLY;BYMONTHDAY=28,-1;COUNT=400',
        'FREQ=MONTHLY;BYMONTHDAY=29;COUNT=200',
        'FREQ=MONTHLY;BYMONTHDAY=-29;COUNT=200',
        'FREQ=MONTHLY;BYMONTHDAY=1,2,3;BYSETPOS=-1;COUNT=200',
        'FREQ=MONTHLY;BYMONTH=1,7;BYMONTHDAY=3;COUNT=60',
        'FREQ=MONTHLY;BYDAY=MO;COUNT=1000',
        'FREQ=YEARLY;COUNT=20',
        'FREQ=YEARLY;BYMONTH=1,7;COUNT=40',
        'FREQ=YEARLY;BYMONTH=1,7;BYMONTHDAY=3,4;COUNT=80',
        'FREQ=YEARLY;BYMONTHDAY=-28;COUNT=200',
        'FREQ=YEARLY;BYMONTHDAY=28,-1;COUNT=400',
        'FREQ=YEARLY;BYYEARDAY=1,100,365;COUNT=50',
        'FREQ=YEARLY;BYYEARDAY=-365,-1;COUNT=30',
        'FREQ=YEARLY;BYYEARDAY=366;COUNT=10',
        'FREQ=YEARLY;BYYEARDAY=-366;COUNT=10',
        'FREQ=YEARLY;BYYEARDAY=1,-1;COUNT=40',
        'FREQ=YEARLY;BYYEARDAY=100;BYMONTH=4;COUNT=40',
        'FREQ=YEARLY;BYWEEKNO=20;COUNT=100',
        'FREQ=YEARLY;BYDAY=MO;COUNT=1000',
    ];
    for (const text of rules) {
        const all = walk(Rule.parse(text), start, ends([2030, 1, 1]));
        const walked = walk(Rule.parse(text), start, ends([2030, 1, 1], from));
        expect([text, walked.times, walked.cutShort, all.cutShort]).toEqual([
            text,
            all.times.filter((time) => time >= from),
            false,
            false,
        ]);
    }
});

test('a period of as many times as every other is counted without being examined', () => {
    // From 2000 to a window in June 2013, and to one a year later: where each period holds as many
    // times, those between are counted and take no step, so the later window costs no more; where
    // one may not, each takes a step, and the year between costs its periods.
    const start = wall(2000, 1, 15, 9);
    const window = (year: number): Ends => ends([year, 6, 10], wall(year, 6, 10));
    const counted: readonly (readonly [string, boolean])[] = [
        ['FREQ=MONTHLY;BYMONTHDAY=28;COUNT=1000', true],
        ['FREQ=MONTHLY;BYMONTHDAY=-28;COUNT=1000', true],
        ['FREQ=MONTHLY;BYMONTHDAY=29;COUNT=1000', false],
        ['FREQ=MONTHLY;BYMONTHDAY=-29;COUNT=1000', false],
        ['FREQ=MONTHLY;BYMONTHDAY=1,-1;COUNT=1000', false],
        ['FREQ=MONTHLY;BYMONTH=6;BYMONTHDAY=1;COUNT=1000', false],
        ['FREQ=MONTHLY;BYDAY=MO;COUNT=1000', false],
        ['FREQ=WEEKLY;BYDAY=MO,FR;COUNT=2000', true],
        ['FREQ=WEEKLY;BYMONTH=6;COUNT=1000', false],
        ['FREQ=DAILY;COUNT=10000', true],
        ['FREQ=DAILY;BYDAY=MO;COUNT=10000', false],
        ['FREQ=YEARLY;BYMONTHDAY=28;COUNT=1000', true],
        ['FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=1000', false],
        ['FREQ=YEARLY;BYYEARDAY=365;COUNT=1000', true],
        ['FREQ=YEARLY;BYYEARDAY=-365;COUNT=1000', true],
        ['FREQ=YEARLY;BYYEARDAY=366;COUNT=1000', false],
        ['FREQ=YEARLY;BYYEARDAY=1;BYMONTH=1;COUNT=1000', false],
        ['FREQ=YEARLY;BYWEEKNO=1;COUNT=1000', false],
        ['FREQ=YEARLY;BYYEARDAY=60;BYMONTHDAY=1;COUNT=1000', false],
        ['FREQ=YEARLY;BYYEARDAY=1;BYWEEKNO=1;COUNT=1000', false],
        ['FREQ=YEARLY;BYYEARDAY=1;BYDAY=MO;COUNT=1000', false],
        ['FREQ=YEARLY;BYMONTHDAY=1;BYDAY=MO;COUNT=1000', false],
        ['FREQ=DAILY;BYMONTHDAY=1;COUNT=10000', false],
    ];
    for (const [text, byDivision] of counted) {
        const [early, earlyWalked] = stepped(text, start, window(2013));
        const [late, lateWalked] = stepped(text, start, window(2014));
        expect([text, earlyWalked.cutShort, lateWalked.cutShort, late === early]).toEqual([
            text,
            false,
            false,
            byDivision,
        ]);
    }
});

test('a count past its until before the time a walk starts from ends there', () => {
    // The days to 2400 are counted by division, and the first time from the window, past the
    // until, ends the walk, rather than four hundred years of days walked to it.
    const start = wall(2000, 1, 1);
    const rule = Rule.parse('FREQ=DAILY;COUNT=1000000');
    const until = walk(rule, start, {
        from: wall(2400, 1, 1),
        last: wall(2400, 2, 1),
        pastUntil: (at) => at > wall(2001, 1, 1),
    });
    expect([until.times, until.cutShort, until.offered]).toEqual([[], false, 1]);
    // So does one past the last.
    const last = walk(rule, start, {
        from: wall(2400, 1, 1),
        last: wall(2001, 1, 1),
        pastUntil: () => false,
    });
    expect([last.times, last.cutShort]).toEqual([[], false]);
});

test('a set position is taken from the time a walk starts from', () => {
    // The first and last Mondays of each month from 2000, from the 10th of June 2026: the 1st of
    // June is passed over, and the 29th is named. Counted, the start and the two of each month to
    // May are 634 times, the 1st of June the 635th.
    const start = wall(2000, 1, 3, 9);
    const from = wall(2026, 6, 10);
    const both = ['2026-06-29T09:00:00', '2026-07-06T09:00:00'];
    for (const count of ['', ';COUNT=637']) {
        expect(
            named(`FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1${count}`, start, [2026, 7, 6], from).times,
        ).toEqual(both);
    }
    expect(
        named('FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1;COUNT=636', start, [2026, 7, 6], from).times,
    ).toEqual(both.slice(0, 1));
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
    expect(CYCLE).toBe((days(2426, 1, 1) ?? Number.NaN) - (days(2026, 1, 1) ?? Number.NaN));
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
        from: undefined,
        last: wall(2027, 1, 1),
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
    // A time to start from before the start starts at the start, and one after it starts the walk
    // there.
    expect(
        named('FREQ=HOURLY;INTERVAL=5', wall(2026, 1, 1, 7), [2026, 1, 1], wall(2025, 1, 1)).times,
    ).toEqual(['2026-01-01T12:00:00', '2026-01-01T17:00:00', '2026-01-01T22:00:00']);
    expect(
        named('FREQ=HOURLY;INTERVAL=5', wall(2026, 1, 1, 7), [2026, 1, 2], wall(2026, 1, 2)).times,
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

test('a period’s times before the start are not offered', () => {
    // Every second of 2026 is a place of its period, and the start is its last: the walk offers it
    // and the next year's first, and no other.
    const start = wall(2026, 12, 31, 23, 59, 59);
    for (const from of [undefined, wall(2026, 1, 1)]) {
        const walked = walk(
            Rule.parse(`FREQ=YEARLY;COUNT=2;${EVERY_SECOND}`),
            start,
            ends([2027, 12, 31], from),
        );
        expect([walked.times.map(iso), walked.offered]).toEqual([['2027-01-01T00:00:00'], 3]);
    }
});

test('a walk takes a step for each day it examines and stops where none are left', () => {
    const start = wall(2026, 1, 1, 9);
    const budget = new Budget(100, 3);
    // A step lays out the one time of day, one examines the start's day, and one the 2nd; the 3rd
    // has none left.
    const walked = walkWithin(Rule.parse('FREQ=DAILY'), start, ends([2026, 1, 10]), budget);
    expect(walked.times.map(iso)).toEqual(['2026-01-02T09:00:00']);
    expect(walked.cutShort).toBe(true);
    expect([budget.times, budget.steps]).toEqual([99, 0]);
    // A walk after it is cut short before it names any.
    const after = walkWithin(Rule.parse('FREQ=WEEKLY'), start, ends([2026, 1, 10]), budget);
    expect([after.times, after.cutShort]).toEqual([[], true]);
});

test('a walk names no more times than its expansion has left', () => {
    const start = wall(2026, 1, 1, 9);
    const budget = new Budget(2, CYCLE);
    const walked = walkWithin(Rule.parse('FREQ=DAILY'), start, ends([2026, 1, 10]), budget);
    expect(walked.times.map(iso)).toEqual(['2026-01-02T09:00:00', '2026-01-03T09:00:00']);
    expect(walked.cutShort).toBe(true);
    // The start's day, the 2nd, the 3rd, and the 4th, whose time is the one there were none left
    // for; and the one time of day.
    expect([budget.times, budget.steps]).toEqual([0, CYCLE - 5]);
    const after = walkWithin(Rule.parse('FREQ=DAILY'), start, ends([2026, 1, 10]), budget);
    expect([after.times, after.cutShort]).toEqual([[], true]);
});

test('a rule of every second lays out the seconds of a day before it walks', () => {
    const start = wall(2026, 1, 1);
    const within = ends([2026, 1, 1]);
    // Every second of a day is laid out, and then the day has no step.
    const budget = new Budget(100, DAY);
    const none = walkWithin(Rule.parse('FREQ=SECONDLY'), start, within, budget);
    expect([none.times, none.cutShort, budget.steps]).toEqual([[], true, 0]);
    // One step short of laying them out, none is laid out at all.
    const short = new Budget(100, DAY - 1);
    const unlaid = walkWithin(Rule.parse('FREQ=SECONDLY'), start, within, short);
    expect([unlaid.cutShort, unlaid.offered, short.steps]).toEqual([true, 0, DAY - 1]);
    // With one more, the day is examined and its times named.
    const enough = new Budget(3, DAY + 1);
    const walked = walkWithin(Rule.parse('FREQ=SECONDLY'), start, within, enough);
    expect(walked.times.map(iso)).toEqual([
        '2026-01-01T00:00:01',
        '2026-01-01T00:00:02',
        '2026-01-01T00:00:03',
    ]);
    expect(walked.cutShort).toBe(true);
    // A rule of days lays out each time of day it names: 2 hours by 3 minutes by 1 second.
    const daily = new Budget();
    walkWithin(
        Rule.parse('FREQ=DAILY;BYHOUR=9,10;BYMINUTE=0,1,2;COUNT=1'),
        wall(2026, 1, 1, 9),
        within,
        daily,
    );
    expect(daily.steps).toBe(MOST_STEPS_OF_AN_EXPANSION - 6 - 1);
    // One step short of its six, none is laid out and no day examined.
    const five = new Budget(100, 5);
    const unlaidDays = walkWithin(
        Rule.parse('FREQ=DAILY;BYHOUR=9,10;BYMINUTE=0,1,2;COUNT=1'),
        wall(2026, 1, 1, 9),
        within,
        five,
    );
    expect([unlaidDays.cutShort, unlaidDays.offered, five.steps]).toEqual([true, 0, 5]);
});

test('the budget of an expansion is its two bounds', () => {
    const budget = new Budget();
    expect([budget.times, budget.steps]).toEqual([
        MOST_TIMES_OF_AN_EXPANSION,
        MOST_STEPS_OF_AN_EXPANSION,
    ]);
    expect(MOST_STEPS_OF_AN_EXPANSION).toBe(CYCLE * 32);
});

test('a budget gives a time or steps while it has them', () => {
    const budget = new Budget(1, 2);
    expect([budget.names(), budget.names()]).toEqual([true, false]);
    expect([budget.takes(3), budget.takes(2), budget.takes(1), budget.takes(0)]).toEqual([
        false,
        true,
        false,
        true,
    ]);
    expect([budget.times, budget.steps]).toEqual([0, 0]);
});

test('a period counted from its shape is a step, and a budget that has none ends the walk', () => {
    const rule = Rule.parse('FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=100');
    const within = ends([2028, 12, 31], wall(2028, 1, 1));
    const spent = (steps: number): Walked =>
        walkWithin(rule, wall(1980, 2, 29), within, new Budget(MOST_TIMES, steps));
    const whole = new Budget();
    walkWithin(rule, wall(1980, 2, 29), within, whole);
    const taken = MOST_STEPS_OF_AN_EXPANSION - whole.steps;
    expect(spent(taken).cutShort).toBe(false);
    // 2027 is the last year counted in one step, before the 366 days of 2028.
    expect(spent(taken - 366).cutShort).toBe(true);
    expect(spent(taken - 367)).toMatchObject({ times: [], cutShort: true });
});
