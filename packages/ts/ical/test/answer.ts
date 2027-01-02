// What this package answers for a vector of `vectors/ical/`, whose shapes are written at the head
// of `crates/lunarlight-ical/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`, and a case of any other is refused rather than answered as one
// it resembles.

import { lower } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import {
    type Fields,
    type Places,
    fields,
    list,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    Alarm,
    BUSY_TYPES,
    type BusyPeriod,
    Calendar,
    Component,
    Duration,
    Event,
    type Firing,
    FreeBusy,
    type IcalError,
    Limits,
    type Occurrence,
    Period,
    Property,
    type Rdate,
    Rule,
    STATUSES,
    TRANSPARENCIES,
    When,
    Window,
    escaped,
    fold,
    timeZone,
    unescaped,
} from '../src/index.ts';

/** What an `expand/` or an `alarm/` case asks. */
const ASKED = ['text', 'zones', 'from', 'until', 'floating', 'tally', 'strict'];

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'fold':
            return fold(text(fields(rest, ['line'])['line']));
        case 'escape':
            return escaped(text(fields(rest, ['text'])['text']));
        case 'unescape':
            return unescaped(text(fields(rest, ['value'])['value']));
        case 'read':
            return read(rest).map((calendar) => componentOf(calendar.component()));
        case 'events':
            return events(rest);
        case 'write':
            return write(
                fields(rest, [
                    'product',
                    'properties',
                    'events',
                    'free_busy',
                    'components',
                    'zones',
                ]),
            );
        case 'rule':
            return Rule.parse(text(fields(rest, ['text'])['text'])).toString();
        case 'expand':
            return expanded(fields(rest, ASKED));
        case 'alarm':
            return fired(fields(rest, ASKED));
        case 'busy':
            return busy(fields(rest, ['text', 'zones', 'from', 'until', 'floating', 'strict']));
        case 'freebusy':
            return read(rest).flatMap((calendar) => calendar.freeBusy().map(freeBusyOf));
        case 'vtimezone':
            return zoned(fields(rest, ['zone', 'years']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** What a refusal names beside its kind: the byte and the line it is at, where it is anywhere. */
export const places: Places = placesNamed('at', 'line');

/** The calendars of the vector's file, read within its limits. */
function read(rest: Fields): Calendar[] {
    const input = fields(rest, ['text', 'base64', 'limits']);
    const [file, base64] = [optional(input['text']), optional(input['base64'])];
    if ((file === undefined) === (base64 === undefined)) {
        throw new TypeError('a file is a text or base64, one of them');
    }
    const set = fields(input['limits'] ?? {}, [
        'bytes',
        'line_bytes',
        'components',
        'properties',
        'params',
        'depth',
    ]);
    const number = (name: string, otherwise: number): number => {
        const value = set[name];
        if (value !== undefined && typeof value !== 'number') {
            throw new TypeError(`${JSON.stringify(value)} is no number`);
        }
        return value ?? otherwise;
    };
    const defaults = new Limits();
    const limits = new Limits(
        number('bytes', defaults.mostBytes()),
        number('line_bytes', defaults.mostLineBytes()),
        number('components', defaults.mostComponents()),
        number('properties', defaults.mostProperties()),
        number('params', defaults.mostParams()),
        number('depth', defaults.mostDepth()),
    );
    const bytes = base64 === undefined ? undefined : fromBase64(base64);
    if (file === undefined && bytes === undefined) {
        throw new TypeError(`${String(base64)} is no base64`);
    }
    return Calendar.readAll(file ?? bytes ?? '', limits);
}

/** `count` with at least `width` digits. */
function padded(count: number, width: number): string {
    return String(count).padStart(width, '0');
}

/** `when` as the vectors write a time. */
function timeOf(when: When): Fields {
    const date = `${padded(when.year, 4)}-${padded(when.month, 2)}-${padded(when.day, 2)}`;
    const wall = `${date}T${padded(when.hour, 2)}:${padded(when.minute, 2)}:${padded(when.second, 2)}`;
    switch (when.form) {
        case 'date':
            return { date };
        case 'floating':
            return { floating: wall };
        case 'utc':
            return { utc: `${wall}Z` };
        case 'zoned':
            return { zoned: wall, zone: when.zone() };
    }
}

/** `property` as the vectors write one. */
function propertyOf(property: Property): Fields {
    const params = property
        .params()
        .map((param) => ({ name: param.name(), values: param.values() }));
    return {
        name: property.name(),
        ...(params.length === 0 ? {} : { params }),
        value: property.value(),
    };
}

/** `component` as the vectors write one. */
function componentOf(component: Component): Fields {
    return {
        name: component.name(),
        properties: component.properties().map(propertyOf),
        components: component.components().map(componentOf),
    };
}

/** `event` as the vectors write one, with the parts it has. */
function eventOf(event: Event): Fields {
    const [stamp, start, end] = [event.stamp(), event.start(), event.end()];
    const id = event.recurrenceId();
    const parts: Record<string, unknown> = {
        uid: event.uid(),
        stamp: stamp === undefined ? undefined : timeOf(When.utc(stamp))['utc'],
        sequence: event.sequence(),
        start: start === undefined ? undefined : timeOf(start),
        end: end === undefined ? undefined : timeOf(end),
        duration: event.duration()?.toString(),
        summary: event.summary(),
        description: event.description(),
        location: event.location(),
        url: event.url(),
        status: event.status()?.toLowerCase(),
        transparency: event.transparency()?.toLowerCase(),
        rules: event.rules().length === 0 ? undefined : event.rules().map(String),
        rdates: event.rdates().length === 0 ? undefined : event.rdates().map(rdateOf),
        exdates: event.exdates().length === 0 ? undefined : event.exdates().map(timeOf),
        recurrence_id: id === undefined ? undefined : timeOf(id[0]),
        range: id?.[1] === 'THISANDFUTURE' ? 'this_and_future' : undefined,
        extra: event.extra().length === 0 ? undefined : event.extra().map(propertyOf),
        alarms: event.alarms().length === 0 ? undefined : event.alarms().map(alarmOf),
        components:
            event.components().length === 0 ? undefined : event.components().map(componentOf),
    };
    return Object.fromEntries(Object.entries(parts).filter(([, value]) => value !== undefined));
}

/** The parts of `parts` that are there. */
function present(parts: Record<string, unknown>): Fields {
    return Object.fromEntries(Object.entries(parts).filter(([, value]) => value !== undefined));
}

/**
 * An instant as the vectors write one, as `jiff` writes a timestamp: in UTC, with `Z`, to the
 * second and a part of one where it has one, its digits to the last that is not zero.
 */
function instantOf(at: Date | bigint): string {
    if (typeof at !== 'bigint') {
        return `${at.toISOString().slice(0, 19)}Z`;
    }
    const nanos = ((at % 1_000_000_000n) + 1_000_000_000n) % 1_000_000_000n;
    const second = new Date(Number((at - nanos) / 1_000_000n)).toISOString().slice(0, 19);
    const part = String(nanos).padStart(9, '0').replace(/0+$/u, '');
    return `${second}${part === '' ? '' : `.${part}`}Z`;
}

/**
 * The nanoseconds from 1970 to the instant `written` names, as the vectors write one: as RFC 3339
 * writes it, its part of a second to the nanosecond, which a `Date` would cut to the millisecond.
 */
function nanosOf(written: string): bigint {
    const found = /^(.*:\d{2})(?:\.(\d{1,9}))?([Zz]|[+-]\d{2}:\d{2})$/u.exec(written);
    const millis = found === null ? Number.NaN : Date.parse(`${found[1] ?? ''}${found[3] ?? ''}`);
    if (found === null || Number.isNaN(millis)) {
        throw new TypeError(`${written} is no instant`);
    }
    return BigInt(millis) * 1_000_000n + BigInt((found[2] ?? '').padEnd(9, '0'));
}

/** `alarm` as the vectors write one, with the parts it has. */
function alarmOf(alarm: Alarm): Fields {
    const trigger = alarm.trigger();
    const repeat = alarm.repeat();
    return present({
        action: lower(alarm.action()),
        trigger:
            'at' in trigger
                ? { at: instantOf(trigger.at) }
                : present({
                      offset: trigger.offset.toString(),
                      related: trigger.related === 'END' ? 'end' : undefined,
                  }),
        repeat: repeat?.[0],
        duration: repeat?.[1].toString(),
        summary: alarm.summary(),
        description: alarm.description(),
        extra: alarm.extra().length === 0 ? undefined : alarm.extra().map(propertyOf),
        components:
            alarm.components().length === 0 ? undefined : alarm.components().map(componentOf),
    });
}

/** A stretch as the vectors write one. */
function periodOf(period: BusyPeriod): Fields {
    return {
        type: lower(period.kind),
        from: instantOf(period.from),
        until: instantOf(period.until),
    };
}

/** A free/busy answer as the vectors write one, with the parts it has. */
function freeBusyOf(answer: FreeBusy): Fields {
    const at = (moment: Date | undefined): string | undefined =>
        moment === undefined ? undefined : instantOf(moment);
    return present({
        uid: answer.uid(),
        stamp: at(answer.stamp()),
        start: at(answer.start()),
        end: at(answer.end()),
        periods: answer.periods().length === 0 ? undefined : answer.periods().map(periodOf),
        extra: answer.extra().length === 0 ? undefined : answer.extra().map(propertyOf),
        components:
            answer.components().length === 0 ? undefined : answer.components().map(componentOf),
    });
}

/** A time as the vectors write one, in one of its four forms. */
function made(value: unknown): When {
    const time = fields(value, ['date', 'floating', 'utc', 'zoned', 'zone']);
    const utc = optional(time['utc']);
    if (utc !== undefined) {
        return When.utc(new Date(utc));
    }
    const written = optional(time['date']) ?? optional(time['floating']) ?? optional(time['zoned']);
    const found = /^(-?\d+)-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}):(\d{2}))?$/u.exec(written ?? '');
    if (found === null) {
        throw new TypeError(`${String(written)} is no time`);
    }
    const [, year, month, day, hour = '0', minute = '0', second = '0'] = found;
    const [y, m, d, h, mi, s] = [year, month, day, hour, minute, second].map(Number) as [
        number,
        number,
        number,
        number,
        number,
        number,
    ];
    if (time['date'] !== undefined) {
        return When.date(y, m, d);
    }
    if (time['floating'] !== undefined) {
        return When.floating(y, m, d, h, mi, s);
    }
    return When.zoned(y, m, d, h, mi, s, text(time['zone']));
}

/** A property to write, as the vectors write one. */
function written(value: unknown): Property {
    const input = fields(value, ['name', 'params', 'text', 'texts', 'raw']);
    const name = text(input['name']);
    const given = ['text', 'texts', 'raw'].filter((key) => input[key] !== undefined);
    if (given.length !== 1) {
        throw new TypeError('a property to write has one of text, texts and raw');
    }
    let property =
        input['text'] !== undefined
            ? Property.text(name, text(input['text']))
            : input['texts'] !== undefined
              ? Property.texts(name, list(input['texts']).map(text))
              : Property.raw(name, text(input['raw']));
    for (const param of list(input['params'])) {
        const { name: paramName, values } = fields(param, ['name', 'values']);
        property = property.withParam(text(paramName), list(values).map(text));
    }
    return property;
}

/** A component to write, as the vectors write one. */
function part(value: unknown): Component {
    const input = fields(value, ['name', 'properties', 'components']);
    let component = new Component(text(input['name']));
    for (const property of list(input['properties'])) {
        component = component.withProperty(written(property));
    }
    for (const inner of list(input['components'])) {
        component = component.withComponent(part(inner));
    }
    return component;
}

/** An event to write, as the vectors write one. */
function happening(value: unknown): Event {
    const input = fields(value, [
        'uid',
        'stamp',
        'sequence',
        'start',
        'end',
        'duration',
        'summary',
        'description',
        'location',
        'url',
        'status',
        'transparency',
        'rules',
        'rdates',
        'exdates',
        'recurrence_id',
        'range',
        'extra',
        'alarms',
        'components',
    ]);
    let event = Event.new(text(input['uid']), new Date(text(input['stamp'])));
    if (typeof input['sequence'] === 'number') {
        event = event.withSequence(input['sequence']);
    }
    if (input['start'] !== undefined) {
        event = event.withStart(made(input['start']));
    }
    if (input['end'] !== undefined) {
        event = event.withEnd(made(input['end']));
    }
    const duration = optional(input['duration']);
    if (duration !== undefined) {
        const parsed = Duration.parse(duration);
        if (parsed === undefined) {
            throw new TypeError(`${duration} is no length`);
        }
        event = event.withDuration(parsed);
    }
    const texts: readonly (readonly [string, (event: Event, text: string) => Event])[] = [
        ['summary', (each, said) => each.withSummary(said)],
        ['description', (each, said) => each.withDescription(said)],
        ['location', (each, said) => each.withLocation(said)],
        ['url', (each, said) => each.withUrl(said)],
    ];
    for (const [key, withText] of texts) {
        const said = optional(input[key]);
        if (said !== undefined) {
            event = withText(event, said);
        }
    }
    const status = STATUSES.find((word) => word === optional(input['status'])?.toUpperCase());
    if (status !== undefined) {
        event = event.withStatus(status);
    }
    const transparency = TRANSPARENCIES.find(
        (word) => word === optional(input['transparency'])?.toUpperCase(),
    );
    if (transparency !== undefined) {
        event = event.withTransparency(transparency);
    }
    for (const rule of list(input['rules'])) {
        event = event.withRule(Rule.parse(text(rule)));
    }
    for (const rdate of list(input['rdates'])) {
        event = event.withRdate(rdateMade(rdate));
    }
    for (const exdate of list(input['exdates'])) {
        event = event.withExdate(made(exdate));
    }
    if (input['recurrence_id'] !== undefined) {
        const range = optional(input['range']) === 'this_and_future' ? 'THISANDFUTURE' : 'THIS';
        event = event.withRecurrenceId(made(input['recurrence_id']), range);
    }
    for (const property of list(input['extra'])) {
        event = event.withProperty(written(property));
    }
    for (const alarm of list(input['alarms'])) {
        event = event.withAlarm(alarmMade(alarm));
    }
    for (const component of list(input['components'])) {
        event = event.withComponent(part(component));
    }
    return event;
}

/** A length as the vectors write one. */
function lengthOf(value: unknown): Duration {
    const length = Duration.parse(text(value));
    if (length === undefined) {
        throw new TypeError(`${String(value)} is no length`);
    }
    return length;
}

/** An alarm to write, as the vectors write one. */
function alarmMade(value: unknown): Alarm {
    const input = fields(value, [
        'action',
        'trigger',
        'repeat',
        'duration',
        'summary',
        'description',
        'extra',
        'components',
    ]);
    const trigger = fields(input['trigger'], ['offset', 'related', 'at']);
    let alarm = Alarm.new(
        text(input['action']),
        trigger['at'] === undefined
            ? {
                  offset: lengthOf(trigger['offset']),
                  related: optional(trigger['related']) === 'end' ? 'END' : 'START',
              }
            : { at: new Date(text(trigger['at'])) },
    );
    if (typeof input['repeat'] === 'number') {
        alarm = alarm.withRepeat(input['repeat'], lengthOf(input['duration']));
    }
    const summary = optional(input['summary']);
    if (summary !== undefined) {
        alarm = alarm.withSummary(summary);
    }
    const description = optional(input['description']);
    if (description !== undefined) {
        alarm = alarm.withDescription(description);
    }
    for (const property of list(input['extra'])) {
        alarm = alarm.withProperty(written(property));
    }
    for (const component of list(input['components'])) {
        alarm = alarm.withComponent(part(component));
    }
    return alarm;
}

/** A free/busy answer to write, as the vectors write one. */
function answered(value: unknown): FreeBusy {
    const input = fields(value, ['uid', 'stamp', 'start', 'end', 'periods', 'extra', 'components']);
    let answer = FreeBusy.new(text(input['uid']), new Date(text(input['stamp'])));
    const [start, end] = [optional(input['start']), optional(input['end'])];
    if (start !== undefined) {
        answer = answer.withStart(new Date(start));
    }
    if (end !== undefined) {
        answer = answer.withEnd(new Date(end));
    }
    for (const period of list(input['periods'])) {
        const stretch = fields(period, ['type', 'from', 'until']);
        const kind = BUSY_TYPES.find((each) => lower(each) === text(stretch['type']));
        if (kind === undefined) {
            throw new TypeError(`${String(stretch['type'])} is no type of stretch`);
        }
        answer = answer.withPeriod({
            kind,
            from: nanosOf(text(stretch['from'])),
            until: nanosOf(text(stretch['until'])),
        });
    }
    for (const property of list(input['extra'])) {
        answer = answer.withProperty(written(property));
    }
    for (const component of list(input['components'])) {
        answer = answer.withComponent(part(component));
    }
    return answer;
}

/** An `RDATE` as the vectors write one: a time, or `{ "period": { "start", "end" or "duration" } }`. */
function rdateMade(value: unknown): Rdate {
    const shape = fields(value);
    if (shape['period'] === undefined) {
        return made(value);
    }
    const period = fields(shape['period'], ['start', 'end', 'duration']);
    const duration = optional(period['duration']);
    const length = duration === undefined ? undefined : Duration.parse(duration);
    return length === undefined
        ? Period.ending(made(period['start']), made(period['end']))
        : Period.lasting(made(period['start']), length);
}

/** An `RDATE` as the vectors write one. */
function rdateOf(rdate: Rdate): unknown {
    if (rdate instanceof When) {
        return timeOf(rdate);
    }
    return {
        period: Object.fromEntries(
            Object.entries({
                start: timeOf(rdate.start),
                end: rdate.end === undefined ? undefined : timeOf(rdate.end),
                duration: rdate.duration?.toString(),
            }).filter(([, each]) => each !== undefined),
        ),
    };
}

/** A lookup that knows the zones `names` lists, by those names, and no other. */
function known(names: unknown): (name: string) => string | undefined {
    const listed = list(names).map(text);
    return (name) => (listed.includes(name) ? name : undefined);
}

/** An occurrence as the vectors write one. */
function occurrenceOf(occurrence: Occurrence): Fields {
    const answer: Record<string, unknown> = {
        start: timeOf(occurrence.start),
        end: timeOf(occurrence.end),
    };
    if (occurrence.recurrenceId !== undefined) {
        answer['recurrence_id'] = timeOf(occurrence.recurrenceId);
    }
    const summary = occurrence.event.summary();
    if (summary !== undefined) {
        answer['summary'] = summary;
    }
    return answer;
}

/** The window an `expand/`, `alarm/` or `busy/` case asks about. */
function windowOf(input: Fields): Window {
    return new Window(
        nanosOf(text(input['from'])),
        nanosOf(text(input['until'])),
        optional(input['floating']),
    );
}

/** A firing as the vectors write one. */
function firingOf(firing: Firing): Fields {
    const occurrence = firing.occurrence;
    return present({
        at: instantOf(firing.at),
        alarm: firing.index,
        repeat: firing.repeat,
        start: occurrence === undefined ? undefined : timeOf(occurrence.start),
        summary: firing.event.summary(),
    });
}

/** Why each event that is passed over cannot be read, as the vectors write an error. */
function unreadOf(unread: readonly IcalError[]): Fields[] {
    return unread.map(({ kind, at, line }) => present({ error: kind, at, line }));
}

/** `answer`, with why each event that is passed over cannot be read, where any cannot. */
function withUnread(answer: Fields, unread: readonly IcalError[]): Fields {
    return unread.length === 0 ? answer : { ...answer, unread: unreadOf(unread) };
}

/** Every event of a file's calendars, and why each other cannot be read, where any cannot. */
function events(input: Fields): unknown {
    const { strict, ...file } = input;
    const held = read(file).map((calendar) => calendar.events());
    if (strict === true) {
        return held.flatMap((each) => each.strict().map(eventOf));
    }
    const all = held.flatMap((each) => each.events.map(eventOf));
    const unread = unreadOf(held.flatMap((each) => each.unread));
    return unread.length === 0 ? all : { events: all, unread };
}

/** The instants a file's alarms fire at within a window. */
function fired(input: Fields): unknown {
    const answered = Calendar.read(text(input['text'])).alarms(
        windowOf(input),
        known(input['zones']),
    );
    const alarms = input['strict'] === true ? answered.strict() : answered;
    const all = alarms.fired;
    const [first, last] = [all.at(0), all.at(-1)];
    if (input['tally'] === true && first !== undefined && last !== undefined) {
        const tally = { count: all.length, first: firingOf(first), last: firingOf(last) };
        return withUnread({ ...tally, cut_short: alarms.cutShort }, alarms.unread);
    }
    return withUnread({ fired: all.map(firingOf), cut_short: alarms.cutShort }, alarms.unread);
}

/** The stretches a file's events take within a window: at least, or all of them where it is strict. */
function busy(input: Fields): unknown {
    const taken = Calendar.read(text(input['text'])).busy(windowOf(input), known(input['zones']));
    const periods = input['strict'] === true ? taken.periods() : taken.atLeast;
    return withUnread({ periods: periods.map(periodOf), cut_short: taken.cutShort }, taken.unread);
}

/** The occurrences a file's events have within a window. */
function expanded(input: Fields): unknown {
    const window = windowOf(input);
    const answered = Calendar.read(text(input['text'])).occurrences(window, known(input['zones']));
    const expansion = input['strict'] === true ? answered.strict() : answered;
    const found = expansion.occurrences;
    const [first, last] = [found.at(0), found.at(-1)];
    if (input['tally'] === true && first !== undefined && last !== undefined) {
        const tally = {
            count: found.length,
            first: occurrenceOf(first),
            last: occurrenceOf(last),
        };
        return withUnread({ ...tally, cut_short: expansion.cutShort }, expansion.unread);
    }
    const occurrences = found.map(occurrenceOf);
    return withUnread({ occurrences, cut_short: expansion.cutShort }, expansion.unread);
}

/** A calendar holding the zone's `VTIMEZONE` for the years given. */
function zoned(input: Fields): string {
    const zone = text(input['zone']);
    const [first = 0, last = 0] = list(input['years']).map(Number);
    return Calendar.new('-//Example//Test//EN')
        .withComponent(timeZone(zone, zone, first, last))
        .write();
}

/** The file a calendar to write is written as. */
function write(input: Fields): string {
    let calendar = Calendar.new(text(input['product']));
    for (const property of list(input['properties'])) {
        calendar = calendar.withProperty(written(property));
    }
    for (const event of list(input['events'])) {
        calendar = calendar.withEvent(happening(event));
    }
    for (const answer of list(input['free_busy'])) {
        calendar = calendar.withFreeBusy(answered(answer));
    }
    for (const component of list(input['components'])) {
        calendar = calendar.withComponent(part(component));
    }
    if (input['zones'] !== undefined) {
        calendar = calendar.withTimeZones(known(input['zones']));
    }
    return calendar.write();
}
