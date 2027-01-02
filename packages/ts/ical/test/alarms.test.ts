import { inspect } from 'node:util';

import { expect, test, vi } from 'vitest';

import { type Alarms, Found, fired } from '../src/fired.ts';
import {
    Alarm,
    BUSY_TYPES,
    Calendar,
    Component,
    Duration,
    FreeBusy,
    MOST_FIRINGS,
    MOST_FIRINGS_TRIED,
    Property,
    Window,
    busyTypeOf,
} from '../src/index.ts';
import { UTC } from '../src/zone.ts';

const NOW = new Date('2026-12-03T10:00:00Z');

/** A calendar of `lines`. */
function calendar(...lines: string[]): Calendar {
    return Calendar.read(['BEGIN:VCALENDAR', ...lines, 'END:VCALENDAR', ''].join('\r\n'));
}

/** A calendar of one event starting with `start` and holding one alarm of `lines`. */
function alarmed(start: string, ...lines: string[]): Calendar {
    return calendar(
        'BEGIN:VEVENT',
        'UID:a',
        start,
        'BEGIN:VALARM',
        ...lines,
        'END:VALARM',
        'END:VEVENT',
    );
}

/** The window from `from` up to `until`. */
function window(from: string, until: string): Window {
    return new Window(new Date(from), new Date(until));
}

/** The nanoseconds from 1970 to the instant `at` names, to the millisecond. */
function nanos(at: string): bigint {
    return BigInt(Date.parse(at)) * 1_000_000n;
}

/** An `IcalError` of `kind`, on `line`. */
function refusal(kind: string, line?: number): unknown {
    return expect.objectContaining({ name: 'IcalError', kind, line });
}

test('an alarm is read strictly where it says when it fires', () => {
    const read = (...lines: string[]): unknown => {
        try {
            return alarmed('DTSTART:20261224T090000Z', ...lines)
                .events()
                .strict()[0]
                ?.alarms()[0];
        } catch (error) {
            return error;
        }
    };
    const offset = read('ACTION:display', 'TRIGGER;RELATED=end;VALUE=duration:-pt5m') as Alarm;
    expect(offset.action()).toBe('DISPLAY');
    expect(offset.trigger()).toEqual({ offset: Duration.parse('-PT5M'), related: 'END' });
    expect(offset.line()).toBe(5);
    const moment = read('ACTION:AUDIO', 'TRIGGER;VALUE=DATE-TIME:19980101T050000Z') as Alarm;
    expect(moment.trigger()).toEqual({ at: new Date('1998-01-01T05:00:00Z') });
    for (const [lines, line] of [
        [['TRIGGER:-PT5M'], 5],
        [['ACTION:AUDIO'], 5],
        [['ACTION:AUDIO', 'ACTION:AUDIO', 'TRIGGER:-PT5M'], 7],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'TRIGGER:-PT5M'], 8],
        [['ACTION:AUDIO', 'TRIGGER;RELATED=MIDDLE:-PT5M'], 7],
        [['ACTION:AUDIO', 'TRIGGER;VALUE=DATE:19980101'], 7],
        [['ACTION:AUDIO', 'TRIGGER;VALUE=DATE-TIME:19980101T050000'], 7],
        [['ACTION:AUDIO', 'TRIGGER:19980101T050000Z'], 7],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:2'], 8],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'DURATION:PT5M'], 8],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:-1', 'DURATION:PT5M'], 8],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:4294967296', 'DURATION:PT5M'], 8],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:1', 'REPEAT:1', 'DURATION:PT5M'], 9],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:1', 'DURATION:-PT5M'], 9],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:1', 'DURATION:x'], 9],
        [['ACTION:AUDIO', 'TRIGGER:-PT5M', 'REPEAT:1', 'DURATION:PT5M', 'DURATION:PT5M'], 10],
    ] as const) {
        expect(read(...lines)).toEqual(refusal('value', line));
    }
});

test('an alarm keeps what it is not typed by and is written in one order', () => {
    const alarm = Alarm.new('email', { offset: new Duration(true, 2, 0), related: 'END' })
        .withProperty(Property.raw('ATTENDEE', 'mailto:a@example.com'))
        .withDescription('d')
        .withSummary('s; t')
        .withRepeat(1, new Duration(true, 0, 3600))
        .withComponent(new Component('x-note'));
    expect(alarm.repeat()?.[1].toString()).toBe('PT1H');
    const file = Calendar.new('p')
        .withComponent(alarm.toComponent())
        .write()
        .split('\r\n')
        .slice(3, 12);
    expect(file).toEqual([
        'BEGIN:VALARM',
        'ACTION:EMAIL',
        'TRIGGER;RELATED=END:-P2D',
        'REPEAT:1',
        'DURATION:PT1H',
        'SUMMARY:s\\; t',
        'DESCRIPTION:d',
        'ATTENDEE:mailto:a@example.com',
        'BEGIN:X-NOTE',
    ]);
    const start = Alarm.new('audio', { offset: new Duration(false, 0, 0), related: 'START' });
    expect(start.toComponent().find('TRIGGER')?.params()).toEqual([]);
    const ancient = new Date(0);
    ancient.setUTCFullYear(-1, 0, 1);
    expect(() => Alarm.new('audio', { at: ancient }).toComponent()).toThrow(refusal('year'));
    const back = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:EMAIL',
        'TRIGGER:-PT5M',
        'SUMMARY:a',
        'SUMMARY:b',
        'DESCRIPTION:c',
        'DESCRIPTION:d',
        'BEGIN:X-NOTE',
        'END:X-NOTE',
    )
        .events()
        .strict()[0]
        ?.alarms()[0];
    expect([back?.summary(), back?.description()]).toEqual(['a', 'c']);
    expect(back?.extra().map((property) => property.name())).toEqual(['SUMMARY', 'DESCRIPTION']);
    expect(back?.components()[0]?.name()).toBe('X-NOTE');
    const secret = Alarm.new('x-secret', { at: NOW }).withSummary('hunter2');
    expect(inspect(secret)).not.toContain('hunter2');
    expect(JSON.stringify(secret)).toBe('{}');
});

test('an alarm fires before the start or after the end, again as it repeats', () => {
    const fired = alarmed(
        'DTSTART:20261224T090000Z\r\nDTEND:20261224T100000Z',
        'ACTION:AUDIO',
        'TRIGGER;RELATED=END:PT5M',
        'REPEAT:2',
        'DURATION:PT10M',
    ).alarms(window('2026-12-24T10:10:00Z', '2026-12-24T10:25:00Z'), () => undefined);
    expect(fired.cutShort).toBe(false);
    expect(fired.fired).toHaveLength(1);
    const [firing] = fired.fired;
    expect(firing?.at).toEqual(new Date('2026-12-24T10:15:00Z'));
    expect([firing?.index, firing?.repeat, firing?.alarm.action()]).toEqual([0, 1, 'AUDIO']);
    expect(firing?.event.uid()).toBe('a');
    expect(firing?.occurrence?.starts).toEqual(new Date('2026-12-24T09:00:00Z'));
});

test('a day before is a day on the clock of the event, hours are exact', () => {
    const at = (trigger: string): Date[] =>
        alarmed(
            'DTSTART;TZID=Europe/Amsterdam:20260329T090000',
            'ACTION:DISPLAY',
            `TRIGGER:${trigger}`,
        )
            .alarms(window('2026-03-27T00:00:00Z', '2026-03-31T00:00:00Z'), (name) => name)
            .fired.map((firing) => firing.at);
    expect(at('-P1D')).toEqual([new Date('2026-03-28T08:00:00Z')]);
    expect(at('-PT24H')).toEqual([new Date('2026-03-28T07:00:00Z')]);
    expect(at('-P4294967295D')).toEqual([]);
    const utc = alarmed('DTSTART:20261224T090000Z', 'ACTION:AUDIO', 'TRIGGER:-P4294967295D');
    const span = window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z');
    expect(utc.alarms(span, () => undefined)).toEqual({ fired: [], unread: [], cutShort: false });
});

test('repeats before the window are counted past, and those at once fire at once', () => {
    const repeats = (trigger: string, every: string, from: string, until: string): number[] =>
        alarmed(
            'DTSTART:20261224T090000Z',
            'ACTION:AUDIO',
            trigger,
            'REPEAT:4294967295',
            `DURATION:${every}`,
        )
            .alarms(window(from, until), () => undefined)
            .fired.map((firing) => firing.repeat);
    expect(
        repeats('TRIGGER:-P100D', 'PT1S', '2026-12-24T00:00:00Z', '2026-12-24T00:00:02Z'),
    ).toEqual([8_607_600, 8_607_601]);
    expect(
        repeats('TRIGGER:-P20000W', 'P1W', '2026-12-01T00:00:00Z', '2026-12-15T00:00:00Z'),
    ).toEqual([19_997, 19_998]);
    expect(
        repeats(
            'TRIGGER;VALUE=DATE-TIME:18000101T000000Z',
            'PT1S',
            '2026-12-01T00:00:00Z',
            '2026-12-15T00:00:00Z',
        ),
    ).toEqual([]);
    expect(
        repeats('TRIGGER:-PT5M', 'PT0S', '2026-12-24T08:56:00Z', '2026-12-25T00:00:00Z'),
    ).toEqual([]);
    const all = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:-PT5M',
        'REPEAT:4294967295',
        'DURATION:PT0S',
    ).alarms(window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect(all.fired).toHaveLength(MOST_FIRINGS);
    expect(all.cutShort).toBe(true);
    expect(all.fired.at(-1)?.repeat).toBe(9_999);
});

test('a cancelled event does not fire, and one that cannot be read is refused', () => {
    const cancelled = calendar(
        'BEGIN:VEVENT',
        'UID:b',
        'STATUS:CANCELLED',
        'DTSTART:20261224T090000Z',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20261224T080000Z',
        'END:VALARM',
        'END:VEVENT',
    );
    const span = window('2026-12-24T00:00:00Z', '2026-12-28T00:00:00Z');
    expect(cancelled.alarms(span, () => undefined).fired).toEqual([]);
    const unread = alarmed('DTSTART:20261224T090000Z', 'ACTION:AUDIO');
    const alarms = unread.alarms(span, () => undefined);
    expect([alarms.fired, alarms.unread]).toEqual([[], [refusal('value', 5)]]);
    expect(() => alarms.strict()).toThrow(refusal('value', 5));
});

test('an alarm at a moment of an event that cannot be read does not fire', () => {
    const at = (uid: string, start: string): string[] => [
        'BEGIN:VEVENT',
        `UID:${uid}`,
        start,
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20261224T080000Z',
        'END:VALARM',
        'END:VEVENT',
    ];
    const alarms = calendar(
        ...at('zone', 'DTSTART;TZID=Nowhere:20261224T090000'),
        ...at('read', 'DTSTART:20261224T090000Z'),
        ...at('value', 'DTSTART:tomorrow'),
    ).alarms(window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect(alarms.fired.map((firing) => firing.event.uid())).toEqual(['read']);
    expect(alarms.unread.map((error) => error.kind)).toEqual(['zone', 'value']);
});

test('a type of stretch is read in any case, and one it does not know is busy', () => {
    for (const kind of BUSY_TYPES) {
        expect(busyTypeOf(kind.toLowerCase())).toBe(kind);
    }
    expect(busyTypeOf('X-AWAY')).toBe('BUSY');
});

test('busy times are merged by type, cut to the window, and say where a bound cut them', () => {
    const busy = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261223T200000Z',
        'DTEND:20261224T020000Z',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20261224T010000Z',
        'DTEND:20261224T030000Z',
        'STATUS:TENTATIVE',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:c',
        'DTSTART:20261224T020000Z',
        'DTEND:20261224T040000Z',
        'END:VEVENT',
    ).busy(window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect(busy).toEqual({
        atLeast: [
            {
                kind: 'BUSY',
                from: nanos('2026-12-24T00:00:00Z'),
                until: nanos('2026-12-24T04:00:00Z'),
            },
            {
                kind: 'BUSY-TENTATIVE',
                from: nanos('2026-12-24T01:00:00Z'),
                until: nanos('2026-12-24T03:00:00Z'),
            },
        ],
        unread: [],
        cutShort: false,
    });
});

test('a free/busy answer is read, written one line for each type, and read back', () => {
    const answer = FreeBusy.new('fb@example.com', NOW)
        .withStart(new Date('2026-12-24T00:00:00Z'))
        .withEnd(new Date('2026-12-25T00:00:00Z'))
        .withPeriod({
            kind: 'BUSY-TENTATIVE',
            from: nanos('2026-12-24T12:00:00Z'),
            until: nanos('2026-12-24T13:00:00Z'),
        })
        .withPeriod({
            kind: 'BUSY',
            from: nanos('2026-12-24T10:00:00Z'),
            until: nanos('2026-12-24T11:00:00Z'),
        })
        .withPeriod({
            kind: 'BUSY',
            from: nanos('2026-12-24T09:00:00Z'),
            until: nanos('2026-12-24T10:00:00Z'),
        })
        .withProperty(Property.raw('ORGANIZER', 'mailto:jane@example.com'))
        .withComponent(new Component('x-note'));
    const file = Calendar.new('p').withFreeBusy(answer).write();
    expect(file).toContain(
        [
            'BEGIN:VFREEBUSY',
            'UID:fb@example.com',
            'DTSTAMP:20261203T100000Z',
            'DTSTART:20261224T000000Z',
            'DTEND:20261225T000000Z',
            'FREEBUSY;FBTYPE=BUSY:20261224T090000Z/20261224T110000Z',
            'FREEBUSY;FBTYPE=BUSY-TENTATIVE:20261224T120000Z/20261224T130000Z',
            'ORGANIZER:mailto:jane@example.com',
            'BEGIN:X-NOTE',
        ].join('\r\n'),
    );
    const [back] = Calendar.read(file).freeBusy();
    expect(back?.periods()).toEqual(answer.periods());
    expect([back?.uid(), back?.stamp(), back?.start(), back?.end(), back?.line()]).toEqual([
        'fb@example.com',
        NOW,
        new Date('2026-12-24T00:00:00Z'),
        new Date('2026-12-25T00:00:00Z'),
        4,
    ]);
    expect(back?.extra()[0]?.name()).toBe('ORGANIZER');
    expect(back?.components()[0]?.name()).toBe('X-NOTE');
    expect(inspect(answer)).not.toContain('jane');
    expect(JSON.stringify(answer)).toBe('{}');
});

test('a time of a free/busy answer is a moment in UTC, and in four digits of years', () => {
    const read = (...lines: string[]): unknown => {
        try {
            return calendar('BEGIN:VFREEBUSY', ...lines, 'END:VFREEBUSY').freeBusy();
        } catch (error) {
            return error;
        }
    };
    for (const lines of [
        ['DTSTART:19971015T050000'],
        ['DTSTART:19971015T050000Z', 'DTSTART:19971015T050000Z'],
        ['DTEND:19971015T050000Z', 'DTEND:19971015T050000Z'],
        ['FREEBUSY:19971015T050000Z/19971015T060000'],
        ['FREEBUSY:19971015T050000Z/19971015T040000Z'],
        ['FREEBUSY:19971015T050000Z'],
        ['FREEBUSY:99991230T000000Z/P2D'],
    ]) {
        expect(read(...lines)).toEqual(refusal('value', 2 + lines.length));
    }
    const kept = read('UID:a', 'UID:b', 'DTSTAMP:19970901T100000', 'DTSTAMP:x') as FreeBusy[];
    expect(kept[0]?.extra().map((property) => property.name())).toEqual([
        'UID',
        'DTSTAMP',
        'DTSTAMP',
    ]);
    const nameless = read('FREEBUSY:19971015T050000Z/PT1H') as FreeBusy[];
    const written = nameless[0]?.toComponent().properties();
    expect(written?.map((property) => property.name())).toEqual(['FREEBUSY']);
    const ancient = new Date(0);
    ancient.setUTCFullYear(-1, 0, 1);
    for (const answer of [
        FreeBusy.new('u', ancient),
        FreeBusy.new('u', NOW).withEnd(ancient),
        FreeBusy.new('u', NOW).withPeriod({
            kind: 'BUSY',
            from: BigInt(ancient.getTime()) * 1_000_000n,
            until: nanos('2026-12-03T10:00:00Z'),
        }),
    ]) {
        expect(() => answer.toComponent()).toThrow(refusal('year'));
    }
});

test('a length of seconds from a time in a fold is exact from that very instant', () => {
    // Two hours from half past one end at the second half past two of the clock going back.
    const fired = alarmed(
        'DTSTART;TZID=Europe/Amsterdam:20261025T013000\r\nDURATION:PT2H',
        'ACTION:AUDIO',
        'TRIGGER;RELATED=END:-PT5M',
    ).alarms(window('2026-10-24T00:00:00Z', '2026-10-26T00:00:00Z'), (name) => name);
    expect(fired.fired.map((firing) => firing.at)).toEqual([new Date('2026-10-25T01:25:00Z')]);
});

test('repeats at once fire at once where the window starts at them', () => {
    const fired = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:-PT5M',
        'REPEAT:2',
        'DURATION:PT0S',
    ).alarms(window('2026-12-24T08:55:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect(fired.fired.map((firing) => firing.repeat)).toEqual([0, 1, 2]);
});

test('the times of events are looked for as far back as their alarms reach, and no further', () => {
    const repeated = alarmed(
        'DTSTART:20261220T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:PT0S',
        'REPEAT:10',
        'DURATION:P1D',
    ).alarms(window('2026-12-28T00:00:00Z', '2026-12-29T00:00:00Z'), () => undefined);
    expect(repeated.fired.map((firing) => firing.repeat)).toEqual([8]);
    // A time every day from 1990: a walk from the window is a few days, and one from 1970 more
    // days than are named at most.
    const often = alarmed(
        'DTSTART:19900101T000000Z\r\nRRULE:FREQ=DAILY',
        'ACTION:AUDIO',
        'TRIGGER:PT0S',
    ).alarms(window('2026-06-01T00:00:00Z', '2026-06-03T00:00:00Z'), () => undefined);
    expect([often.fired.length, often.cutShort]).toEqual([2, false]);
});

test('firings are in the order of their instants, those at one instant in the order found', () => {
    const fired = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261224T090000Z',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER:-PT1H',
        'END:VALARM',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20261224T070000Z',
        'END:VALARM',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20261224T080000Z',
        'END:VALARM',
        'END:VEVENT',
    ).alarms(window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect(fired.fired.map((firing) => [firing.at.toISOString(), firing.index])).toEqual([
        ['2026-12-24T07:00:00.000Z', 1],
        ['2026-12-24T08:00:00.000Z', 0],
        ['2026-12-24T08:00:00.000Z', 2],
    ]);
});

test('as many firings as are answered at most are every one there is', () => {
    const fired = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:-PT5M',
        'REPEAT:9999',
        'DURATION:PT0S',
    ).alarms(window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z'), () => undefined);
    expect([fired.fired.length, fired.cutShort]).toEqual([MOST_FIRINGS, false]);
});

test('a repeat past the last instant is never reached', () => {
    const repeated = alarmed(
        'DTSTART:99991201T000000Z',
        'ACTION:AUDIO',
        'TRIGGER:PT0S',
        'REPEAT:1',
        'DURATION:P1000W',
    ).alarms(window('9999-11-01T00:00:00Z', '9999-12-30T22:00:00Z'), () => undefined);
    expect([repeated.fired.map((firing) => firing.at.toISOString()), repeated.cutShort]).toEqual([
        ['9999-12-01T00:00:00.000Z'],
        false,
    ]);
});

/**
 * An event on 1 January 2026 with `before` alarms a day before it, which fire before the window; a
 * daily event from the 2nd with an alarm 5,000 days before each time and `more` at it; and an event
 * with an alarm at noon on the 1st.
 */
function manyAlarms(before: number, more: number): Calendar {
    const alarms = (count: number, trigger: string): string[] =>
        Array.from({ length: count }, () => [
            'BEGIN:VALARM',
            'ACTION:AUDIO',
            trigger,
            'END:VALARM',
        ]).flat();
    return calendar(
        'BEGIN:VEVENT',
        'UID:c',
        'DTSTART:20260101T000000Z',
        ...alarms(before, 'TRIGGER:-P1D'),
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20260102T000000Z',
        'RRULE:FREQ=DAILY',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER:-P5000D',
        'END:VALARM',
        ...alarms(more, 'TRIGGER:PT0S'),
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20260601T000000Z',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20260101T120000Z',
        'END:VALARM',
        'END:VEVENT',
    );
}

test('an alarm set at a moment is looked at once, however many times its event has', () => {
    const daily = calendar(
        'BEGIN:VEVENT',
        'DTSTART:20260101T000000Z',
        'RRULE:FREQ=DAILY',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20260101T120000Z',
        'END:VALARM',
        'END:VEVENT',
    );
    const trigger = vi.spyOn(Alarm.prototype, 'trigger');
    const alarms = daily.alarms(
        window('2026-01-01T00:00:00Z', '2026-04-01T00:00:00Z'),
        () => undefined,
    );
    const looked = trigger.mock.calls.length;
    trigger.mockRestore();
    expect(alarms.fired.map((firing) => firing.at.toISOString())).toEqual([
        '2026-01-01T12:00:00.000Z',
    ]);
    // Once for how far the alarms reach, and once to take it from those set from a time.
    expect(looked).toBe(2);
});

test('the instants worked out for alarms are bounded, in the window or not', () => {
    // The 5,003 times from the 2nd are expanded, and the one 5,000 days on is the one whose alarm
    // fires on the 1st: 51 alarms to each time, two instants each, are within the bound.
    const on = window('2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z');
    const tried = (before: number, more: number): [Alarms, number] => {
        const many = manyAlarms(before, more);
        const found = new Found(on);
        const alarms = fired(many.component(), on, () => undefined, found);
        return [alarms, found.tried];
    };
    const [some, someTried] = tried(0, 50);
    expect(some.fired.map((firing) => firing.at.toISOString())).toEqual([
        '2026-01-01T00:00:00.000Z',
        '2026-01-01T12:00:00.000Z',
    ]);
    expect(some.cutShort).toBe(false);
    // Each time's 51 alarms are two instants each: the first and the one repeat looked at. The
    // alarm at noon is one.
    expect(someTried).toBe(5_003 * 51 * 2 + 1);
    // With 101 alarms to each time, the 4,999 times before that one take more than may be worked
    // out, so it is never reached, nor is the alarm at noon on the 1st.
    // The one past the most stops the times, and noon is asked for alone.
    const [many, manyTried] = tried(0, 100);
    expect([many.fired, many.cutShort, manyTried]).toEqual([[], true, MOST_FIRINGS_TRIED + 2]);
    // The tries go in pairs, an alarm and its repeat, so the last that may be worked out is placed
    // on the one that fires: 99 alarms a day before the 1st and 4,999 times of 100 alarms take
    // 999,998, and the alarm of the next time and its repeat are the last two.
    const [last, lastTried] = tried(99, 99);
    expect(last.fired.map((firing) => firing.at.toISOString())).toEqual([
        '2026-01-01T00:00:00.000Z',
    ]);
    expect([last.cutShort, lastTried]).toEqual([true, MOST_FIRINGS_TRIED + 2]);
});

test('once one past the most firings are held, a repeat no earlier ends its alarm', () => {
    // Its every repeat is at the same instant in the window, as many as a REPEAT may name.
    const once = window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z');
    const events = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:-PT5M',
        'REPEAT:4294967295',
        'DURATION:PT0S',
    )
        .events()
        .strict();
    const found = new Found(once);
    for (const event of events) {
        for (const [index, alarm] of event.alarms().entries()) {
            const first = new Date('2026-12-24T08:55:00Z').getTime() / 1000;
            found.repeats(event, undefined, [index, alarm], first, UTC);
        }
    }
    // Each repeat up to one past the most is held, and the next, at the latest of them, is let go
    // and ends the repeats.
    expect([found.fired.length, found.tried, found.spent]).toEqual([
        MOST_FIRINGS + 1,
        MOST_FIRINGS + 2,
        false,
    ]);
});

test('the earliest firings are answered whenever they are found', () => {
    // Four thousand times of three alarms each are found first, and twelve thousand firings in all;
    // an alarm ten days before a later event, and one at a moment, fire before every one of them,
    // and are answered.
    const thrice = Array.from({ length: 3 }, () => [
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER:PT0S',
        'END:VALARM',
    ]).flat();
    const alarms = calendar(
        'BEGIN:VEVENT',
        'UID:a',
        'DTSTART:20261224T000000Z',
        'RRULE:FREQ=MINUTELY;COUNT=4000',
        ...thrice,
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:b',
        'DTSTART:20270101T000000Z',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER:-P10D',
        'END:VALARM',
        'END:VEVENT',
        'BEGIN:VEVENT',
        'UID:c',
        'BEGIN:VALARM',
        'ACTION:AUDIO',
        'TRIGGER;VALUE=DATE-TIME:20261223T000000Z',
        'END:VALARM',
        'END:VEVENT',
    ).alarms(window('2026-12-20T00:00:00Z', '2027-01-10T00:00:00Z'), () => undefined);
    expect([alarms.fired.length, alarms.cutShort]).toEqual([MOST_FIRINGS, true]);
    expect(
        alarms.fired
            .slice(0, 3)
            .map((firing) => [firing.at.toISOString(), firing.event.uid(), firing.index]),
    ).toEqual([
        ['2026-12-22T00:00:00.000Z', 'b', 0],
        ['2026-12-23T00:00:00.000Z', 'c', 0],
        ['2026-12-24T00:00:00.000Z', 'a', 0],
    ]);
    // The 9,998 earliest of the minutes' firings: 3,332 minutes of three, and two of the 3,333rd,
    // those of its first two alarms.
    const last = alarms.fired.at(-1);
    expect([last?.at.toISOString(), last?.index]).toEqual(['2026-12-26T07:32:00.000Z', 1]);
});

test('no repeat is worked out past the most that are', () => {
    const at = window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z');
    const found = new Found(at);
    // One is left, which the alarm takes, and none for the first time it fires.
    while (found.tried < MOST_FIRINGS_TRIED - 1) {
        found.tries();
    }
    const one = alarmed(
        'DTSTART:20261224T090000Z',
        'ACTION:AUDIO',
        'TRIGGER:-PT1H',
        'REPEAT:2',
        'DURATION:PT5M',
    );
    const alarms = fired(one.component(), at, () => undefined, found);
    expect([alarms.fired, alarms.cutShort]).toEqual([[], true]);
    expect(found.tried).toBe(MOST_FIRINGS_TRIED + 1);
});

test('a time nobody knows is never called free', () => {
    const on = window('2026-12-24T00:00:00Z', '2026-12-25T00:00:00Z');
    const nine = ['BEGIN:VEVENT', 'DTSTART:20261224T090000Z', 'DURATION:PT1H', 'END:VEVENT'];
    const taken = {
        kind: 'BUSY',
        from: nanos('2026-12-24T09:00:00Z'),
        until: nanos('2026-12-24T10:00:00Z'),
    };
    const whole = calendar(...nine).busy(on, () => undefined);
    expect(whole.periods()).toEqual([taken]);
    const some = calendar(...nine, 'BEGIN:VEVENT', 'DTSTART:tomorrow', 'END:VEVENT').busy(
        on,
        () => undefined,
    );
    expect([some.atLeast, some.unread]).toEqual([[taken], [refusal('value', 7)]]);
    expect(() => some.periods()).toThrow(refusal('value', 7));
    const many = calendar(
        'BEGIN:VEVENT',
        'DTSTART:20261224T000000Z',
        'DURATION:PT1S',
        'RRULE:FREQ=SECONDLY',
        'END:VEVENT',
    ).busy(on, () => undefined);
    expect([many.atLeast.length, many.unread, many.cutShort]).toEqual([1, [], true]);
    expect(() => many.periods()).toThrow(refusal('cut_short'));
});
