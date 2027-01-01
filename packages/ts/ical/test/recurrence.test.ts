import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Calendar, Duration, Event, Period, Rule, When, Window, timeZone } from '../src/index.ts';
import { offsetOf } from '../src/zone.ts';

const STAMP = new Date('2026-01-01T00:00:00Z');

/** A calendar of one event of `lines`. */
function calendar(...lines: string[]): Calendar {
    const all = [
        'BEGIN:VCALENDAR',
        'BEGIN:VEVENT',
        'UID:a',
        ...lines,
        'END:VEVENT',
        'END:VCALENDAR',
    ];
    return Calendar.read(all.join('\r\n') + '\r\n');
}

/** An `IcalError` of `kind`, on `line`. */
function refusal(kind: string, line?: number): unknown {
    return expect.objectContaining({ name: 'IcalError', kind, line });
}

test('a rule is read into its parts and written in one spelling', () => {
    const rule = Rule.parse('freq=monthly;interval=2;count=3;byday=-1fr,mo;bymonthday=13;wkst=su');
    expect([rule.frequency, rule.interval, rule.count, rule.weekStart]).toEqual([
        'MONTHLY',
        2,
        3,
        6,
    ]);
    expect(rule.days).toEqual([
        { ordinal: undefined, weekday: 0 },
        { ordinal: -1, weekday: 4 },
    ]);
    expect(rule.withinADay()).toBe(false);
    expect(String(rule)).toBe(
        'FREQ=MONTHLY;INTERVAL=2;COUNT=3;BYDAY=MO,-1FR;BYMONTHDAY=13;WKST=SU',
    );
    expect(Rule.parse('FREQ=HOURLY;UNTIL=20261224').until?.form).toBe('date');
    expect(Rule.parse('FREQ=HOURLY').withinADay()).toBe(true);
    for (const text of [
        '',
        'FREQ',
        'FREQ=DAILY;FREQ=DAILY',
        'FREQ=DAILY;X=1',
        'BYDAY=MO',
        'FREQ=DAILY;COUNT=99999999999',
        'FREQ=DAILY;BYDAY=M',
        'FREQ=DAILY;BYDAY=+MO',
        'FREQ=WEEKLY;WKST=XX',
    ]) {
        expect(() => Rule.parse(text)).toThrow(refusal('value'));
    }
});

test('an offset is read as a VTIMEZONE writes it', () => {
    expect(
        ['+0100', '-0330', '+002032', '-0000', '+2400', '+0160', '+010060', '+01'].map(offsetOf),
    ).toEqual([3600, -12_600, 1232, undefined, undefined, undefined, undefined, undefined]);
});

test('an occurrence says when, of which event, and which time of it', () => {
    const file = calendar(
        'DTSTART;TZID=Europe/Amsterdam:20260105T090000',
        'DURATION:PT1H',
        'RRULE:FREQ=DAILY;COUNT=2',
        'SUMMARY:Standup',
    );
    const window = new Window(new Date('2026-01-05T00:00:00Z'), new Date('2026-01-06T00:00:00Z'));
    expect(window.floating).toBe('UTC');
    const expansion = file.occurrences(window, (name) => name);
    expect(expansion.cutShort).toBe(false);
    const [occurrence] = expansion.occurrences;
    expect(occurrence?.event.summary()).toBe('Standup');
    expect(occurrence?.starts).toEqual(new Date('2026-01-05T08:00:00Z'));
    expect(occurrence?.ends).toEqual(new Date('2026-01-05T09:00:00Z'));
    expect(occurrence?.recurrenceId).toEqual(occurrence?.start);
    expect(occurrence?.end.zone()).toBe('Europe/Amsterdam');
});

test('a zone neither the file nor the caller knows is refused on its line', () => {
    const file = calendar('DTSTART;TZID=Nowhere:20260105T090000');
    const window = new Window(new Date('2026-01-05T00:00:00Z'), new Date('2026-01-06T00:00:00Z'));
    expect(() => file.occurrences(window, () => undefined).strict()).toThrow(refusal('zone', 4));
    const zoned = Calendar.new('p').withEvent(
        Event.new('a', STAMP).withStart(When.zoned(2026, 1, 5, 9, 0, 0, 'Nowhere')),
    );
    expect(() => zoned.withTimeZones(() => undefined)).toThrow(refusal('zone'));
});

test('a rule that cannot be read names no year a zone is given for', () => {
    const file = calendar('DTSTART;TZID=Europe/Amsterdam:20260105T090000', 'RRULE:FREQ=NEVER');
    const zones = file
        .withTimeZones(() => 'Europe/Amsterdam')
        .component()
        .components()
        .filter((component) => component.name() === 'VTIMEZONE');
    expect(zones.map((zone) => zone.find('TZID')?.asText())).toEqual(['Europe/Amsterdam']);
});

test('the zones a calendar is given are in the order of their names in UTF-8', () => {
    // U+FF61 is EF BD A1 in UTF-8 and U+1F600 is F0 9F 98 80, though its first unit in UTF-16 is
    // the lower, D83D.
    const named = Calendar.new('p').withEvent(
        Event.new('a', STAMP)
            .withStart(When.zoned(2026, 1, 5, 9, 0, 0, '\u{1F600}'))
            .withEnd(When.zoned(2026, 1, 5, 10, 0, 0, '\u{FF61}')),
    );
    const zones = named
        .withTimeZones(() => 'Europe/Amsterdam')
        .component()
        .components()
        .flatMap((component) => component.find('TZID')?.asText() ?? []);
    expect(zones).toEqual(['\u{FF61}', '\u{1F600}']);
});

test('the times an event recurs by are typed and written back', () => {
    const at = (text: string): When => When.utc(new Date(text));
    const event = Event.new('r', STAMP)
        .withStart(at('2026-01-05T09:00:00Z'))
        .withRule(Rule.parse('FREQ=WEEKLY;COUNT=3'))
        .withRdate(at('2026-01-07T09:00:00Z'))
        .withRdate(Period.lasting(at('2026-01-08T09:00:00Z'), new Duration(false, 0, 900)))
        .withRdate(Period.ending(at('2026-01-09T09:00:00Z'), at('2026-01-09T10:00:00Z')))
        .withExdate(at('2026-01-12T09:00:00Z'))
        .withRecurrenceId(at('2026-01-05T09:00:00Z'), 'THISANDFUTURE');
    const read = Event.read(event.toComponent());
    expect(read.rules().map(String)).toEqual(['FREQ=WEEKLY;COUNT=3']);
    expect(read.rdates()).toEqual(event.rdates());
    expect(read.exdates()).toEqual(event.exdates());
    expect(read.recurrenceId()).toEqual([at('2026-01-05T09:00:00Z'), 'THISANDFUTURE']);
    expect(
        Event.new('s', STAMP).withRecurrenceId(at('2026-01-05T09:00:00Z')).recurrenceId()?.[1],
    ).toBe('THIS');
    expect(Period.read('20260101T000000Z')).toBeUndefined();
    expect(Period.read('x/PT1H')).toBeUndefined();
    expect(Period.read('20260101T000000Z/-PT1H')).toBeUndefined();
    expect(Period.read('20260101T000000Z/x')).toBeUndefined();
    expect(
        Period.ending(When.date(-1, 1, 1), at('2026-01-01T00:00:00Z')).written(),
    ).toBeUndefined();
    expect(
        Period.ending(at('2026-01-01T00:00:00Z'), When.date(-1, 1, 1)).written(),
    ).toBeUndefined();
    expect(inspect(read)).not.toContain('2026');
});

test('a VTIMEZONE is refused for a year outside four digits, and Tokyo has one observance', () => {
    for (const [first, last] of [
        [-1, 2026],
        [2026, 10_000],
        [2026.5, 2026],
    ] as const) {
        expect(() => timeZone('x', 'Europe/Amsterdam', first, last)).toThrow(refusal('year'));
    }
    expect(timeZone('Asia/Tokyo', 'Asia/Tokyo', 9999, 9999).components()).toHaveLength(1);
});

test('a zone is written for the years its times say, and a rule without an end or a value no time says none', () => {
    const file = calendar(
        'DTSTART;TZID=Europe/Amsterdam:20260105T090000',
        'RRULE:FREQ=DAILY',
        'EXDATE;TZID=Europe/Amsterdam;VALUE=DATE:20300106',
        'RDATE;TZID=Europe/Amsterdam;VALUE=PERIOD:20260107T090000/PT1H',
    );
    const zone = file
        .withTimeZones((name) => name)
        .component()
        .components()
        .find((component) => component.name() === 'VTIMEZONE');
    const written = zone
        ?.components()
        .flatMap((observance) => [observance.find('DTSTART'), observance.find('RDATE')])
        .flatMap((property) => property?.value().split(',') ?? []);
    expect(written?.length).toBeGreaterThan(1);
    expect(written?.every((value) => value.startsWith('2026'))).toBe(true);
});
