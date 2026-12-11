// A `VTIMEZONE` written from the zone database, as the Rust crate writes one: each change of offset
// in the years asked for as the instant it happened at, one observance for each offset the clocks
// go to from each one, its first onset its `DTSTART` and the rest its `RDATE`s, and before them all
// an observance of the offset in force when the years begin. A change that puts the clocks forward
// is `DAYLIGHT` and any other `STANDARD`, as the offsets alone say it the same in every database.
//
// `Intl` answers offsets and not the instants they change at, so each change is found by reading
// the offset every six hours and halving the stretch it changed in down to the second.

import { days, LATEST_TIMESTAMP } from '@nightworksio/lunarlight-bytes';

import { IcalError } from './error.ts';
import { Rule } from './rule.ts';
import { Component, Property } from './tree.ts';
import { readValue, wallSeconds, writtenBare, When, wallParts } from './value.ts';
import { DAY } from './walk.ts';
import { Database, TIME_ZONE } from './zone.ts';

/** How far apart the offsets are read: closer than any two changes of a zone. */
const STEP = 6 * 3600;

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

/** An observance from the offset `from` to `to`, first at `onset` and again at each of `again`. */
function observance(onset: number, from: number, to: number, again: readonly number[]): Component {
    const properties = [
        Property.raw('DTSTART', written(onset)),
        Property.raw('TZOFFSETFROM', offsetWritten(from)),
        Property.raw('TZOFFSETTO', offsetWritten(to)),
    ];
    if (again.length > 0) {
        properties.push(Property.raw('RDATE', again.map(written).join(',')));
    }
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
    const begins = days(from, 1, 1) * DAY;
    const ends = to === 9999 ? LATEST_TIMESTAMP : days(to + 1, 1, 1) * DAY;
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
        let [low, high] = [at, next];
        while (high - low > 1) {
            const middle = Math.floor((low + high) / 2);
            [low, high] = offsetAt(zone, middle) === offset ? [middle, high] : [low, middle];
        }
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
        if (component.name() !== 'VEVENT') {
            continue;
        }
        const startZone = component.find('DTSTART')?.findParam('TZID')?.value();
        for (const property of component.properties()) {
            if (property.name() === 'RRULE' && startZone !== undefined) {
                try {
                    const until = Rule.parse(property.value()).until;
                    if (until !== undefined) {
                        add(startZone, wallParts(wallSeconds(until))[0]);
                    }
                } catch {
                    // A rule that cannot be read names no year.
                }
            }
            const zone = property.findParam('TZID')?.value();
            if (zone === undefined) {
                continue;
            }
            for (const value of property.value().split(/[/,]/u)) {
                const when = readValue(value, 'DATE-TIME');
                if (when !== undefined) {
                    add(zone, when.year);
                }
            }
        }
    }
    return years;
}
