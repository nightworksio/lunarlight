import { inspect } from 'node:util';

import { Place } from '@nightworksio/lunarlight-lines';
import { expect, test, vi } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Alarm,
    BYTES,
    Calendar,
    Component,
    COMPONENTS,
    DEPTH,
    Duration,
    Event,
    fold,
    FreeBusy,
    IcalError,
    KINDS,
    Limits,
    LINE_BYTES,
    MOST_DAYS_EXAMINED,
    MOST_FIRINGS,
    MOST_FIRINGS_TRIED,
    MOST_LINE_OCTETS,
    MOST_OCCURRENCES,
    MOST_STEPS_OF_AN_EXPANSION,
    MOST_TIMES_OF_A_RULE,
    MOST_TIMES_OF_AN_EXPANSION,
    MOST_VALUES_OF_A_PROPERTY,
    MOST_ZONE_NAME_BYTES,
    PARAMS,
    Period,
    PROPERTIES,
    Property,
    Rule,
    says,
    When,
} from '../src/index.ts';

const NOW = new Date('2026-12-03T10:00:00Z');

/** What `run` refuses, as its kind and its line. */
function refused(run: () => unknown): readonly [string, number | undefined] {
    try {
        run();
    } catch (error) {
        if (error instanceof IcalError) {
            return [error.kind, error.line];
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

test('the bounds and each kind are the crate tables', () => {
    const { KINDS: kinds, ...bounds } = tables('ical');
    expect(bounds).toEqual({
        LIMITS: {
            bytes: BYTES,
            components: COMPONENTS,
            depth: DEPTH,
            line_bytes: LINE_BYTES,
            params: PARAMS,
            properties: PROPERTIES,
        },
        MOST_DAYS_EXAMINED,
        MOST_FIRINGS,
        MOST_FIRINGS_TRIED,
        MOST_LINE_OCTETS,
        MOST_OCCURRENCES,
        MOST_STEPS_OF_AN_EXPANSION,
        MOST_TIMES_OF_AN_EXPANSION,
        MOST_TIMES_OF_A_RULE,
        MOST_VALUES_OF_A_PROPERTY,
        MOST_ZONE_NAME_BYTES,
    });
    expect(KINDS.map((kind) => [kind, says(kind)])).toEqual(kinds);
    expect(says('name')).toBe('a name is not letters, digits and -');
});

test('a file is written in one fixed order, with CRLF line ends, the frame first', () => {
    const event = Event.new('a@example.nl', NOW)
        .withStart(When.utc(new Date('2026-12-24T09:00:00Z')))
        .withEnd(When.utc(new Date('2026-12-24T10:00:00Z')))
        .withSummary('Kerst; borrel')
        .withDescription('Regel 1\n\nRegel 2')
        .withLocation('Zaal, boven')
        .withUrl('https://example.nl/x')
        .withStatus('CONFIRMED');
    const file = Calendar.new('-//Voorbeeld//Website//NL')
        .withProperty(Property.raw('METHOD', 'PUBLISH'))
        .withProperty(Property.text('X-WR-CALNAME', 'Agenda'))
        .withEvent(event)
        .write();
    expect(file).toBe(
        [
            'BEGIN:VCALENDAR',
            'VERSION:2.0',
            'PRODID:-//Voorbeeld//Website//NL',
            'METHOD:PUBLISH',
            'X-WR-CALNAME:Agenda',
            'BEGIN:VEVENT',
            'UID:a@example.nl',
            'DTSTAMP:20261203T100000Z',
            'DTSTART:20261224T090000Z',
            'DTEND:20261224T100000Z',
            'SUMMARY:Kerst\\; borrel',
            'DESCRIPTION:Regel 1\\n\\nRegel 2',
            'LOCATION:Zaal\\, boven',
            'URL:https://example.nl/x',
            'STATUS:CONFIRMED',
            'END:VEVENT',
            'END:VCALENDAR',
            '',
        ].join('\r\n'),
    );
});

test('a text typed by a person never starts a property of its own', () => {
    const event = Event.new('u\r\nATTENDEE:x', NOW)
        .withSummary('t\r\nATTENDEE:mailto:x@y.nl')
        .withLocation('Naam\r\nMETHOD:REQUEST')
        .withProperty(Property.raw('ORGANIZER', 'mailto:o@y.nl').withParam('CN', ['o\nX-EVIL:3']));
    const file = Calendar.new('p\r\nX-EVIL:1')
        .withProperty(Property.raw('METHOD', 'PUBLISH'))
        .withEvent(event)
        .write();
    const names = file
        .split('\r\n')
        .filter((line) => line !== '' && !line.startsWith(' '))
        .map((line) => line.split(/[:;]/u)[0]);
    expect(names).not.toContain('ATTENDEE');
    expect(names).not.toContain('X-EVIL');
    expect(names.filter((name) => name === 'METHOD')).toHaveLength(1);
    const back = Calendar.read(file).events().strict()[0];
    expect(back?.uid()).toBe('u\nATTENDEE:x');
    expect(back?.extra()[0]?.findParam('cn')?.value()).toBe('o\nX-EVIL:3');
    expect(
        refused(() =>
            Calendar.new('p')
                .withEvent(Event.new('u', NOW).withUrl('https://x\r\nX-EVIL:3'))
                .write(),
        ),
    ).toEqual(['control', undefined]);
});

test('what is written reads back as it was, and an event ends by an end or by a duration', () => {
    const event = Event.new('a@example.com', NOW)
        .withSequence(7)
        .withStart(When.zoned(2027, 3, 6, 10, 0, 0, 'Europe/Amsterdam'))
        .withEnd(When.date(2027, 3, 7))
        .withDuration(new Duration(false, 0, 1800))
        .withSummary(`Bezichtiging ${'é'.repeat(80)}`)
        .withStatus('TENTATIVE')
        .withTransparency('TRANSPARENT')
        .withComponent(new Component('x-note'))
        .withAlarm(Alarm.new('display', { at: NOW }));
    expect(event.end()).toBeUndefined();
    const file = Calendar.new('p').withEvent(event).write();
    for (const line of file.split('\r\n')) {
        expect(new TextEncoder().encode(line).length).toBeLessThanOrEqual(MOST_LINE_OCTETS);
    }
    const back = Calendar.read(file).events().strict()[0];
    expect(back?.start()).toEqual(event.start());
    expect(back?.start()?.zone()).toBe('Europe/Amsterdam');
    expect(back?.duration()?.toString()).toBe('PT30M');
    expect(back?.summary()).toBe(event.summary());
    expect([back?.status(), back?.transparency(), back?.sequence()]).toEqual([
        'TENTATIVE',
        'TRANSPARENT',
        7,
    ]);
    expect(back?.stamp()).toEqual(NOW);
    expect(back?.components()[0]?.name()).toBe('X-NOTE');
    expect(back?.alarms()[0]?.trigger()).toEqual({ at: NOW });
    expect(back?.line()).toBe(4);
    expect([back?.end(), back?.description(), back?.location(), back?.url()]).toEqual([
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
    const ended = event.withEnd(When.date(2027, 3, 7));
    expect(ended.duration()).toBeUndefined();
    const both = new Component('VEVENT', [
        Property.raw('DTEND', '20261224'),
        Property.raw('DURATION', 'PT1H'),
    ]);
    expect(refused(() => Event.read(both))).toEqual(['end_and_duration', undefined]);
    for (const twice of [
        [Property.raw('DTEND', '20261224'), Property.raw('DTEND', '20261225')],
        [Property.raw('DURATION', 'PT1H'), Property.raw('DURATION', 'PT2H')],
        [Property.raw('RECURRENCE-ID', 'x')],
    ]) {
        expect(refused(() => Event.read(new Component('VEVENT', twice)))).toEqual([
            'value',
            undefined,
        ]);
    }
    // An event read without a UID or a stamp is written without them.
    const bare = Event.read(new Component('VEVENT', [Property.raw('DTSTART', '20261224')]));
    expect(
        bare
            .toComponent()
            .properties()
            .map((property) => property.name()),
    ).toEqual(['DTSTART']);
});

test('a time past four digits of years is refused when written', () => {
    const ancient = new Date(0);
    ancient.setUTCFullYear(-1, 5, 1);
    for (const event of [
        Event.new('u', ancient),
        Event.new('u', NOW).withStart(When.date(-1, 1, 1)),
        Event.new('u', new Date('+010000-01-01T00:00:00Z')),
        Event.new('u', NOW).withRecurrenceId(When.date(-1, 1, 1)),
        Event.new('u', NOW).withRdate(When.date(-1, 1, 1)),
        Event.new('u', NOW)
            .withStart(When.floating(2026, 1, 1, 0, 0, 0))
            .withRdate(Period.ending(When.date(-1, 1, 1), When.date(2026, 1, 1))),
        Event.new('u', NOW).withExdate(When.date(-1, 1, 1)),
    ]) {
        expect(refused(() => event.toComponent())).toEqual(['year', undefined]);
    }
});

test('what its reader refuses of a recurrence is refused when written', () => {
    const day = When.date(2026, 1, 5);
    const time = When.floating(2026, 1, 5, 9, 0, 0);
    const hour = Period.lasting(time, new Duration(false, 0, 60));
    const event = (): Event => Event.new('u', NOW);
    const rule = (text: string): Rule => Rule.parse(text);
    for (const unfit of [
        event().withRule(rule('FREQ=DAILY')),
        event().withStart(day).withRule(rule('FREQ=HOURLY')),
        event().withStart(day).withRule(rule('FREQ=DAILY;BYHOUR=9')),
        event().withStart(day).withRule(rule('FREQ=DAILY;BYMINUTE=9')),
        event().withStart(day).withRule(rule('FREQ=DAILY;BYSECOND=9')),
        event().withStart(day).withRdate(time),
        event().withStart(time).withRdate(day),
        event().withStart(day).withRdate(hour),
        event().withRdate(hour),
        event().withStart(day).withExdate(time),
        event().withStart(time).withExdate(day),
        event().withStart(day).withRecurrenceId(time),
        event().withStart(time).withRecurrenceId(day),
        event()
            .withStart(When.date(-1, 1, 1))
            .withRule(rule('FREQ=HOURLY')),
    ]) {
        expect(refused(() => unfit.toComponent())).toEqual(['recurrence', undefined]);
        expect(refused(() => Calendar.new('p').withEvent(unfit))).toEqual([
            'recurrence',
            undefined,
        ]);
    }
    for (const fits of [
        event()
            .withStart(day)
            .withRule(rule('FREQ=DAILY'))
            .withRdate(day)
            .withExdate(day)
            .withRecurrenceId(day),
        event()
            .withStart(time)
            .withRule(rule('FREQ=HOURLY;BYHOUR=9;BYMINUTE=0;BYSECOND=0'))
            .withRdate(time)
            .withRdate(hour)
            .withExdate(time)
            .withRecurrenceId(time),
        event().withRdate(day).withExdate(time),
    ]) {
        const read = Event.read(fits.toComponent());
        expect([read.rules().length, read.rdates().length, read.exdates().length]).toEqual([
            fits.rules().length,
            fits.rdates().length,
            fits.exdates().length,
        ]);
    }
});

test('a list of many values is written as several properties of a bounded number', () => {
    const from = BigInt(NOW.getTime()) * 1_000_000n;
    const hour = 3_600_000_000_000n;
    const hours = (count: number): FreeBusy => {
        let answer = FreeBusy.new('u', NOW);
        for (let each = 0n; each < BigInt(count); each += 1n) {
            const start = from + 2n * hour * each;
            answer = answer.withPeriod({ kind: 'BUSY', from: start, until: start + hour });
        }
        return answer;
    };
    for (const [count, lists] of [
        [MOST_VALUES_OF_A_PROPERTY, [MOST_VALUES_OF_A_PROPERTY]],
        [MOST_VALUES_OF_A_PROPERTY + 1, [MOST_VALUES_OF_A_PROPERTY, 1]],
    ] as const) {
        const answer = hours(count);
        const component = answer.toComponent();
        expect(
            component.findAll('FREEBUSY').map((property) => property.value().split(',').length),
        ).toEqual(lists);
        expect(FreeBusy.read(component).periods()).toEqual(answer.periods());
    }
});

test('parts that name no time, and counts past a length, are refused', () => {
    for (const made of [
        () => When.date(2026, 2, 30),
        () => When.date(10_000, 1, 1),
        () => When.date(2026, 13, 1),
        () => When.floating(2026, 1, 1, 24, 0, 0),
        () => When.floating(2026, 1, 1, 0, 60, 0),
        () => When.floating(2026, 1, 1, 0, 0, 60),
        () => When.floating(2026, 1, 1, 0, 0, 0.5),
        () => When.zoned(2026, 1, 1, 0, 0, 0, ''),
        () => new Duration(false, -1, 0),
        () => new Duration(false, 0, 4_294_967_296),
    ]) {
        expect(made).toThrow(RangeError);
    }
    expect(() => When.date(2026, 2, 30)).toThrow('the parts name no time');
    expect(() => new Duration(false, 0, 0.5)).toThrow(
        'a length counts from 0 to 4294967295 days and seconds',
    );
});

test('a time has its form, and only a moment in UTC is a moment', () => {
    const utc = When.utc(new Date('2026-12-24T09:00:00.900+01:00'));
    expect([utc.form, utc.year, utc.month, utc.day, utc.hour, utc.minute, utc.second]).toEqual([
        'utc',
        2026,
        12,
        24,
        8,
        0,
        0,
    ]);
    expect(utc.moment()).toEqual(new Date('2026-12-24T08:00:00Z'));
    expect(When.utc(new Date('0050-06-01T00:00:00Z')).moment()?.getUTCFullYear()).toBe(50);
    expect(When.date(2026, 12, 24).moment()).toBeUndefined();
    expect(When.date(0, 2, 29).form).toBe('date');
    expect(When.date(2026, 12, 24).zone()).toBeUndefined();
});

test('a moment in UTC is one of the instants the crate holds, to the second', () => {
    const edges = ['-009999-01-02T01:59:59Z', '9999-12-30T22:00:00.999Z'];
    expect(edges.map((each) => When.utc(new Date(each)).moment()?.toISOString())).toEqual([
        '-009999-01-02T01:59:59.000Z',
        '9999-12-30T22:00:00.000Z',
    ]);
    for (const past of ['-009999-01-02T01:59:58.999Z', '9999-12-30T22:00:01Z']) {
        expect(() => When.utc(new Date(past))).toThrow(
            new RangeError('the moment is past the instants there are'),
        );
    }
});

test('a length has its parts and one spelling', () => {
    const duration = Duration.parse('-P2DT3S');
    expect([duration?.negative, duration?.days, duration?.seconds]).toEqual([true, 2, 3]);
    expect(new Duration(true, 0, 0).negative).toBe(false);
    expect(new Duration(false, 0, 86_400).toString()).toBe('PT24H');
    expect(Duration.parse('P1D\n')).toBeUndefined();
    // A length says at least one count, and a `T` at least one after it.
    for (const empty of ['P', '-P', 'PT', 'P1DT']) {
        expect(Duration.parse(empty), empty).toBeUndefined();
    }
    // Weeks stand alone, and the clock's parts come in their order, each letter in either case.
    const parts = (text: string): unknown => {
        const length = Duration.parse(text);
        return length === undefined ? text : [length.negative, length.days, length.seconds];
    };
    expect(['-p2w', 'P1D', 'pt1h2m3s', '+P1dT1S', 'PT5M'].map(parts)).toEqual([
        [true, 14, 0],
        [false, 1, 0],
        [false, 0, 3723],
        [false, 1, 1],
        [false, 0, 300],
    ]);
    // Each count is at most what a Rust `u32` holds, the clock's parts together too.
    expect(['PT4294967295S', 'PT1193046H28M15S', 'P613566756W', 'P4294967295D'].map(parts)).toEqual(
        [
            [false, 0, 4_294_967_295],
            [false, 0, 4_294_967_295],
            [false, 4_294_967_292, 0],
            [false, 4_294_967_295, 0],
        ],
    );
    expect(new Duration(false, 7, 60).toString()).toBe('P7DT1M');
    for (const refused of [
        'PT1193046H28M16S',
        'PT4294967296S',
        'P613566757W',
        'P4294967296D',
        'xP1D',
        'P1W1D',
        'P1WT1H',
        'xP1W',
        'P1Wx',
        'PT1S1H',
        'PT1D',
        'P1D1D',
        'PT5\u017F',
        'x',
    ]) {
        expect(Duration.parse(refused), refused).toBeUndefined();
    }
});

test('each limit is set by its name and answered by most', () => {
    const limits = new Limits()
        .bytes(1)
        .lineBytes(2)
        .components(3)
        .properties(4)
        .params(5)
        .depth(6);
    expect([
        limits.mostBytes(),
        limits.mostLineBytes(),
        limits.mostComponents(),
        limits.mostProperties(),
        limits.mostParams(),
        limits.mostDepth(),
    ]).toEqual([1, 2, 3, 4, 5, 6]);
    expect(() => new Limits().depth(-1)).toThrow(RangeError);
});

test('a refusal says its line, its reason and its limit', () => {
    let error: unknown;
    try {
        Calendar.read(`BEGIN:VCALENDAR\r\nX:${'a'.repeat(20)}`, new Limits().lineBytes(15));
    } catch (caught) {
        error = caught;
    }
    expect(error).toBeInstanceOf(IcalError);
    expect((error as IcalError).message).toBe(
        'line 2: a line is longer than is read, which is 15 bytes',
    );
    expect((error as IcalError).most).toBe(15);
    for (const [kind, one, many] of [
        ['too_many_components', 'component', 'components'],
        ['too_many_properties', 'property', 'properties'],
        ['too_many_params', 'value', 'values'],
        ['too_deep', 'level', 'levels'],
        ['too_large', 'byte', 'bytes'],
        ['line_too_long', 'byte', 'bytes'],
    ] as const) {
        expect(new IcalError(kind, undefined, 7).message).toBe(`${says(kind)}, which is 7 ${many}`);
        expect(new IcalError(kind, undefined, 1).message).toBe(`${says(kind)}, which is 1 ${one}`);
    }
    // A reason that is no limit says no limit, and one about the whole file no line.
    const placed = new IcalError('syntax', new Place(40, 3));
    expect(placed.message).toBe(`line 3: ${says('syntax')}`);
    expect([placed.place, placed.at, placed.line]).toEqual([new Place(40, 3), 40, 3]);
    const whole = new IcalError('empty');
    expect(whole.message).toBe(says('empty'));
    expect([whole.place, whole.at, whole.line]).toEqual([undefined, undefined, undefined]);
    expect(JSON.parse(JSON.stringify(new IcalError('too_deep', new Place(9, 3), 6).said))).toEqual({
        id: 'lines.on_line',
        arguments: {
            line: 3,
            fault: {
                id: 'ical.part.levels',
                arguments: { what: { id: 'ical.kind.too_deep', arguments: {} }, most: 6 },
            },
        },
    });
});

test('a refusal is at the first byte of its content line, as is what was read', () => {
    const place = (file: string): readonly [number, number] | undefined => {
        try {
            Calendar.readAll(file);
        } catch (error) {
            if (error instanceof IcalError) {
                const at = error.place;
                return at === undefined ? undefined : [at.offset, at.line];
            }
            throw error;
        }
        throw new Error('nothing was refused');
    };
    // A byte order mark is counted, and a fold is of the line before it.
    expect(place('\uFEFFBEGIN:VCALENDAR\r\nX:1\r\n x\r\nY\r\nEND:VCALENDAR')).toEqual([29, 4]);
    // Whatever ends a line, and a component left open is at its `BEGIN`.
    expect(place('BEGIN:VCALENDAR\nX:1\rBEGIN:VEVENT\r\n')).toEqual([20, 3]);
    expect(place('')).toBeUndefined();
    const lines = ['BEGIN:VCALENDAR', 'VERSION:2.0', ' x', 'BEGIN:VEVENT', 'SUMMARY:a'];
    const [calendar] = Calendar.readAll([...lines, 'END:VEVENT', 'END:VCALENDAR'].join('\r\n'));
    const component = calendar?.component();
    const event = component?.components()[0];
    expect([component?.place(), event?.place(), event?.find('SUMMARY')?.place()]).toEqual([
        new Place(0, 1),
        new Place(34, 4),
        new Place(48, 5),
    ]);
    expect(Property.raw('A', 'b').place()).toBeUndefined();
    expect(new Component('A').place()).toBeUndefined();
});

test('one calendar is read, more are refused where the second begins, and text is bytes of UTF-8', () => {
    const one = 'BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n';
    expect(Calendar.read(one).component().name()).toBe('VCALENDAR');
    expect(refused(() => Calendar.read(one + one))).toEqual(['several', 3]);
    // A parameter's value that runs to the end of its line leaves the line no value.
    expect(refused(() => Calendar.read('BEGIN:VCALENDAR\r\nX;A=b\r\nEND:VCALENDAR'))).toEqual([
        'syntax',
        2,
    ]);
    expect(Calendar.readAll(new TextEncoder().encode(one + one))).toHaveLength(2);
    expect(refused(() => Calendar.read(`BEGIN:VCALENDAR\r\nX:a\uD800b\r\nEND:VCALENDAR`))).toEqual([
        'not_text',
        2,
    ]);
    expect(
        Calendar.read('BEGIN:VCALENDAR\r\nX:😀\r\nEND:VCALENDAR')
            .component()
            .properties()[0]
            ?.value(),
    ).toBe('😀');
});

test('a line is read by the grammar, and refused before a limit where it is not in it', () => {
    const read = (line: string, limits = new Limits()): unknown =>
        Calendar.read(`BEGIN:VCALENDAR\r\n${line}\r\nEND:VCALENDAR`, limits)
            .component()
            .properties()[0];
    // A parameter's name is followed by `=`, and a name starts its line.
    expect(refused(() => read('X;A:B=C:v'))).toEqual(['syntax', 2]);
    expect(refused(() => read('.:A'))).toEqual(['syntax', 2]);
    // A quote that is not closed, or one inside a value, is no value, however many there are.
    const one = new Limits().params(1);
    expect(refused(() => read('X;A=1;B="open:v', one))).toEqual(['syntax', 2]);
    expect(refused(() => read('X;A=1;B=b"c":v', one))).toEqual(['syntax', 2]);
    expect(refused(() => read('X;A=1;B=2:v', one))).toEqual(['too_many_params', 2]);
    const quoted = read('X;A="a:b;c",d:v') as Property;
    expect([quoted.params()[0]?.values(), quoted.value()]).toEqual([['a:b;c', 'd'], 'v']);
});

test('only the three bytes of a byte order mark are passed over before the first line', () => {
    const calendar = new TextEncoder().encode('BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n');
    expect(
        Calendar.read(Uint8Array.of(0xef, 0xbb, 0xbf, ...calendar))
            .component()
            .name(),
    ).toBe('VCALENDAR');
    for (const start of [
        [0x41, 0xbb, 0xbf],
        [0xef, 0x41, 0xbf],
        [0xef, 0xbb, 0x41],
        [0xef, 0x41, 0x41],
    ]) {
        expect(refused(() => Calendar.read(Uint8Array.of(...start, ...calendar)))).toEqual([
            'not_text',
            1,
        ]);
    }
});

test('the first of each property an event is typed by is read, and the rest are kept', () => {
    const event = (...lines: string[]): Event | undefined =>
        Calendar.read(
            ['BEGIN:VCALENDAR', 'BEGIN:VEVENT', ...lines, 'END:VEVENT', 'END:VCALENDAR'].join(
                '\r\n',
            ),
        )
            .events()
            .strict()[0];
    const twice = event(
        'DTSTAMP:20261203T100000Z',
        'DTSTAMP:20261204T100000Z',
        'SEQUENCE:2',
        'SEQUENCE:3',
        'STATUS:CANCELLED',
        'STATUS:CONFIRMED',
        'TRANSP:TRANSPARENT',
        'TRANSP:OPAQUE',
        'X-WORD:TENTATIVE',
    );
    expect([
        twice?.stamp(),
        twice?.sequence(),
        twice?.status(),
        twice?.transparency(),
        twice?.extra().map((property) => property.value()),
    ]).toEqual([
        new Date('2026-12-03T10:00:00Z'),
        2,
        'CANCELLED',
        'TRANSPARENT',
        ['20261204T100000Z', '3', 'CONFIRMED', 'OPAQUE', 'TENTATIVE'],
    ]);
    // A word is read as a transparency only where TRANSP writes it.
    expect(event('X-WORD:OPAQUE')?.transparency()).toBeUndefined();
    // A version is an optional `+` and digits, and at most what a Rust `u32` holds.
    for (const [written, read] of [
        ['+0105', 105],
        ['4294967295', 4_294_967_295],
        ['4294967296', undefined],
        ['5x', undefined],
        ['x5', undefined],
        ['', undefined],
    ] as const) {
        expect(event(`SEQUENCE:${written}`)?.sequence(), written).toBe(read);
    }
    // A day and a time are read from their first digit, whatever is written before it.
    for (const start of [
        'DTSTART;VALUE=DATE:x20261203',
        'DTSTART:120261203',
        'DTSTART:x20261203T100000Z',
    ]) {
        expect(
            refused(() => event(start)),
            start,
        ).toEqual(['value', 3]);
    }
    // Both an end and a length are refused on the line of the later of them.
    expect(
        refused(() => event('DTSTART:20261203T100000Z', 'DTEND:20261203T110000Z', 'DURATION:PT1H')),
    ).toEqual(['end_and_duration', 5]);
});

test('a name is held in upper case and found in any', () => {
    const property = Property.raw('x-wr-calname', 'a').withParam('language', ['nl']);
    const component = new Component('vevent')
        .withProperty(property)
        .withProperty(Property.raw('X-WR-CALNAME', 'b'));
    expect(component.name()).toBe('VEVENT');
    expect(component.find('X-Wr-Calname')).toBe(property);
    expect(component.findAll('x-WR-calname')).toHaveLength(2);
    expect(component.find('SUMMARY')).toBeUndefined();
    expect(property.findParam('TZID')).toBeUndefined();
    expect(property.params()[0]?.values()).toEqual(['nl']);
    expect(Property.raw('X', '').withParam('X-NONE', []).params()[0]?.value()).toBe('');
    expect([property.line(), component.line()]).toEqual([undefined, undefined]);
});

test('a text is escaped when its property is made and read back whole', () => {
    const property = Property.text('SUMMARY', 'a;b,c\nd');
    expect(property.value()).toBe('a\\;b\\,c\\nd');
    expect(property.asText()).toBe('a;b,c\nd');
    const list = Property.texts('CATEGORIES', ['a,b', 'c', 'é\\']);
    expect(list.value()).toBe('a\\,b,c,é\\\\');
    expect(list.asTexts()).toEqual(['a,b', 'c', 'é\\']);
    expect(Property.raw('X', ',').asTexts()).toEqual(['', '']);
});

test('nothing a value says is logged or turned into JSON', () => {
    const property = Property.text('DESCRIPTION', 'password hunter2').withParam('CN', [
        'secret name',
    ]);
    const event = Event.new('secret-uid', NOW)
        .withSummary('password hunter2')
        .withProperty(property);
    const calendar = Calendar.new('secret product').withEvent(event);
    for (const value of [property, event, calendar, calendar.component(), property.params()[0]]) {
        const shown = inspect(value, { depth: 10, showHidden: true }) + JSON.stringify(value);
        expect(shown).not.toContain('hunter2');
        expect(shown).not.toContain('secret');
    }
});

test('a component nested past any stack is written', () => {
    let component = new Component('X-0');
    for (let level = 0; level < 2000; level += 1) {
        component = new Component('X-1').withComponent(component);
    }
    expect(Calendar.new('p').withComponent(component).write().split('BEGIN:')).toHaveLength(2003);
});

test('lines are folded at 75 octets and never inside a character', () => {
    const line = `DESCRIPTION:${'é'.repeat(100)}`;
    const pieces = fold(line).split('\r\n');
    expect(pieces.length).toBeGreaterThan(2);
    expect(pieces.map((piece, index) => (index === 0 ? piece : piece.slice(1))).join('')).toBe(
        line,
    );
    expect(pieces.slice(1).every((piece) => piece.startsWith(' '))).toBe(true);
    expect(fold('a'.repeat(100))).toBe(`${'a'.repeat(75)}\r\n ${'a'.repeat(25)}`);
    expect(fold(`${'a'.repeat(73)}😀`)).toBe(`${'a'.repeat(73)}\r\n 😀`);
    expect(fold(`${'a'.repeat(72)}ß`)).toBe(`${'a'.repeat(72)}ß`);
});

test('a zone name is read up to its most bytes, counted in UTF-8', () => {
    const at = (zone: string) =>
        Calendar.read(
            [
                'BEGIN:VCALENDAR',
                'BEGIN:VEVENT',
                'UID:a',
                `DTSTART;TZID=${zone}:20261224T090000`,
                'END:VEVENT',
                'END:VCALENDAR',
                '',
            ].join('\r\n'),
        )
            .events()
            .strict()[0]
            ?.start();
    // Four bytes a character, so the bound is counted in bytes.
    const most = '\u{1F30D}'.repeat(MOST_ZONE_NAME_BYTES / 4);
    expect(at(most)?.zone()).toBe(most);
    expect(refused(() => at(`${most}x`))).toEqual(['value', 4]);
    expect(MOST_ZONE_NAME_BYTES).toBe(256);
});

test('a line of many parameter values is read by place, and never copied for each', () => {
    const many = 2_000;
    const line = `X;A=${'a,'.repeat(many)};B=${'"b",'.repeat(many)}:v`;
    const text = `BEGIN:VCALENDAR\r\n${line}\r\nEND:VCALENDAR`;
    // The characters of every text taken from another while the line is read.
    const taken = [
        vi.spyOn(String.prototype, 'slice'),
        vi.spyOn(String.prototype, 'substring'),
        vi.spyOn(String.prototype, 'replace'),
    ];
    const read = Calendar.read(text);
    const copied = taken
        .flatMap((spy) => spy.mock.results)
        .reduce((sum, { value }) => sum + String(value).length, 0);
    for (const spy of taken) {
        spy.mockRestore();
    }
    const [property] = read.component().properties();
    expect(property?.params().map((param) => param.values().length)).toEqual([many + 1, many + 1]);
    // A few times the line: to cut its front off for each value would copy it thousands of times.
    expect(copied).toBeLessThan(10 * line.length);
    // Each value is taken from the line once, so the copies are seen.
    expect(copied).toBeGreaterThanOrEqual(2 * many);
});
