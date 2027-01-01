// A `VTIMEZONE` written from the zone database, as the Rust crate writes one: each change of offset
// in the years asked for as the instant it happened at, one observance for each offset the clocks
// go to from each one, its first onset its `DTSTART` and the rest its `RDATE`s, and before them all
// an observance of the offset in force when the years begin. A change that puts the clocks forward
// is `DAYLIGHT` and any other `STANDARD`, as the offsets alone say it the same in every database.
//
// `Intl` answers offsets and not the instants they change at, so each change is found by reading
// the offset every six hours and halving the stretch it changed in down to the second.

import { LATEST_TIMESTAMP } from '@nightworksio/lunarlight-shared';
import { days } from '@nightworksio/lunarlight-calendar';

import { IcalError } from './error.ts';
import { Rule } from './rule.ts';
import { Component, Property } from './tree.ts';
import { readValue, wallSeconds, writtenBare, When, wallParts } from './value.ts';
import { DAY } from './walk.ts';
import { listed } from './write.ts';
import { Database, STEP, TIME_ZONE } from './zone.ts';

/** The offset of the zone `zone` names at the second `at`. */
function offsetAt(zone: string, at: number): number {
    // Each second a zone is written for, in the years 0 to 9999, is on a wall clock of the years
    // read in.
    return Number(new Database(zone).wall(at)) - at;
}

/** An offset as a `VTIMEZONE` writes it: `+0100`, `-0330`, or `+002032` where it has seconds. */
export function offsetWritten(offset: number): string {
    const total = Math.abs(offset);
    const two = (count: number): string => String(count).padStart(2, '0');
    const [hours, minutes, rest] = [
        Math.floor(total / 3600),
        Math.floor((total % 3600) / 60),
        total % 60,
    ];
    return `${offset < 0 ? '-' : '+'}${two(hours)}${two(minutes)}${rest === 0 ? '' : two(rest)}`;
}

/** The wall clock `wall` written as a `DTSTART` writes one. */
function written(wall: number): string {
    const [year, month, day, hour, minute, second] = wallParts(wall);
    // A zone is written for the years 0 to 9999 alone, each of which four digits write.
    return String(writtenBare(When.floating(year, month, day, hour, minute, second)));
}

/**
 * An observance from the offset `from` to `to`, first at `onset` and again at each of `again`, the
 * times again written at most `MOST_VALUES_OF_A_PROPERTY` to an `RDATE`, so that no line
 * passes the one a reader reads.
 */
function observance(onset: number, from: number, to: number, again: readonly number[]): Component {
    const properties = [
        Property.raw('DTSTART', written(onset)),
        Property.raw('TZOFFSETFROM', offsetWritten(from)),
        Property.raw('TZOFFSETTO', offsetWritten(to)),
        ...listed(again.map(written)).map((list) => Property.raw('RDATE', list)),
    ];
    return new Component(to > from ? 'DAYLIGHT' : 'STANDARD', properties, []);
}

/**
 * The `VTIMEZONE` of the IANA zone `zone`, named `name`, for the years `first` to `last` either way
 * round: every change of its offset from the start of the one to the end of the other.
 *
 * @throws {IcalError} `year` where a year is outside 0 to 9999
 * @throws {RangeError} where `Intl` does not know the zone
 */
export function timeZone(name: string, zone: string, first: number, last: number): Component {
    if (![first, last].every((year) => Number.isInteger(year) && year >= 0 && year <= 9999)) {
        throw new IcalError('year');
    }
    const [from, to] = [Math.min(first, last), Math.max(first, last)];
    // 1 January is a date of every year, so each counts.
    const begins = Number(days(from, 1, 1)) * DAY;
    const ends = to === 9999 ? LATEST_TIMESTAMP : Number(days(to + 1, 1, 1)) * DAY;
    const initial = offsetAt(zone, begins);
    // Each change by the offsets it is from and to: those, its first onset and the rest.
    const changes = new Map<string, [number, number, number, number[]]>();
    let [at, offset] = [begins, initial];
    while (at < ends) {
        const next = Math.min(at + STEP, ends);
        if (offsetAt(zone, next) === offset) {
            at = next;
            continue;
        }
        const high = changeIn(zone, offset, at, next);
        const after = offsetAt(zone, high);
        if (high < ends) {
            const key = `${String(offset)} ${String(after)}`;
            const change = changes.get(key);
            if (change === undefined) {
                changes.set(key, [offset, after, high + offset, []]);
            } else {
                change[3].push(high + offset);
            }
        }
        [at, offset] = [high, after];
    }
    const observances = [observance(begins, initial, initial, [])];
    for (const [before, after, onset, again] of changes.values()) {
        observances.push(observance(onset, before, after, again));
    }
    return new Component(TIME_ZONE, [Property.text('TZID', name)], observances);
}

/**
 * The first second from `low` to `high` at which `zone`'s offset is no longer `offset`, which it is
 * at `low` and is not at `high`: found by halving the stretch between them.
 */
function changeIn(zone: string, offset: number, low: number, high: number): number {
    let [before, after] = [low, high];
    while (after - before > 1) {
        const middle = Math.floor((before + after) / 2);
        [before, after] = offsetAt(zone, middle) === offset ? [middle, after] : [before, middle];
    }
    return after;
}

/**
 * The years each zone `TZID`s name in `calendar`'s events, by name: from the earliest year a time
 * in it is written in to the latest, the `UNTIL` of a rule whose start is in it among them.
 */
export function yearsNamed(calendar: Component): Map<string, [number, number]> {
    const years = new Map<string, [number, number]>();
    const add = (zone: string, year: number): void => {
        const [low, high] = years.get(zone) ?? [year, year];
        years.set(zone, [Math.min(low, year), Math.max(high, year)]);
    };
    for (const component of calendar.components()) {
        if (component.name() === 'VEVENT') {
            eventYears(component, add);
        }
    }
    return years;
}

/** Adds by `add` each year a time of the event `component` is written in, by the zone it names. */
function eventYears(component: Component, add: (zone: string, year: number) => void): void {
    const startZone = component.find('DTSTART')?.findParam('TZID')?.value();
    for (const property of component.properties()) {
        if (startZone !== undefined) {
            const until = untilYear(property);
            if (until !== undefined) {
                add(startZone, until);
            }
        }
        const zone = property.findParam('TZID')?.value();
        if (zone !== undefined) {
            for (const year of yearsWritten(property)) {
                add(zone, year);
            }
        }
    }
}

/** The year the `UNTIL` of `property` is written in, where it is an `RRULE` that can be read. */
function untilYear(property: Property): number | undefined {
    if (property.name() !== 'RRULE') {
        return undefined;
    }
    try {
        const until = Rule.parse(property.value()).until;
        return until === undefined ? undefined : wallParts(wallSeconds(until))[0];
    } catch {
        // A rule that cannot be read names no year.
        return undefined;
    }
}

/** The years of the times `property` holds, as written. */
function yearsWritten(property: Property): number[] {
    return property
        .value()
        .split(/[/,]/u)
        .flatMap((value) => {
            const when = readValue(value, 'DATE-TIME');
            return when === undefined ? [] : [when.year];
        });
}
