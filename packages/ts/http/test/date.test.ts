import { expect, test } from 'vitest';

import { fixdate } from '../src/date.ts';
import { httpDate, mailDate, writeHttpDate } from '../src/index.ts';

/** The seconds since 1970 of the moment `Date.UTC` names. */
const utc = (...parts: [number, number, number, number?]) => Date.UTC(...parts) / 1000;

test('a second is written as the HTTP date it is read back from', () => {
    const date = 'Sun, 06 Nov 1994 08:49:37 GMT';
    expect(writeHttpDate(784_111_777)).toBe(date);
    expect(writeHttpDate(784_111_777.999)).toBe(date);
    expect(httpDate(date)).toBe(784_111_777);
    expect(writeHttpDate(-62_167_219_200)).toBe('Sat, 01 Jan 0000 00:00:00 GMT');
    expect(writeHttpDate(253_402_207_200.5)).toBe('Thu, 30 Dec 9999 22:00:00 GMT');
    for (const none of [-62_167_219_200.5, 253_402_207_201, Number.NaN]) {
        expect(writeHttpDate(none)).toBeUndefined();
    }
});

test('each day of a week and each month is written by its name, and a year before the year 0 with its sign', () => {
    // The 1st of January 2001 was a Monday.
    expect([0, 1, 2, 3, 4, 5, 6].map((day) => writeHttpDate(978_307_200 + day * 86_400))).toEqual([
        'Mon, 01 Jan 2001 00:00:00 GMT',
        'Tue, 02 Jan 2001 00:00:00 GMT',
        'Wed, 03 Jan 2001 00:00:00 GMT',
        'Thu, 04 Jan 2001 00:00:00 GMT',
        'Fri, 05 Jan 2001 00:00:00 GMT',
        'Sat, 06 Jan 2001 00:00:00 GMT',
        'Sun, 07 Jan 2001 00:00:00 GMT',
    ]);
    expect(
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map((month) =>
            writeHttpDate(utc(2000, month, 28))?.slice(8, 11),
        ),
    ).toEqual(['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']);
    expect(fixdate(-62_167_219_201)).toBe('Fri, 31 Dec -0001 23:59:59 GMT');
    expect(fixdate(-62_198_755_200)).toBe('Fri, 01 Jan -0001 00:00:00 GMT');
    expect(fixdate(1_000_000_000 + 3_723)).toBe('Sun, 09 Sep 2001 02:48:43 GMT');
});

test('every month is read by its name, in any case', () => {
    const months = [
        'Jan',
        'FEB',
        'mar',
        'Apr',
        'May',
        'Jun',
        'jul',
        'Aug',
        'Sep',
        'Oct',
        'Nov',
        'Dec',
    ];
    expect(months.map((month) => mailDate(`1 ${month} 2000 00:00 +0000`))).toEqual(
        months.map((_, at) => utc(2000, at, 1)),
    );
});

test('every obsolete zone is read by its offset', () => {
    const zones = {
        UT: 0,
        GMT: 0,
        Z: 0,
        EST: 5,
        EDT: 4,
        CST: 6,
        CDT: 5,
        MST: 7,
        MDT: 6,
        PST: 8,
        PDT: 7,
    };
    for (const [zone, behind] of Object.entries(zones)) {
        expect(mailDate(`1 Jan 2000 00:00 ${zone}`), zone).toBe(utc(2000, 0, 1, behind));
    }
});

test('a day of the week is followed by its comma, with nothing between', () => {
    expect(mailDate('Mon 11 Jan 2000 00:00 GMT (,)')).toBeUndefined();
    expect(mailDate('Tue , 11 Jan 2000 00:00 GMT')).toBe(utc(2000, 0, 11));
    expect(httpDate(', 11 Jan 2000 00:00:00 GMT')).toBeUndefined();
    expect(httpDate('Tue,\t \t11 Jan 2000 00:00:00 GMT')).toBe(utc(2000, 0, 11));
    expect(mailDate('')).toBeUndefined();
});

test('the seconds are 0 where none are written', () => {
    expect(mailDate('1 Jan 2000 00:00 +0000')).toBe(utc(2000, 0, 1));
    expect(mailDate('1 Jan 2000 00:00:07 +0000')).toBe(utc(2000, 0, 1) + 7);
});

test('what follows the zone is space and one comment, nested, escaped or neither, at most', () => {
    const at = utc(2000, 0, 1);
    const after = (rest: string) => mailDate(`1 Jan 2000 00:00 +0000${rest}`);
    expect(after('(a\\ )')).toBe(at);
    expect(after(' ((a) b) ')).toBe(at);
    expect(after(' (a\\)) ')).toBe(at);
    expect(after(' (a) x')).toBeUndefined();
    expect(after(' x)')).toBeUndefined();
    expect(after(' x(a)')).toBeUndefined();
    expect(after(' ())')).toBeUndefined();
    expect(after(' ((a)')).toBeUndefined();
    expect(after(' (a) (b)')).toBeUndefined();
});
