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
    expect(() =>
        file.occurrences(window('2026-01-05T00:00:00Z', '2026-01-06T00:00:00Z'), () => undefined),
    ).toThrow(expect.objectContaining({ name: 'IcalError', kind: 'zone', line: 8 }));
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
