// The zones a calendar's times are read in, as the Rust crate's tests of them hold them.
import { EARLIEST_TIMESTAMP, LATEST_TIMESTAMP } from '@nightworksio/lunarlight-shared';
import { days } from '@nightworksio/lunarlight-calendar';
import { expect, test } from 'vitest';

import { Calendar } from '../src/index.ts';
import { DAY } from '../src/value.ts';
import { Budget } from '../src/walk.ts';
import { Database, Heap, STEP, UTC, Zones, database, offsetOf } from '../src/zone.ts';

/** The seconds from 1970 of the moment `text` writes in UTC. */
const at = (text: string): number => Date.parse(text) / 1000;

/** The wall clock of the day and time given, as seconds from 1970 as if it were UTC's. */
const wall = (year: number, month: number, day: number, hour = 0, minute = 0): number =>
    Date.UTC(year, month - 1, day, hour, minute) / 1000;

/** The zones of the calendar `lines` write, those it does not define none, from `first` to `last`. */
function zones(lines: readonly string[], first = 0, last = 30_000): Zones {
    const calendar = Calendar.read(`${lines.join('\r\n')}\r\n`);
    return new Zones(calendar.component(), () => undefined, first, last);
}

/**
 * The zone `Here` a calendar of the `VTIMEZONE` parts `parts` defines, from `first` to `last`, its
 * walks and `RDATE`s taken from `budget`.
 */
function here(parts: readonly string[], first?: number, last?: number, budget = new Budget()) {
    const read = zones(
        [
            'BEGIN:VCALENDAR',
            'BEGIN:VTIMEZONE',
            'TZID:Here',
            ...parts,
            'END:VTIMEZONE',
            'END:VCALENDAR',
        ],
        first,
        last,
    );
    const zone = read.get('Here', budget);
    if (zone === undefined) {
        throw new TypeError('the calendar defines Here');
    }
    return { zone, cutShort: read.cutShort };
}

/** An observance of the kind `kind`, from `start` and from `from` to `to`, and `more`. */
const observance = (kind: string, start: string, from: string, to: string, ...more: string[]) => [
    `BEGIN:${kind}`,
    `DTSTART:${start}`,
    `TZOFFSETFROM:${from}`,
    `TZOFFSETTO:${to}`,
    ...more,
    `END:${kind}`,
];

/**
 * A zone an hour ahead of UTC from 2025 that goes two hours ahead on the 29th of March 2026 at two,
 * and back on the 25th of October at three.
 */
const SUMMER = here([
    ...observance('STANDARD', '20250101T010000', '+0100', '+0100'),
    ...observance('DAYLIGHT', '20260329T020000', '+0100', '+0200'),
    ...observance('STANDARD', '20261025T030000', '+0200', '+0100'),
]).zone;

test('an offset is read as a VTIMEZONE writes it', () => {
    const cases: readonly [string, number | undefined][] = [
        ['+0100', 3600],
        ['-0330', -12_600],
        ['+002032', 1232],
        ['+0000', 0],
        ['+000001', 1],
        ['-000001', -1],
        ['+2359', 86_340],
        ['+0059', 3540],
        ['+010059', 3659],
        ['-0000', undefined],
        ['-000000', undefined],
        ['0100', undefined],
        ['+01', undefined],
        ['+2400', undefined],
        ['+0160', undefined],
        ['+010060', undefined],
        ['+01a0', undefined],
        ['+010', undefined],
        ['+01000', undefined],
        ['+0100 ', undefined],
        [' +0100', undefined],
        ['', undefined],
    ];
    for (const [text, seconds] of cases) {
        expect([text, offsetOf(text)]).toEqual([text, seconds]);
    }
});

test('the offsets near an instant are those in force three days either side', () => {
    const threeDays = 259_200;
    const spring = at('2026-03-29T01:00:00Z');
    for (const zone of [SUMMER, new Database('Europe/Amsterdam')]) {
        expect(zone.offsets(spring)).toEqual([3600, 7200]);
        // A change three days on is near, and one a second further is not; one three days back is
        // in force from then on, and the offset before it is not.
        expect(zone.offsets(spring - threeDays)).toEqual([3600, 7200]);
        expect(zone.offsets(spring - threeDays - 1)).toEqual([3600, 3600]);
        expect(zone.offsets(spring + threeDays - 1)).toEqual([3600, 7200]);
        expect(zone.offsets(spring + threeDays)).toEqual([7200, 7200]);
    }
    // Two changes within the days either side are both near: an hour on and back a day later.
    const twice = here([
        ...observance('STANDARD', '20250101T000000', '+0100', '+0100'),
        ...observance('DAYLIGHT', '20260301T000000', '+0100', '+0200'),
        ...observance('STANDARD', '20260302T010000', '+0200', '+0100'),
    ]).zone;
    expect(twice.offsets(at('2026-03-03T00:00:00Z'))).toEqual([3600, 7200]);
    // A zone of the database whose clocks go on two hours and back seven hours later, a day before
    // the instant asked about: the offset between, which no reading at three days either side
    // meets, is among them, as the crate finds it from the changes.
    const [on, back] = [at('2026-03-02T00:00:00Z'), at('2026-03-02T07:00:00Z')];
    class Between extends Database {
        override wall(instant: number): number {
            return instant + (instant >= on && instant < back ? 10_800 : 3600);
        }
    }
    const between = new Between('Europe/Amsterdam');
    expect(between.offsets(at('2026-03-03T00:00:00Z'))).toEqual([3600, 10_800]);
    expect(between.offsets(at('2026-03-04T00:00:00Z'))).toEqual([3600, 10_800]);
    expect(between.offsets(back + 3 * 86_400)).toEqual([3600, 3600]);
    expect(between.offsets(on - 3 * 86_400 - 1)).toEqual([3600, 3600]);
    expect(between.offsets(on - 3 * 86_400)).toEqual([3600, 10_800]);
    expect(UTC.offsets(spring)).toEqual([0, 0]);
    expect(database('UTC').offsets(spring)).toEqual([0, 0]);
    // Past the instants there are, a zone of the database is read at the nearest.
    const york = new Database('America/New_York');
    expect(york.offsets(1e15)).toEqual([-18_000, -18_000]);
    expect(york.offsets(-1e15)).toEqual(york.offsets(EARLIEST_TIMESTAMP));
});

test('a defined zone reads a gap shifted and a fold the first time', () => {
    const zone = SUMMER;
    expect(zone.instant(wall(2026, 3, 29, 1, 30))).toBe(at('2026-03-29T00:30:00Z'));
    expect(zone.instant(wall(2026, 3, 29, 2, 30))).toBe(at('2026-03-29T01:30:00Z'));
    expect(zone.instant(wall(2026, 3, 29, 3, 30))).toBe(at('2026-03-29T01:30:00Z'));
    // The edges of the gap: its first second is shifted, the one after it is the clock's own.
    expect(zone.instant(wall(2026, 3, 29, 2))).toBe(at('2026-03-29T01:00:00Z'));
    expect(zone.instant(wall(2026, 3, 29, 3))).toBe(at('2026-03-29T01:00:00Z'));
    expect(zone.instant(wall(2026, 3, 29, 1, 59) + 59)).toBe(at('2026-03-29T00:59:59Z'));
    const fold = wall(2026, 10, 25, 2, 30);
    expect(zone.instant(fold)).toBe(at('2026-10-25T00:30:00Z'));
    expect(zone.wall(at('2026-10-25T00:30:00Z'))).toBe(fold);
    expect(zone.wall(at('2026-10-25T01:30:00Z'))).toBe(fold);
    // The edges of the fold: its first second is the first time, the one after it the clock's own.
    expect(zone.instant(wall(2026, 10, 25, 2))).toBe(at('2026-10-25T00:00:00Z'));
    expect(zone.instant(wall(2026, 10, 25, 3))).toBe(at('2026-10-25T02:00:00Z'));
    expect(zone.wall(at('2026-10-25T01:00:00Z'))).toBe(wall(2026, 10, 25, 2));
    expect(zone.wall(at('2026-10-25T00:59:59Z'))).toBe(wall(2026, 10, 25, 2, 59) + 59);
    // A change more than two days from a clock is no offset it is read with.
    expect(zone.instant(wall(2026, 3, 31, 12))).toBe(at('2026-03-31T10:00:00Z'));
    expect(zone.instant(wall(2026, 10, 27, 12))).toBe(at('2026-10-27T11:00:00Z'));
    // Before its first change, a zone is at the offset that change is from.
    expect(zone.instant(wall(2020, 1, 1))).toBe(at('2019-12-31T23:00:00Z'));
    expect(zone.wall(at('2019-12-31T23:00:00Z'))).toBe(wall(2020, 1, 1));
});

test('a fold and a gap of two hours are read as those of one', () => {
    // A zone that goes from three hours ahead to one hour ahead and back a day later: a fold of two
    // hours, then a gap of two.
    const { zone } = here([
        ...observance('STANDARD', '20250101T000000', '+0300', '+0300'),
        ...observance('STANDARD', '20260301T030000', '+0300', '+0100'),
        ...observance('DAYLIGHT', '20260302T010000', '+0100', '+0300'),
    ]);
    expect(zone.instant(wall(2026, 3, 1, 2))).toBe(at('2026-02-28T23:00:00Z'));
    expect(zone.instant(wall(2026, 3, 1, 1, 30))).toBe(at('2026-02-28T22:30:00Z'));
    expect(zone.instant(wall(2026, 3, 2, 2))).toBe(at('2026-03-02T01:00:00Z'));
    expect(zone.instant(wall(2026, 3, 2, 3))).toBe(at('2026-03-02T00:00:00Z'));
});

test('a fold is read by the offset of the change it follows, whatever the changes far off are', () => {
    // The fold of the first change, from one to three on the first of March, is read with the
    // offset the zone is at before it, which no later change goes to or from.
    const { zone } = here([
        ...observance('STANDARD', '20260301T030000', '+0300', '+0100'),
        ...observance('DAYLIGHT', '20260601T010000', '+0100', '+0500'),
    ]);
    expect(zone.instant(wall(2026, 3, 1, 2))).toBe(at('2026-02-28T23:00:00Z'));
});

test('a clock the changes pass over is read in the gap both of whose ends hold it, or is none', () => {
    // Changes that do not follow on from each other: the one of the first of May goes from five
    // hours ahead while the zone is two ahead, and the next from one ahead.
    const { zone } = here([
        ...observance('STANDARD', '20260420T000000', '+0200', '+0200'),
        ...observance('STANDARD', '20260501T050000', '+0500', '+0600'),
        ...observance('DAYLIGHT', '20260501T020000', '+0100', '+0300'),
    ]);
    expect(zone.instant(wall(2026, 5, 1, 2, 30))).toBe(at('2026-05-01T01:30:00Z'));
    // A change from three hours ahead while the zone is one ahead skips the clocks from one to
    // three, which are of no gap of its own.
    const skipped = here([
        ...observance('STANDARD', '20250101T010000', '+0100', '+0100'),
        ...observance('DAYLIGHT', '20260601T030000', '+0300', '+0500'),
    ]).zone;
    expect(skipped.instant(wall(2026, 6, 1, 2))).toBeUndefined();
    // From three on, the clock is in the change's own gap.
    expect(skipped.instant(wall(2026, 6, 1, 3))).toBe(at('2026-06-01T00:00:00Z'));
    // A clock in the gaps of two changes is read in the first's: an hour and three quarters past
    // midnight, with the offset of none.
    const twice = here([
        ...observance('STANDARD', '20260701T000000', '+0000', '+0200'),
        ...observance('DAYLIGHT', '20260701T013000', '+0100', '+0300'),
    ]).zone;
    expect(twice.instant(wall(2026, 7, 1, 1, 45))).toBe(at('2026-07-01T01:45:00Z'));
});

test('a zone is the file’s, then the caller’s, then none', () => {
    const calendar = Calendar.read(
        [
            'BEGIN:VCALENDAR',
            'BEGIN:VTIMEZONE',
            'TZID:Here',
            ...observance(
                'STANDARD',
                '19700101T000000',
                '+0300',
                '+0300',
                'RDATE;VALUE=PERIOD:19800101T000000/PT1H',
                'RDATE:19900101T000000Z',
            ),
            'BEGIN:X-OTHER',
            'END:X-OTHER',
            'END:VTIMEZONE',
            'BEGIN:VTIMEZONE',
            'TZID:Here',
            ...observance('STANDARD', '19700101T000000', '+0500', '+0500'),
            'END:VTIMEZONE',
            'BEGIN:VTIMEZONE',
            'END:VTIMEZONE',
            'BEGIN:X-ZONE',
            'TZID:Other',
            'END:X-ZONE',
            'END:VCALENDAR',
            '',
        ].join('\r\n'),
    );
    const asked: string[] = [];
    const lookup = (name: string): string | undefined => {
        asked.push(name);
        return name === 'There' ? 'UTC' : name === 'Other' ? 'Asia/Tokyo' : undefined;
    };
    const read = new Zones(calendar.component(), lookup, 0, 30_000);
    // The first definition of a name is the one read, and it is read once.
    const zone = read.get('Here', new Budget());
    expect(zone?.instant(wall(2026, 1, 1, 3))).toBe(at('2026-01-01T00:00:00Z'));
    expect(read.get('Here', new Budget())).toBe(zone);
    expect(read.get('There', new Budget())).toBe(UTC);
    expect(read.get('There', new Budget())).toBe(UTC);
    // A component that is no `VTIMEZONE` defines no zone, whatever it names.
    expect(read.get('Other', new Budget())).toBeInstanceOf(Database);
    expect(read.get('Nowhere', new Budget())).toBeUndefined();
    expect(asked).toEqual(['There', 'Other', 'Nowhere']);
    expect(read.cutShort).toBe(false);
});

test('a zone of the database is UTC at once and any other through Intl', () => {
    expect(database('UTC')).toBe(UTC);
    expect([UTC.instant(86_400), UTC.wall(86_400)]).toEqual([86_400, 86_400]);
    const tokyo = database('Asia/Tokyo');
    expect(tokyo).toBeInstanceOf(Database);
    expect(tokyo.instant(wall(2026, 1, 1, 9))).toBe(at('2026-01-01T00:00:00Z'));
    expect(tokyo.wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1, 9));
    // A clock or an instant past what a time holds is none.
    expect(tokyo.instant(Number.MAX_SAFE_INTEGER)).toBeUndefined();
    expect(tokyo.wall(at('9999-12-31T20:00:00Z'))).toBeUndefined();
    expect(database('Etc/UTC').wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1));
});

test('an instant is one of those the Rust crate holds, from its first to its last', () => {
    expect([UTC.instant(EARLIEST_TIMESTAMP), UTC.instant(LATEST_TIMESTAMP)]).toEqual([
        EARLIEST_TIMESTAMP,
        LATEST_TIMESTAMP,
    ]);
    expect([UTC.instant(EARLIEST_TIMESTAMP - 1), UTC.instant(LATEST_TIMESTAMP + 1)]).toEqual([
        undefined,
        undefined,
    ]);
    // The last day of 9999 is no day of UTC's instants, but most of it is of Tokyo's.
    expect(database('Etc/UTC').instant(wall(9999, 12, 31))).toBeUndefined();
    expect(database('Asia/Tokyo').instant(wall(9999, 12, 31))).toBe(at('9999-12-30T15:00:00Z'));
    const { zone } = here(observance('STANDARD', '19700101T000000', '+0000', '+0000'));
    expect(zone.instant(wall(9999, 12, 30, 22))).toBe(LATEST_TIMESTAMP);
    expect(zone.instant(wall(9999, 12, 30, 22) + 1)).toBeUndefined();
});

test('a definition that cannot be read is refused on its line', () => {
    const start = 'DTSTART:19700101T000000';
    const offsets = ['TZOFFSETFROM:+0100', 'TZOFFSETTO:+0100'];
    const cases: readonly [readonly string[], number][] = [
        [[start, 'TZOFFSETFROM:+0100', 'TZOFFSETTO:x'], 7],
        [[start, 'TZOFFSETFROM:x', 'TZOFFSETTO:+0100'], 6],
        [['DTSTART:19700101', ...offsets], 5],
        [['DTSTART:19700101T000000Z', ...offsets], 5],
        [[start, 'TZOFFSETTO:+0100'], 4],
        [[start, 'TZOFFSETFROM:+0100'], 4],
        [offsets, 4],
        [[start, ...offsets, 'RDATE:x'], 8],
        [[start, ...offsets, 'RDATE;VALUE=DATE:19800101'], 8],
        [[start, ...offsets, 'RDATE;VALUE=PERIOD:19800101'], 8],
        [[start, ...offsets, 'RRULE:FREQ=NEVER'], 8],
    ];
    for (const [lines, line] of cases) {
        const read = zones([
            'BEGIN:VCALENDAR',
            'VERSION:2.0',
            'BEGIN:VTIMEZONE',
            'BEGIN:STANDARD',
            ...lines,
            'END:STANDARD',
            'TZID:Here',
            'END:VTIMEZONE',
            'END:VCALENDAR',
        ]);
        expect(() => read.get('Here', new Budget())).toThrow(
            expect.objectContaining({ name: 'IcalError', kind: 'value', line }),
        );
    }
    // A zone of no observance, or of observances of no kind it reads, is refused on its own line.
    for (const parts of [[], ['BEGIN:X-OTHER', 'END:X-OTHER']]) {
        const read = zones([
            'BEGIN:VCALENDAR',
            'BEGIN:VTIMEZONE',
            'TZID:Here',
            ...parts,
            'END:VTIMEZONE',
            'END:VCALENDAR',
        ]);
        expect(() => read.get('Here', new Budget())).toThrow(
            expect.objectContaining({ name: 'IcalError', kind: 'value', line: 2 }),
        );
    }
});

test('a change written by a date of a period or of UTC is read as it is written', () => {
    // Each change of the summer takes the zone from an hour ahead to three, at noon on the clock
    // before it, but the third at noon in UTC; the middle of each month takes it back.
    const { zone } = here([
        ...observance(
            'STANDARD',
            '19700101T000000',
            '+0300',
            '+0100',
            'RDATE:20260515T000000,20260615T000000,20260715T000000,20260815T000000',
        ),
        ...observance(
            'DAYLIGHT',
            '20260501T120000',
            '+0100',
            '+0300',
            'RDATE;VALUE=PERIOD:20260601T120000/PT1H',
            'RDATE;VALUE=period:20260701T120000/PT1H',
            'RDATE:20260801T120000Z,20260901T120000',
        ),
    ]);
    for (const month of [6, 7, 9]) {
        const noon = Date.UTC(2026, month - 1, 1, 11) / 1000;
        expect([month, zone.wall(noon - 1), zone.wall(noon)]).toEqual([
            month,
            wall(2026, month, 1, 11, 59) + 59,
            wall(2026, month, 1, 14),
        ]);
    }
    expect(zone.wall(at('2026-08-01T11:59:59Z'))).toBe(wall(2026, 8, 1, 12, 59) + 59);
    expect(zone.wall(at('2026-08-01T12:00:00Z'))).toBe(wall(2026, 8, 1, 15));
});

test('changes are sorted, each instant once, by the offsets they are from and to', () => {
    // Two observances begin at the same instant: the one from the lower offset is kept.
    const { zone } = here([
        ...observance('STANDARD', '20260101T000000', '+0200', '+0400'),
        ...observance('DAYLIGHT', '20260101T000000', '+0200', '+0300'),
        ...observance('STANDARD', '20250101T000000', '+0100', '+0200'),
    ]);
    expect(zone.wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1, 3));
    expect(zone.wall(at('2025-06-01T00:00:00Z'))).toBe(wall(2025, 6, 1, 2));
    expect(zone.wall(at('2024-06-01T00:00:00Z'))).toBe(wall(2024, 6, 1, 1));
    // Of two from the same offset, the one to the lower offset.
    const lower = here([
        ...observance('STANDARD', '20260101T000000', '+0200', '+0400'),
        ...observance('DAYLIGHT', '20260101T000000', '+0200', '+0300'),
    ]).zone;
    expect(lower.wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1, 3));
    // Of two at the same instant from different offsets, the one from the lower offset.
    const from = here([
        ...observance('STANDARD', '20260101T010000', '+0300', '+0400'),
        ...observance('DAYLIGHT', '20260101T000000', '+0200', '+0300'),
    ]).zone;
    expect(from.wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1, 3));
    const other = here([
        ...observance('DAYLIGHT', '20260101T000000', '+0200', '+0300'),
        ...observance('STANDARD', '20260101T000000', '+0200', '+0400'),
    ]).zone;
    expect(other.wall(at('2026-01-01T00:00:00Z'))).toBe(wall(2026, 1, 1, 3));
});

test('a rule of a zone walked past a cycle says so', () => {
    const today = days(2026, 1, 1) ?? Number.NaN;
    const { zone, cutShort } = here(
        [
            ...observance(
                'DAYLIGHT',
                '16010101T020000',
                '+0100',
                '+0200',
                'RRULE:FREQ=YEARLY;COUNT=1000;BYMONTH=3;BYDAY=-1SU',
            ),
            ...observance(
                'STANDARD',
                '16010101T030000',
                '+0200',
                '+0100',
                'RRULE:FREQ=YEARLY;UNTIL=19991231T000000Z;BYMONTH=10;BYDAY=-1SU',
            ),
        ],
        today,
        today + 30,
    );
    expect(cutShort).toBe(true);
    // Its changes are those of the 400 years walked: the last in March 2000.
    expect(zone.instant(wall(2000, 6, 1))).toBe(at('2000-05-31T22:00:00Z'));
});

test('a rule of a zone ends at an until written as a wall clock', () => {
    const { zone, cutShort } = here(
        [
            ...observance(
                'DAYLIGHT',
                '19700329T020000',
                '+0100',
                '+0200',
                'RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU;UNTIL=20100101T000000',
            ),
            ...observance(
                'STANDARD',
                '19701025T030000',
                '+0200',
                '+0100',
                'RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU',
            ),
        ],
        days(2004, 1, 1) ?? Number.NaN,
        days(2016, 1, 1) ?? Number.NaN,
    );
    expect(cutShort).toBe(false);
    expect(zone.instant(wall(2009, 6, 1))).toBe(at('2009-05-31T22:00:00Z'));
    // No summer after the last one before the end of 2009.
    expect(zone.instant(wall(2010, 6, 1))).toBe(at('2010-05-31T23:00:00Z'));
});

test('a rule of a zone ends at an until in UTC, by the instant of its change', () => {
    // The change of the 28th of March 2010 is at one in UTC: an until a second before it ends the
    // rule before it, and one at it ends the rule with it.
    const summer = (until: string) =>
        here(
            [
                ...observance(
                    'DAYLIGHT',
                    '19700329T020000',
                    '+0100',
                    '+0200',
                    `RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU;UNTIL=${until}`,
                ),
                ...observance(
                    'STANDARD',
                    '19701025T030000',
                    '+0200',
                    '+0100',
                    'RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU',
                ),
            ],
            days(2004, 1, 1) ?? Number.NaN,
            days(2016, 1, 1) ?? Number.NaN,
        ).zone;
    expect(summer('20100328T010000Z').instant(wall(2010, 6, 1))).toBe(at('2010-05-31T22:00:00Z'));
    expect(summer('20100328T005959Z').instant(wall(2010, 6, 1))).toBe(at('2010-05-31T23:00:00Z'));
    // Written as a wall clock, it is compared with the clock the change is at, two in the morning.
    expect(summer('20100328T020000').instant(wall(2010, 6, 1))).toBe(at('2010-05-31T22:00:00Z'));
    expect(summer('20100328T015959').instant(wall(2010, 6, 1))).toBe(at('2010-05-31T23:00:00Z'));
});

/** A time in a zone, as much of `Temporal`'s as reads the next change of the zone's offset. */
interface Zoned {
    readonly epochMilliseconds: number;
    readonly offsetNanoseconds: number;
    getTimeZoneTransition(direction: 'next'): Zoned | null;
}

/** `Temporal`, where the runtime has it: the one reader of the instants a zone changes at. */
const temporal = (
    globalThis as {
        readonly Temporal?: {
            readonly Instant: {
                fromEpochMilliseconds(at: number): { toZonedDateTimeISO(zone: string): Zoned };
            };
        };
    }
).Temporal;

/** The first instant of 2200, past the last year the database writes out changes for. */
const WRITTEN_OUT = 7_258_118_400;

// `Intl` answers a zone's offset at an instant and not the instants it changes at, so a zone is
// read every `STEP` (zone.ts). `Temporal` reads the changes from the database `Intl` reads, and
// each it finds before 2200 is checked with `Intl` too; past that, each zone repeats its last
// rule. A runtime without `Temporal` has no way to list them.
test.skipIf(temporal === undefined)(
    "no zone Intl knows changes its offset twice within the step a zone's offsets are read at",
    () => {
        const [close, unseen]: [string[], string[]] = [[], []];
        for (const name of Intl.supportedValuesOf('timeZone')) {
            const zone = new Database(name);
            const offset = (at: number): number => Number(zone.wall(at)) - at;
            const start = temporal?.Instant.fromEpochMilliseconds(EARLIEST_TIMESTAMP * 1000);
            let change = start?.toZonedDateTimeISO(name).getTimeZoneTransition('next') ?? null;
            let before: number | undefined;
            while (change !== null && change.epochMilliseconds <= LATEST_TIMESTAMP * 1000) {
                const at = change.epochMilliseconds / 1000;
                const read = at < WRITTEN_OUT ? offset(at) : undefined;
                if (
                    read !== undefined &&
                    (read * 1e9 !== change.offsetNanoseconds || offset(at - 1) === read)
                ) {
                    unseen.push(`${name} at ${String(at)}`);
                }
                if (before !== undefined && at - before < STEP) {
                    close.push(`${name} at ${String(before)} and ${String(at)}`);
                }
                before = at;
                change = change.getTimeZoneTransition('next');
            }
        }
        expect(unseen).toEqual([]);
        expect(close).toEqual([]);
    },
);

test('a rule of a count is walked from its start, however long before the days asked for', () => {
    const march = days(2026, 3, 1) ?? Number.NaN;
    const { zone } = here(
        [
            ...observance('STANDARD', '19700701T000000', '+0100', '+0100', 'RRULE:FREQ=YEARLY'),
            ...observance(
                'DAYLIGHT',
                '19900101T000000',
                '+0100',
                '+0200',
                'RRULE:FREQ=YEARLY;COUNT=2',
            ),
        ],
        march,
        march + 30,
    );
    // Its two changes were in 1990 and 1991, and the yearly one of July 2025 is in force.
    expect(zone.instant(wall(2026, 3, 15, 12))).toBe(at('2026-03-15T11:00:00Z'));
    // The last of three changes, in 1992, is in force, past the one after the first.
    const counted = here(
        [
            ...observance('STANDARD', '19700101T000000', '+0100', '+0100'),
            ...observance(
                'DAYLIGHT',
                '19900101T000000',
                '+0100',
                '+0200',
                'RRULE:FREQ=YEARLY;COUNT=3',
            ),
            ...observance('STANDARD', '19900601T000000', '+0200', '+0100'),
        ],
        march,
        march + 30,
    ).zone;
    expect(counted.instant(wall(2026, 3, 15, 12))).toBe(at('2026-03-15T10:00:00Z'));
});

test('a rule of no count is walked from a year before the days asked for, however long after its start', () => {
    const far = days(3000, 3, 1) ?? Number.NaN;
    const { zone, cutShort } = here(
        [
            ...observance('STANDARD', '19700101T000000', '+0100', '+0100'),
            ...observance('DAYLIGHT', '19700601T000000', '+0100', '+0200', 'RRULE:FREQ=YEARLY'),
            ...observance('STANDARD', '19701001T000000', '+0200', '+0100', 'RRULE:FREQ=YEARLY'),
        ],
        far,
        far + 200,
    );
    expect(cutShort).toBe(false);
    expect(zone.instant(wall(3000, 7, 1))).toBe(at('3000-06-30T22:00:00Z'));
});

test("a rule's changes are named to the end of the last day asked for, and none after it", () => {
    const { zone } = here(
        [
            ...observance('STANDARD', '19700101T000000', '+0000', '+0000'),
            ...observance('DAYLIGHT', '20250113T000000', '+0000', '+0500', 'RRULE:FREQ=YEARLY'),
            ...observance('STANDARD', '20250114T000000', '+0500', '+0000', 'RRULE:FREQ=YEARLY'),
        ],
        days(2026, 1, 1) ?? Number.NaN,
        days(2026, 1, 13) ?? Number.NaN,
    );
    expect(zone.instant(wall(2026, 1, 13, 12))).toBe(at('2026-01-13T07:00:00Z'));
    expect(zone.instant(wall(2026, 1, 14, 12))).toBe(at('2026-01-14T07:00:00Z'));
});

test('each RDATE of a zone is a time the expansion names', () => {
    const parts = [
        ...observance(
            'STANDARD',
            '19700101T000000',
            '+0100',
            '+0000',
            'RDATE:20200101T000000,20240101T000000',
        ),
        ...observance('DAYLIGHT', '19800101T000000', '+0000', '+0100', 'RDATE:20220101T000000'),
    ];
    const today = days(2026, 1, 1);
    // With every time it may name, the zone changes in 2020, 2022 and 2024.
    const whole = here(parts, today, today);
    expect(whole.cutShort).toBe(false);
    expect(whole.zone.instant(wall(2021, 6, 1))).toBe(at('2021-06-01T00:00:00Z'));
    expect(whole.zone.instant(wall(2023, 6, 1))).toBe(at('2023-05-31T23:00:00Z'));
    // With one time left, the first RDATE is named and the rest are not.
    const budget = new Budget(1);
    const cut = here(parts, today, today, budget);
    expect(cut.cutShort).toBe(true);
    expect(cut.zone.instant(wall(2021, 6, 1))).toBe(at('2021-06-01T00:00:00Z'));
    expect(cut.zone.instant(wall(2023, 6, 1))).toBe(at('2023-06-01T00:00:00Z'));
    expect(budget.names()).toBe(false);
});

test('a zone of many changes places each of many clocks by a search', () => {
    // Fifty thousand changes, to UTC at noon of each even day and an hour ahead at noon of each odd
    // one, and twenty thousand clocks placed in them: a pass over every change for each clock would
    // be a billion steps.
    const day = (place: number): string =>
        new Date(Date.UTC(1970, 0, 1 + place)).toISOString().slice(0, 10).replace(/-/gu, '');
    const rdates = (first: number): string[] =>
        Array.from({ length: 50 }, (_, line) => {
            const named = Array.from({ length: 500 }, (_, at) =>
                day(2 * (500 * line + at) + first),
            );
            return `RDATE:${named.map((each) => `${each}T120000`).join(',')}`;
        });
    const { zone, cutShort } = here([
        ...observance('STANDARD', '19700101T120000', '+0100', '+0000', ...rdates(2)),
        ...observance('DAYLIGHT', '19700102T120000', '+0000', '+0100', ...rdates(3)),
    ]);
    expect(cutShort).toBe(false);
    for (let place = 0; place < 10_000; place += 1) {
        const even = wall(1970, 1, 1 + 2 * place, 13);
        expect(zone.instant(even)).toBe(even);
        expect(zone.instant(even + DAY)).toBe(even + DAY - 3600);
    }
});

test('a heap lets its items go in their order, whatever order they were put in', () => {
    const order = [5, 3, 8, 1, 9, 2, 7, 3];
    const heap = new Heap<number>((each) => each);
    for (const each of order) {
        heap.push(each);
    }
    const gone: (number | undefined)[] = [];
    while (heap.peek() !== undefined) {
        gone.push(heap.peek());
        heap.pop();
    }
    expect(gone).toEqual([1, 2, 3, 3, 5, 7, 8, 9]);
    heap.pop();
    expect(heap.peek()).toBeUndefined();
});
