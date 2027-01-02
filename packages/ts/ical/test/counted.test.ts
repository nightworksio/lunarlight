// A rule of a `COUNT` walked from long after its start: what was passed over is counted as if it had
// been named, so the count ends where a walk from the start ends it.
import { days } from '@nightworksio/lunarlight-calendar';
import { expect, test } from 'vitest';

import { Rule } from '../src/rule.ts';
import { DAY } from '../src/value.ts';
import { Budget, type Ends, type Walked, walk } from '../src/walk.ts';

const wall = (year: number, month: number, day: number, hour = 0): number =>
    Date.UTC(year, month - 1, day, hour) / 1000;

/** The walk of `text` from `start` up to 2040, naming what is from `from` on. */
function walked(text: string, start: number, from?: number): Walked {
    const last = ((days(2040, 1, 1) ?? Number.NaN) + 1) * DAY - 1;
    const ends: Ends = { from, last, pastUntil: () => false };
    return walk(Rule.parse(text), start, ends, new Budget());
}

test('a count that ends past the window’s start ends where a walk from the start ends it', () => {
    const start = wall(2000, 1, 15, 9);
    for (const [text, year] of [
        // Each ends within three years of the window's start.
        ['FREQ=WEEKLY;BYMONTH=6;COUNT=61', 2013],
        ['FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR,SA,SU;BYMONTH=6;COUNT=430', 2013],
        ['FREQ=DAILY;BYMONTHDAY=1,2;COUNT=340', 2013],
        ['FREQ=DAILY;BYMONTH=6;COUNT=430', 2013],
        ['FREQ=MONTHLY;BYDAY=MO;BYHOUR=9,17;COUNT=1450', 2013],
        ['FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=170', 2013],
        ['FREQ=MONTHLY;BYDAY=MO;COUNT=1000', 2013],
        ['FREQ=YEARLY;BYDAY=MO;BYHOUR=9,17;COUNT=1450', 2013],
        ['FREQ=HOURLY;COUNT=30', 2000],
        ['FREQ=MINUTELY;BYHOUR=9,10;COUNT=200', 2000],
    ] as const) {
        const from = year === 2000 ? wall(2000, 1, 16, 9) : wall(year, 6, 10);
        const whole = walked(text, start);
        const late = walked(text, start, from);
        expect([text, late.times, late.cutShort]).toEqual([
            text,
            whole.times.filter((time) => time >= from),
            false,
        ]);
        expect(late.times.length, text).toBeGreaterThan(0);
    }
});

test('months of their last day alone are counted without being looked at', () => {
    const start = wall(2000, 1, 31);
    const checked = (text: string) => walked(text, start, wall(2030, 1, 1)).checked;
    const last = checked('FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=362');
    expect(last).toBe(checked('FREQ=MONTHLY;BYMONTHDAY=1;COUNT=362'));
    // The start's month, and those the window holds.
    expect(last).toBeLessThan(200);
    // More than the days of one month, so each that is looked at is counted.
    expect(last).toBeGreaterThan(31);
});
