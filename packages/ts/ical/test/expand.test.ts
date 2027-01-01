// The times a calendar's events happen within a window, as the Rust crate's tests of its
// expansion hold them.
import { expect, test } from 'vitest';

import { Calendar, MOST_OCCURRENCES, When, Window } from '../src/index.ts';

/** A calendar of `lines`. */
function calendar(...lines: string[]): Calendar {
    const all = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//T//T//EN', ...lines, 'END:VCALENDAR'];
    return Calendar.read(`${all.join('\r\n')}\r\n`);
}

/** A calendar of one event of `lines`. */
function event(...lines: string[]): Calendar {
    return calendar(
        'BEGIN:VEVENT',
        'UID:a@example.com',
        'DTSTAMP:20260101T000000Z',
        ...lines,
        'END:VEVENT',
    );
}

/** Every zone of the database, by its own name. */
const database = (name: string): string => name;

/** The window from `from` up to `until`, written in ISO 8601. */
const window = (from: string, until: string, floating?: string): Window =>
    new Window(new Date(from), new Date(until), floating);

/** When each occurrence of `file` from `from` up to `until` starts, in ISO 8601. */
function starts(file: Calendar, from: string, until: string): string[] {
    return file
        .occurrences(window(from, until), database)
        .occurrences.map((occurrence) => occurrence.starts.toISOString());
}

/** Amsterdam's clocks as a file defines them, under the name `X`. */
const AMSTERDAM = [
    'BEGIN:VTIMEZONE',
    'TZID:X',
    'BEGIN:DAYLIGHT',
    'DTSTART:19810329T020000',
    'RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU',
    'TZOFFSETFROM:+0100',
    'TZOFFSETTO:+0200',
    'END:DAYLIGHT',
    'BEGIN:STANDARD',
    'DTSTART:19961027T030000',
    'RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU',
    'TZOFFSETFROM:+0200',
    'TZOFFSETTO:+0100',
    'END:STANDARD',
    'END:VTIMEZONE',
];

test('a time ends by the clocks of its end, however far past the window', () => {
    // Nine in the morning on 10 April, after the change of 29 March, of a time a window of two days
    // in March holds the start of.
    const start = 'DTSTART;TZID=X:20260320T090000';
    const old = 'DTSTART;TZID=X:20260101T090000';
    for (const lines of [
        [start, 'DTEND;TZID=X:20260410T090000'],
        [start, 'DTEND:20260410T070000Z'],
        [start, 'DURATION:P21D'],
        [old, 'RDATE;VALUE=PERIOD;TZID=X:20260320T090000/20260410T090000'],
        [old, 'RDATE;VALUE=PERIOD;TZID=X:20260320T090000/P21D'],
    ]) {
        const expansion = calendar(
            ...AMSTERDAM,
            'BEGIN:VEVENT',
            ...lines,
            'END:VEVENT',
        ).occurrences(window('2026-03-19T00:00:00Z', '2026-03-21T00:00:00Z'), () => undefined);
        expect(expansion.occurrences.map((each) => each.ends.toISOString())).toEqual([
            '2026-04-10T07:00:00.000Z',
        ]);
        expect(expansion.cutShort).toBe(false);
    }
});

test('a daily rule with a count is its count of days', () => {
    const file = event(
        'DTSTART;TZID=America/New_York:19970902T090000',
        'RRULE:FREQ=DAILY;COUNT=10',
    );
    const found = starts(file, '1997-01-01T00:00:00Z', '1998-01-01T00:00:00Z');
    expect(found).toHaveLength(10);
    expect([found[0], found[9]]).toEqual(['1997-09-02T13:00:00.000Z', '1997-09-11T13:00:00.000Z']);
});

test('a weekly meeting stays at nine across the change of the clocks', () => {
    const file = event(
        'DTSTART;TZID=Europe/Amsterdam:20261019T090000',
        'DURATION:PT1H',
        'RRULE:FREQ=WEEKLY',
    );
    expect(starts(file, '2026-10-19T00:00:00Z', '2026-11-03T00:00:00Z')).toEqual([
        '2026-10-19T07:00:00.000Z',
        '2026-10-26T08:00:00.000Z',
        '2026-11-02T08:00:00.000Z',
    ]);
});

test('the thirtieth of February ends at the bound of work', () => {
    const file = event('DTSTART;VALUE=DATE:20260101', 'RRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30');
    const year = file.occurrences(window('2026-01-01T00:00:00Z', '2027-01-01T00:00:00Z'), database);
    expect([year.occurrences.length, year.cutShort]).toEqual([1, false]);
    const ever = file.occurrences(window('2026-01-01T00:00:00Z', '9999-01-01T00:00:00Z'), database);
    expect(ever.cutShort).toBe(true);
    const counted = event('DTSTART:20260101T000000Z', 'RRULE:FREQ=SECONDLY');
    const expansion = counted.occurrences(
        window('2026-01-01T00:00:00Z', '2027-01-01T00:00:00Z'),
        database,
    );
    expect(expansion.cutShort).toBe(true);
    expect(expansion.occurrences.length).toBeLessThanOrEqual(MOST_OCCURRENCES);
    expect(expansion.occurrences[0]?.start).toEqual(When.utc(new Date('2026-01-01T00:00:00Z')));
});

test('a rule is walked from the window, however long before it it starts', () => {
    const file = event('DTSTART:15000101T000000Z', 'RRULE:FREQ=HOURLY');
    const expansion = file.occurrences(
        window('2026-01-01T00:00:00Z', '2026-01-01T03:00:00Z'),
        database,
    );
    expect([expansion.occurrences.length, expansion.cutShort]).toEqual([3, false]);
});

test('an occurrence says when and of which event', () => {
    const file = event(
        'DTSTART;TZID=Europe/Amsterdam:20260105T090000',
        'DURATION:PT1H',
        'RRULE:FREQ=DAILY;COUNT=2',
        'SUMMARY:Standup',
    );
    const asked = window('2026-01-05T00:00:00Z', '2026-01-06T00:00:00Z', 'Asia/Tokyo');
    expect([asked.from, asked.until, asked.floating]).toEqual([
        1_767_571_200_000_000_000n,
        1_767_657_600_000_000_000n,
        'Asia/Tokyo',
    ]);
    const [occurrence, ...rest] = file.occurrences(asked, database).occurrences;
    expect(rest).toEqual([]);
    expect(occurrence?.event.summary()).toBe('Standup');
    expect(occurrence?.starts).toEqual(new Date('2026-01-05T08:00:00Z'));
    expect(occurrence?.ends).toEqual(new Date('2026-01-05T09:00:00Z'));
    expect(occurrence?.recurrenceId).toEqual(occurrence?.start);
    expect(occurrence?.end.zone()).toBe('Europe/Amsterdam');
});

test('a window is held to the nanosecond, given as one or as a date', () => {
    // An event taking no time is in a window from its very instant, and not in one from a
    // nanosecond after it, which a date would cut back to that instant.
    const instant = event('DTSTART:20261224T000000Z');
    const at = 1_798_070_400_000_000_000n;
    const found = (from: bigint): number =>
        instant.occurrences(new Window(from, at + 86_400_000_000_000n), database).occurrences
            .length;
    expect([found(at), found(at + 1n), found(at + 500_000n)]).toEqual([1, 0, 0]);
    expect(new Window(new Date('2026-12-24T00:00:00.001Z'), at).from).toBe(at + 1_000_000n);
    // One until a nanosecond after its instant holds it.
    expect(instant.occurrences(new Window(at - 1n, at + 1n), database).occurrences).toHaveLength(1);
    expect(instant.occurrences(new Window(at - 1n, at), database).occurrences).toHaveLength(0);
    expect(() => new Window(new Date(Number.NaN), at)).toThrow(RangeError);
});

test('a window before 1970 is held to the nanosecond as well', () => {
    // Its whole seconds are cut toward 1970, as the crate's are, and the last whole second before
    // its end is the one before the part of a second where it has one.
    const instant = event('DTSTART:19691231T235959Z');
    const at = -1_000_000_000n;
    const found = (from: bigint, until: bigint): number =>
        instant.occurrences(new Window(from, until), database).occurrences.length;
    expect([found(at, at + 1n), found(at + 1n, 0n), found(at - 1n, at)]).toEqual([1, 0, 0]);
    expect([found(at - 500_000_000n, at - 1n), found(at - 2_000_000_000n, at + 1n)]).toEqual([
        0, 1,
    ]);
});

test('a zone neither knows is refused on the line that names it', () => {
    const file = event('SUMMARY:x', 'DTSTART;TZID=Nowhere:20260105T090000');
    const expansion = file.occurrences(
        window('2026-01-05T00:00:00Z', '2026-01-06T00:00:00Z'),
        () => undefined,
    );
    expect(expansion.occurrences).toEqual([]);
    expect(() => expansion.strict()).toThrow(
        expect.objectContaining({ name: 'IcalError', kind: 'zone', line: 8 }),
    );
});

test("a fault of the lookup is the caller's, and passes no event over", () => {
    const file = event('SUMMARY:x', 'DTSTART;TZID=Nowhere:20260105T090000');
    expect(() =>
        file.occurrences(window('2026-01-05T00:00:00Z', '2026-01-06T00:00:00Z'), () => {
            throw new RangeError('no database');
        }),
    ).toThrow(new RangeError('no database'));
});

test('a time past the last instant is none, and an end there ends it at its start', () => {
    // The last instant is 9999-12-30T22:00:00Z, so no wall clock of the last day of the year 9999
    // read in UTC is one.
    const endsPast = event('DTSTART:99991230T000000', 'DTEND:99991231T120000');
    const expansion = endsPast.occurrences(
        new Window(new Date('9999-12-29T00:00:00Z'), new Date(8.64e15)),
        database,
    );
    expect(expansion.occurrences).toHaveLength(1);
    const [occurrence] = expansion.occurrences;
    expect(occurrence?.starts).toEqual(new Date('9999-12-30T00:00:00Z'));
    expect(occurrence?.ends).toEqual(occurrence?.starts);
    const startsPast = event('DTSTART:99991231T000000');
    expect(starts(startsPast, '9999-12-29T00:00:00Z', '9999-12-30T22:00:00Z')).toEqual([]);
});

test('a time whose length ends past the last instant is none', () => {
    // Twenty-three hours from midnight on 30 December 9999 end past the last instant, 22:00 that
    // day, so that time is none: the one time of an event that does not recur, and an RDATE of one
    // that does, whose start a day earlier ends in time.
    const within = new Window(new Date('9999-12-29T00:00:00Z'), new Date(8.64e15));
    const single = event('DTSTART:99991230T000000', 'DURATION:PT23H').occurrences(within, database);
    expect([single.occurrences, single.cutShort]).toEqual([[], false]);
    const recurring = event(
        'DTSTART:99991229T000000',
        'RDATE:99991230T000000',
        'DURATION:PT23H',
    ).occurrences(within, database);
    expect(
        recurring.occurrences.map((occurrence) => [
            occurrence.starts.toISOString(),
            occurrence.ends.toISOString(),
        ]),
    ).toEqual([['9999-12-29T00:00:00.000Z', '9999-12-29T23:00:00.000Z']]);
    expect(recurring.cutShort).toBe(false);
});

test('a time a rule walks to past the last instant is none', () => {
    const daily = event('DTSTART:99991229T000000', 'RRULE:FREQ=DAILY');
    const expansion = daily.occurrences(
        new Window(new Date('9999-12-29T00:00:00Z'), new Date(8.64e15)),
        database,
    );
    expect(expansion.occurrences.map((occurrence) => occurrence.starts.toISOString())).toEqual([
        '9999-12-29T00:00:00.000Z',
        '9999-12-30T00:00:00.000Z',
    ]);
});

test('an override of an event that does not recur is answered beside it', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261224T090000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:20261225T090000Z',
        'DTSTART:20261225T100000Z',
        'END:VEVENT',
    );
    expect(starts(file, '2026-12-24T00:00:00Z', '2026-12-26T00:00:00Z')).toEqual([
        '2026-12-24T09:00:00.000Z',
        '2026-12-25T10:00:00.000Z',
    ]);
});

test('an RDATE or an override past the last instant is passed over', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261224T090000',
        'RRULE:FREQ=DAILY;COUNT=2',
        'RDATE:99991231T000000',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:99991231T000000',
        'DTSTART:20261226T090000',
        'END:VEVENT',
    );
    expect(starts(file, '2026-12-24T00:00:00Z', '2026-12-27T00:00:00Z')).toEqual([
        '2026-12-24T09:00:00.000Z',
        '2026-12-25T09:00:00.000Z',
    ]);
});

test('a time an override moves past the last instant is passed over', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:99991201T000000Z',
        'RRULE:FREQ=DAILY',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID;RANGE=THISANDFUTURE:99991201T000000Z',
        'DTSTART:99991229T000000Z',
        'END:VEVENT',
    );
    expect(starts(file, '9999-12-01T00:00:00Z', '9999-12-30T22:00:00Z')).toEqual([
        '9999-12-29T00:00:00.000Z',
        '9999-12-30T00:00:00.000Z',
    ]);
});

test('a time that ends before it starts lasts nothing', () => {
    for (const lines of [
        ['DTSTART;VALUE=DATE:20261224', 'DTEND;VALUE=DATE:20261223'],
        ['DTSTART:20261224T090000', 'DURATION:-PT1H'],
        ['DTSTART:20261224T090000Z', 'DTEND:20261224T080000Z'],
    ]) {
        const [occurrence] = event(...lines).occurrences(
            window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'),
            database,
        ).occurrences;
        expect([lines, occurrence?.ends]).toEqual([lines, occurrence?.starts]);
    }
});

/** The occurrences of `file` from `from` up to `until`: each start and end, and whether cut short. */
function spans(file: Calendar, from: string, until: string) {
    const expansion = file.occurrences(window(from, until), database);
    return {
        spans: expansion.occurrences.map((each) => [
            each.starts.toISOString().slice(0, 16),
            each.ends.toISOString().slice(0, 16),
        ]),
        cutShort: expansion.cutShort,
    };
}

test('an occurrence that ends before it starts, as no length read back into a fold, is in no window', () => {
    // The RDATE is the second half past two on the clock of the 25th of October in Amsterdam, and
    // a length of no time from it reads the clock back to the first.
    const file = event(
        'DTSTART;TZID=Europe/Amsterdam:20261024T020000',
        'DURATION:PT0S',
        'RDATE:20261025T010000Z',
    );
    expect(spans(file, '2026-10-25T00:30:00Z', '2026-10-25T02:00:00Z').spans).toEqual([]);
    expect(spans(file, '2026-10-24T23:00:00Z', '2026-10-25T02:00:00Z').spans).toEqual([
        ['2026-10-25T01:00', '2026-10-25T00:00'],
    ]);
});

test('an UNTIL of a wall clock ends at that clock, and one of a day at the end of that day', () => {
    const clock = event(
        'DTSTART:20260101T090000',
        'RRULE:FREQ=DAILY;BYHOUR=9,15;UNTIL=20260102T120000',
    );
    expect(starts(clock, '2026-01-01T00:00:00Z', '2026-01-05T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-01T15:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
    ]);
    const day = event('DTSTART;VALUE=DATE:20260101', 'RRULE:FREQ=DAILY;UNTIL=20260103');
    expect(starts(day, '2026-01-01T00:00:00Z', '2026-01-10T00:00:00Z')).toHaveLength(3);
});

test('a component that is no event is not expanded', () => {
    const file = calendar(
        'BEGIN:VTODO',
        'UID:t',
        'DTSTART:20260101T080000Z',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VTODO',
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'END:VEVENT',
    );
    expect(starts(file, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
    ]);
});

test('an override is of the events of its UID alone, and an event of none is its own', () => {
    const twice = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T120000Z',
        'END:VEVENT',
    );
    expect(starts(twice, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-01T12:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
    ]);
    const two = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20260101T100000Z',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'RECURRENCE-ID:20260102T100000Z',
        'DTSTART:20260102T110000Z',
        'END:VEVENT',
    );
    expect(starts(two, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-01T10:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
        '2026-01-02T11:00:00.000Z',
    ]);
    // An override of a UID the file has no event of is answered alone, beside another event.
    const alone = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'RECURRENCE-ID:20260101T100000Z',
        'DTSTART:20260101T110000Z',
        'END:VEVENT',
    );
    expect(starts(alone, '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-01T11:00:00.000Z',
    ]);
});

test('a later time is moved by the last override of it and every later one, in whatever order they are written', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'RRULE:FREQ=DAILY;COUNT=7',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID;RANGE=THISANDFUTURE:20260105T090000Z',
        'DTSTART:20260105T100000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID;RANGE=THISANDFUTURE:20260103T090000Z',
        'DTSTART:20260103T110000Z',
        'END:VEVENT',
    );
    expect(starts(file, '2026-01-01T00:00:00Z', '2026-01-08T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
        '2026-01-03T11:00:00.000Z',
        '2026-01-04T11:00:00.000Z',
        '2026-01-05T10:00:00.000Z',
        '2026-01-06T10:00:00.000Z',
        '2026-01-07T10:00:00.000Z',
    ]);
});

test('the walk reaches as far as an override moves a time, and back as far as one lasts', () => {
    // From 1500: a walk from the start rather than near the window would be cut short.
    const moved = (start: string, length = '') =>
        calendar(
            'BEGIN:VEVENT',
            'UID:a',
            'DTSTART:15000101T090000Z',
            'DURATION:PT1H',
            'RRULE:FREQ=DAILY',
            'END:VEVENT',
            'BEGIN:VEVENT',
            'UID:a',
            'RECURRENCE-ID;RANGE=THISANDFUTURE:20200601T090000Z',
            `DTSTART:${start}`,
            ...(length === '' ? [] : [`DURATION:${length}`]),
            'END:VEVENT',
        );
    // A time an override moves lasts as the override does, which here is no time. Ten days later:
    // the time of the window is the one ten days before it.
    expect(
        spans(moved('20200611T090000Z'), '2026-01-10T00:00:00Z', '2026-01-11T00:00:00Z'),
    ).toEqual({
        spans: [['2026-01-10T09:00', '2026-01-10T09:00']],
        cutShort: false,
    });
    // Ten days earlier: the time of the window is the one ten days after it.
    expect(
        spans(moved('20200522T090000Z'), '2026-01-10T00:00:00Z', '2026-01-11T00:00:00Z'),
    ).toEqual({
        spans: [['2026-01-10T09:00', '2026-01-10T09:00']],
        cutShort: false,
    });
    // Ten days long: each of the ten days before the window lasts into it.
    const long = spans(
        moved('20200601T090000Z', 'P10D'),
        '2026-01-10T00:00:00Z',
        '2026-01-11T00:00:00Z',
    );
    expect([long.spans.length, long.spans[0], long.cutShort]).toEqual([
        11,
        ['2025-12-31T09:00', '2026-01-10T09:00'],
        false,
    ]);
});

test('ten thousand occurrences are every one there is, and one more is cut short', () => {
    const many = (count: number) =>
        event('DTSTART:20260101T000000Z', `RRULE:FREQ=SECONDLY;COUNT=${String(count)}`).occurrences(
            window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'),
            database,
        );
    const all = many(MOST_OCCURRENCES);
    expect([all.occurrences.length, all.cutShort]).toEqual([MOST_OCCURRENCES, false]);
    const more = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T000000Z',
        `RRULE:FREQ=SECONDLY;COUNT=${String(MOST_OCCURRENCES)}`,
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20260101T120000Z',
        'END:VEVENT',
    ).occurrences(window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'), database);
    expect([more.occurrences.length, more.cutShort]).toEqual([MOST_OCCURRENCES, true]);
});

test('a start long before the window is read with the offset of its own day in a defined zone', () => {
    const file = calendar(
        'BEGIN:VTIMEZONE',
        'TZID:Here',
        'BEGIN:DAYLIGHT',
        'DTSTART:19700329T020000',
        'TZOFFSETFROM:+0100',
        'TZOFFSETTO:+0200',
        'RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU',
        'END:DAYLIGHT',
        'BEGIN:STANDARD',
        'DTSTART:19701025T030000',
        'TZOFFSETFROM:+0200',
        'TZOFFSETTO:+0100',
        'RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU',
        'END:STANDARD',
        'END:VTIMEZONE',
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART;TZID=Here:19900701T120000',
        'DTEND;TZID=Here:20260101T120000',
        'END:VEVENT',
    );
    expect(spans(file, '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z').spans).toEqual([
        ['1990-07-01T10:00', '2026-01-01T11:00'],
    ]);
});

test('an override with no start of its own is at the time it replaces, and lasts nothing', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'DURATION:PT1H',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:20260102T090000Z',
        'DURATION:PT2H',
        'END:VEVENT',
    );
    expect(spans(file, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z').spans).toEqual([
        ['2026-01-01T09:00', '2026-01-01T10:00'],
        ['2026-01-02T09:00', '2026-01-02T09:00'],
    ]);
    // So is one of an event that does not recur.
    const once = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261224T090000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:20261225T090000Z',
        'END:VEVENT',
    );
    expect(starts(once, '2026-12-24T00:00:00Z', '2026-12-26T00:00:00Z')).toEqual([
        '2026-12-24T09:00:00.000Z',
        '2026-12-25T09:00:00.000Z',
    ]);
});

test('a time whose start or end is past the last instant is none, and its own length gives way', () => {
    // A day from the 30th of December 9999 ends past the last instant.
    expect(
        spans(event('DTSTART;VALUE=DATE:99991230'), '9999-12-29T00:00:00Z', '9999-12-30T22:00:00Z')
            .spans,
    ).toEqual([]);
    // A recurring event whose own start is past it is its other times.
    expect(
        spans(
            event('DTSTART:99991231T000000', 'RDATE:20260101T090000'),
            '2026-01-01T00:00:00Z',
            '2026-01-02T00:00:00Z',
        ).spans,
    ).toEqual([['2026-01-01T09:00', '2026-01-01T09:00']]);
    // A period that ends past it gives no length, and the event's own is taken.
    expect(
        spans(
            event(
                'DTSTART:20260101T090000Z',
                'DURATION:PT1H',
                'RDATE;VALUE=PERIOD:20260102T090000/99991231T000000',
            ),
            '2026-01-01T00:00:00Z',
            '2026-01-03T00:00:00Z',
        ).spans,
    ).toEqual([
        ['2026-01-01T09:00', '2026-01-01T10:00'],
        ['2026-01-02T09:00', '2026-01-02T10:00'],
    ]);
});

test('an override of every later time moves them as far as its own start, or not at all', () => {
    const file = (...override: string[]) =>
        calendar(
            'BEGIN:VEVENT',
            'UID:a',
            'DTSTART:20260101T090000Z',
            'RRULE:FREQ=DAILY;COUNT=3',
            'END:VEVENT',
            'BEGIN:VEVENT',
            'UID:a',
            'RECURRENCE-ID;RANGE=THISANDFUTURE:20260102T090000Z',
            ...override,
            'END:VEVENT',
        );
    // With no start of its own, it is at the time it replaces.
    expect(starts(file('SUMMARY:x'), '2026-01-01T00:00:00Z', '2026-01-04T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
        '2026-01-03T09:00:00.000Z',
    ]);
    // With one past the last instant, it is no time itself and moves none.
    expect(
        starts(file('DTSTART:99991231T000000'), '2026-01-01T00:00:00Z', '2026-01-04T00:00:00Z'),
    ).toEqual(['2026-01-01T09:00:00.000Z', '2026-01-03T09:00:00.000Z']);
});

test('a time named twice is the first that names it: its start before a period of the same time', () => {
    const file = event(
        'DTSTART:20260101T090000Z',
        'DURATION:PT1H',
        'RDATE;VALUE=PERIOD:20260101T090000Z/PT3H,20260102T090000Z/PT3H',
    );
    expect(spans(file, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z').spans).toEqual([
        ['2026-01-01T09:00', '2026-01-01T10:00'],
        ['2026-01-02T09:00', '2026-01-02T12:00'],
    ]);
});

test('a length of days and hours reaches back by both', () => {
    // From 1500: a walk from the start rather than near the window would be cut short.
    const file = event('DTSTART:15000101T090000Z', 'DURATION:P1DT240H', 'RRULE:FREQ=DAILY');
    const found = spans(file, '2026-01-10T00:00:00Z', '2026-01-11T00:00:00Z');
    expect([found.spans.length, found.spans[0], found.cutShort]).toEqual([
        12,
        ['2025-12-30T09:00', '2026-01-10T09:00'],
        false,
    ]);
});

test('a day to a day is days on the wall clock, whatever change of the clocks they span', () => {
    const file = event(
        'DTSTART;VALUE=DATE:20260314',
        'DTEND;VALUE=DATE:20260316',
        'RRULE:FREQ=WEEKLY;COUNT=3',
    );
    const found = file.occurrences(
        window('2026-03-01T00:00:00Z', '2026-04-01T00:00:00Z', 'Europe/Amsterdam'),
        database,
    );
    expect(
        found.occurrences.map((each) => [each.starts.toISOString(), each.ends.toISOString()]),
    ).toEqual([
        ['2026-03-13T23:00:00.000Z', '2026-03-15T23:00:00.000Z'],
        ['2026-03-20T23:00:00.000Z', '2026-03-22T23:00:00.000Z'],
        ['2026-03-27T23:00:00.000Z', '2026-03-29T22:00:00.000Z'],
    ]);
});

/** A calendar of `count` events, each `lines` with a `UID` and a `SUMMARY` of its place, from 0. */
function events(count: number, ...lines: string[]): Calendar {
    return calendar(
        ...Array.from({ length: count }, (_, place) => [
            'BEGIN:VEVENT',
            `UID:${String(place)}`,
            `SUMMARY:${String(place)}`,
            ...lines,
            'END:VEVENT',
        ]).flat(),
    );
}

test('the earliest of many rules are answered, each walked no further than the latest held', () => {
    const expansion = events(25, 'DTSTART:20260101T000000Z', 'RRULE:FREQ=SECONDLY').occurrences(
        window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'),
        database,
    );
    // Each of the first 400 seconds, once for each event, in their order: walked to the end, the
    // rules' 250,000 times would spend the times an expansion may name before the last of them.
    expect([expansion.occurrences.length, expansion.cutShort]).toEqual([MOST_OCCURRENCES, true]);
    const last = expansion.occurrences.at(-1);
    expect([last?.starts.toISOString(), last?.event.summary()]).toEqual([
        '2026-01-01T00:06:39.000Z',
        '24',
    ]);
});

test('a time past the most in a later event still cuts the answer short', () => {
    const expansion = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T000000Z',
        `RRULE:FREQ=MINUTELY;COUNT=${String(MOST_OCCURRENCES)}`,
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20250601T000000Z',
        'RRULE:FREQ=YEARLY',
        'END:VEVENT',
    ).occurrences(window('2026-01-01T00:00:00Z', '2027-01-01T00:00:00Z'), database);
    expect([expansion.occurrences.length, expansion.cutShort]).toEqual([MOST_OCCURRENCES, true]);
    expect(expansion.occurrences.at(-1)?.starts.toISOString()).toBe('2026-01-07T22:39:00.000Z');
});

test('the rules of one expansion name no more times than it may in all', () => {
    // Twenty rules each name 10,000 times, the first half of each minute, the same times: the
    // 200,000 an expansion may name. The last rule's times, the 30th second of each minute, are
    // then not named.
    const firstHalf = Array.from({ length: 30 }, (_, second) => String(second)).join(',');
    const rules = Array.from({ length: 20 }, () => `RRULE:FREQ=SECONDLY;BYSECOND=${firstHalf}`);
    const expansion = events(
        1,
        'DTSTART:20260101T000000Z',
        ...rules,
        'RRULE:FREQ=MINUTELY;BYSECOND=30',
    ).occurrences(window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'), database);
    expect([expansion.occurrences.length, expansion.cutShort]).toEqual([MOST_OCCURRENCES, true]);
    const thirtieth = expansion.occurrences.filter(
        (occurrence) => occurrence.starts.getUTCSeconds() === 30,
    );
    expect(thirtieth).toEqual([]);
    expect(expansion.occurrences.at(-1)?.starts.toISOString()).toBe('2026-01-01T05:33:09.000Z');
});

test('the rules of one expansion take no more steps than it may in all', () => {
    // Each rule of every second lays out the 86,400 seconds of a day and examines the one day: 54
    // of them are 4,665,654 steps, and the 55th has not the 86,400 it needs left.
    const expansion = events(55, 'DTSTART:20260101T000000Z', 'RRULE:FREQ=SECONDLY').occurrences(
        window('2026-01-01T00:00:00Z', '2026-01-01T00:00:10Z'),
        database,
    );
    expect([expansion.occurrences.length, expansion.cutShort]).toEqual([54 * 10 + 1, true]);
    const ofLast = expansion.occurrences
        .filter((occurrence) => occurrence.event.summary() === '54')
        .map((occurrence) => occurrence.starts.toISOString());
    expect(ofLast).toEqual(['2026-01-01T00:00:00.000Z']);
    const last = expansion.occurrences.at(-1);
    expect([last?.starts.toISOString(), last?.event.summary()]).toEqual([
        '2026-01-01T00:00:09.000Z',
        '53',
    ]);
});

test('exceptions and overrides are found in any order they are written', () => {
    // The EXDATEs are out of order and one is given twice, and two overrides of this and the
    // future replace the same time: the later in the file moves the times after it.
    const file = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260101T090000Z',
        'RRULE:FREQ=DAILY;COUNT=8',
        'EXDATE:20260105T090000Z,20260102T090000Z',
        'EXDATE:20260102T090000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:20260104T090000Z',
        'DTSTART:20260104T100000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID;RANGE=THISANDFUTURE:20260106T090000Z',
        'DTSTART:20260106T110000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID;RANGE=THISANDFUTURE:20260106T090000Z',
        'DTSTART:20260106T120000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'RECURRENCE-ID:20260103T090000Z',
        'DTSTART:20260103T080000Z',
        'END:VEVENT',
    );
    expect(starts(file, '2026-01-01T00:00:00Z', '2026-02-01T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-03T08:00:00.000Z',
        '2026-01-04T10:00:00.000Z',
        '2026-01-06T11:00:00.000Z',
        '2026-01-06T12:00:00.000Z',
        '2026-01-07T12:00:00.000Z',
        '2026-01-08T12:00:00.000Z',
    ]);
});

test('an RDATE is a time named from what the expansion may name', () => {
    // The first event's twenty rules name the 200,000 times an expansion may; the second's RDATE
    // is one more, and is not named.
    const firstHalf = Array.from({ length: 30 }, (_, second) => String(second)).join(',');
    const rules = Array.from({ length: 20 }, () => `RRULE:FREQ=SECONDLY;BYSECOND=${firstHalf}`);
    const expansion = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'SUMMARY:a',
        'DTSTART:20260101T000000Z',
        ...rules,
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:r',
        'SUMMARY:r',
        'DTSTART:20260101T000000Z',
        'RDATE:20260101T000030Z',
        'END:VEVENT',
    ).occurrences(window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'), database);
    expect(expansion.cutShort).toBe(true);
    const ofR = expansion.occurrences
        .filter((occurrence) => occurrence.event.summary() === 'r')
        .map((occurrence) => occurrence.starts.toISOString());
    expect(ofR).toEqual(['2026-01-01T00:00:00.000Z']);
});

test('past the times an expansion may name, an RDATE cuts it short', () => {
    // The RDATEs alone name times: as many as an expansion may are named, and one more cuts the
    // answer short. All are the start, so the answer is that one time either way.
    const named = (rdates: number): [number, boolean] => {
        const lines = ['DTSTART:20260101T000000Z'];
        for (let left = rdates; left > 0; left -= 10_000) {
            const line = Math.min(left, 10_000);
            lines.push(`RDATE:${Array.from({ length: line }, () => '20260101T000000Z').join(',')}`);
        }
        const expansion = event(...lines).occurrences(
            window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'),
            database,
        );
        return [expansion.occurrences.length, expansion.cutShort];
    };
    expect(named(200_000)).toEqual([1, false]);
    expect(named(200_001)).toEqual([1, true]);
});

test('each EXDATE is a step, and past the last none of its recurrence is answered', () => {
    // 54 rules of every second leave 9,450 of the steps an expansion may take: as many EXDATEs are
    // taken, and one more is past them.
    const answered = (exdates: number): [number, boolean] => {
        const rules = Array.from({ length: 54 }, (_, place) => [
            'BEGIN:VEVENT',
            `UID:${String(place)}`,
            'DTSTART:20260101T000000Z',
            'RRULE:FREQ=SECONDLY',
            'END:VEVENT',
        ]).flat();
        const expansion = calendar(
            ...rules,
            'BEGIN:VEVENT',
            'UID:x',
            'SUMMARY:x',
            'DTSTART:20260101T000005Z',
            'RDATE:20260101T000006Z',
            `EXDATE:${Array.from({ length: exdates }, () => '20250101T000000Z').join(',')}`,
            'END:VEVENT',
        ).occurrences(window('2026-01-01T00:00:00Z', '2026-01-01T00:00:10Z'), database);
        const ofX = expansion.occurrences.filter((each) => each.event.summary() === 'x');
        return [ofX.length, expansion.cutShort];
    };
    expect(answered(9_450)).toEqual([2, false]);
    expect(answered(9_451)).toEqual([0, true]);
});

test('the overrides of a UID are answered once however many events share it', () => {
    const shared = (summary: string, ...lines: string[]): string[] =>
        Array.from({ length: 200 }, () => [
            'BEGIN:VEVENT',
            'UID:a',
            'DTSTAMP:20260101T000000Z',
            `SUMMARY:${summary}`,
            ...lines,
            'END:VEVENT',
        ]).flat();
    const expansion = calendar(
        ...shared('m', 'DTSTART:20260101T000000Z'),
        ...shared('o', 'RECURRENCE-ID:20260101T000000Z', 'DTSTART:20260101T010000Z'),
    ).occurrences(window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'), database);
    // Each event once, the overrides with the first of their `UID` alone, where 200 for each event
    // would be 40,200.
    expect(expansion.occurrences).toHaveLength(400);
    expect(expansion.cutShort).toBe(false);
});

test('an event with no UID is overridden by nothing and overrides nothing', () => {
    const file = calendar(
        'BEGIN:VEVENT',
        'DTSTAMP:20260101T000000Z',
        'SUMMARY:m',
        'DTSTART:20260101T090000Z',
        'RRULE:FREQ=DAILY;COUNT=2',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'DTSTAMP:20260101T000000Z',
        'SUMMARY:o',
        'RECURRENCE-ID:20260102T090000Z',
        'DTSTART:20260102T120000Z',
        'END:VEVENT',
    );
    expect(starts(file, '2026-01-01T00:00:00Z', '2026-01-03T00:00:00Z')).toEqual([
        '2026-01-01T09:00:00.000Z',
        '2026-01-02T09:00:00.000Z',
        '2026-01-02T12:00:00.000Z',
    ]);
});
