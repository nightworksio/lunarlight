import { expect, test } from 'vitest';

import { rfc2822 } from '../src/date.ts';

// Held to what the signature's reader takes of a date; the shared vectors hold the rest.

const AT = Date.UTC(2027, 0, 15, 8, 0, 0);

test('each weekday and each month is read by its name, in any case', () => {
    const weekdays = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
    weekdays.forEach((weekday, at) => {
        const text = `${weekday.toUpperCase()}, ${String(10 + at)} Jan 2027 08:00 GMT`;
        expect(rfc2822(text), text).toBe(Date.UTC(2027, 0, 10 + at, 8));
    });
    const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'];
    const later = ['Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
    [...months, ...later].forEach((month, at) => {
        expect(rfc2822(`1 ${month} 2027 08:00 GMT`), month).toBe(Date.UTC(2027, at, 1, 8));
    });
});

test('each zone is read by its offset, or by its name', () => {
    const zones: readonly [string, number][] = [
        ['UT', 0],
        ['GMT', 0],
        ['Z', 0],
        ['EST', -5],
        ['EDT', -4],
        ['CST', -6],
        ['CDT', -5],
        ['MST', -7],
        ['MDT', -6],
        ['PST', -8],
        ['PDT', -7],
        ['+0130', 1.5],
        ['-0130', -1.5],
        ['+2559', 25 + 59 / 60],
        // A military zone or any other name of three letters or more is UTC.
        ['A', 0],
        ['ABC', 0],
        ['ABCDE', 0],
    ];
    for (const [zone, hours] of zones) {
        expect(rfc2822(`15 Jan 2027 08:00 ${zone}`), zone).toBe(AT - hours * 3_600_000);
    }
    expect(rfc2822('15 Jan 2027 08:00 z (UTC)')).toBe(AT);
});

test('white space is read between every part, and a comment after the zone', () => {
    const spaced = ' Fri , 15 Jan 2027 08 : 00 : 30 GMT (a ((b)) \\) c) ';
    expect(rfc2822(spaced)).toBe(AT + 30_000);
    expect(rfc2822('15 Jan 2027 08:00 GMT ()')).toBe(AT);
    expect(rfc2822('15 Jan 2027 08:00:60 GMT')).toBe(AT + 59_000);
});

test('a year of two or three digits is of the century RFC 2822 gives it', () => {
    expect(rfc2822('1 Jan 49 08:00 GMT')).toBe(Date.UTC(2049, 0, 1, 8));
    expect(rfc2822('1 Jan 50 08:00 GMT')).toBe(Date.UTC(1950, 0, 1, 8));
    expect(rfc2822('1 Jan 049 08:00 GMT')).toBe(Date.UTC(1949, 0, 1, 8));
    const latest = new Date(Date.UTC(2000, 11, 31, 8));
    latest.setUTCFullYear(9999);
    expect(rfc2822('31 Dec 9999 08:00 GMT')).toBe(latest.getTime());
});

test('what is no date is none', () => {
    for (const wrong of [
        'Fri. 15 Jan 2027 08:00 GMT',
        'Fri 15 Jan 2027 08:00 GMT',
        '1Fri, 15 Jan 2027 08:00 GMT',
        '31 Feb 2027 08:00 GMT',
        '0 Jan 2027 08:00 GMT',
        '15 Jan 2027 08x00 GMT',
        '15 Jan 2027 08:00GMT',
        '15 Jan 2027 08:00:00GMT',
        '15 Jan 2027 08:60 GMT',
        '15 Jan 2027 08:00:61 GMT',
        '15 Jan 2027 08:00 + 100',
        '15 Jan 2027 08:00 +0060',
        '15 Jan 2027 08:00 J',
        '15 Jan 2027 08:00 AB',
        '15 Jan 2027 08:00 123',
        '15 Jan 2027 08:00 1ABC',
        '15 Jan 2027 08:00 ABCDEF',
        '15 Jan 2027 08:00 GMT (a',
        '15 Jan 2027 08:00 GMT (a) x',
        '15 Jan 2027 08:00 GMT ((a)) x',
        // A number short of its digits, cut by the end, or written with a digit beyond ASCII.
        '15 Jan 2027 08:0 GMT',
        '15 Jan 2027 08:00 +01',
        '15 Jan 2027 08:0\u0663 GMT',
        '15 Jan 2027',
        '15 Jan 2',
        '15 Ja',
        '15',
    ]) {
        expect(rfc2822(wrong), wrong).toBeUndefined();
    }
});
