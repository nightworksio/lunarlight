// What this package answers for a vector of `vectors/ical/`, whose shapes are written at the head
// of `crates/lunarlight-ical/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`, and a case of any other is refused rather than answered as one
// it resembles.

import { fromBase64 } from '@nightworksio/lunarlight-bytes';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Calendar,
    Component,
    Duration,
    Event,
    Limits,
    Property,
    STATUSES,
    TRANSPARENCIES,
    When,
    escaped,
    fold,
    unescaped,
} from '../src/index.ts';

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
            return read(rest).flatMap((calendar) => calendar.events().map(eventOf));
        case 'write':
            return write(fields(rest, ['product', 'properties', 'events', 'components']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** What a refusal names beside its kind: the line it is on, where it is on one. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    const { line } = error as { readonly line?: number };
    return line === undefined ? {} : { line };
}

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
        extra: event.extra().length === 0 ? undefined : event.extra().map(propertyOf),
        components:
            event.components().length === 0 ? undefined : event.components().map(componentOf),
    };
    return Object.fromEntries(Object.entries(parts).filter(([, value]) => value !== undefined));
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
        'extra',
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
    for (const property of list(input['extra'])) {
        event = event.withProperty(written(property));
    }
    for (const component of list(input['components'])) {
        event = event.withComponent(part(component));
    }
    return event;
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
    for (const component of list(input['components'])) {
        calendar = calendar.withComponent(part(component));
    }
    return calendar.write();
}
