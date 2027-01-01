/**
 * iCalendar (RFC 5545) files read within bounds and written so that nothing in a value can start a
 * property of its own, as the Rust crate `lunarlight-ical` reads and writes them; the shared vectors
 * in `vectors/ical` hold both to that.
 *
 * - {@link Calendar.read} and {@link Calendar.readAll} read one calendar or a stream of several
 *   within {@link Limits}; {@link Calendar.events} reads each `VEVENT` into an {@link Event}, its
 *   alarms into {@link Alarm}s, as {@link Events}, and {@link Calendar.freeBusy} each `VFREEBUSY` into a
 *   {@link FreeBusy}.
 * - {@link Calendar.new}, {@link Component}, {@link Property}, {@link Event} and {@link FreeBusy}
 *   build a calendar, and {@link Calendar.write} writes it, each line folded by {@link fold} and
 *   each text escaped by {@link escaped}.
 * - {@link Calendar.occurrences} expands each event's recurrence within a {@link Window} into
 *   {@link Occurrence}s, its {@link Rule}s, `RDATE`s, `EXDATE`s and overrides applied, within a
 *   bound of work its {@link Expansion} says it met; {@link Calendar.withTimeZones} and
 *   {@link timeZone} write a `VTIMEZONE` from the zone database.
 * - {@link Calendar.alarms} lists the instants its events' alarms fire at within a window, and
 *   {@link Calendar.busy} the stretches its events take, each within a bound of work it says it met.
 * - An event that cannot be read hides no other, as an invitation is a stranger's: each answer
 *   leaves it out, says why as `unread`, and refuses as `strict` where a caller asks it to.
 *   {@link Busy.periods} always does, so that a taken time is never called free in silence.
 * - {@link IcalError}, why a file or a calendar is refused, by the kind every language names it.
 */

export { Alarm, type Related, type Trigger } from './alarm.ts';
export { BUSY_TYPES, Busy, type BusyPeriod, type BusyType, busyTypeOf } from './busy.ts';
export { Calendar, Events } from './calendar.ts';
export { IcalError, KINDS, type Kind, says } from './error.ts';
export {
    Event,
    type Range,
    type Rdate,
    STATUSES,
    type Status,
    TRANSPARENCIES,
    type Transparency,
} from './event.ts';
export { Expansion, MOST_OCCURRENCES, Occurrence, Window } from './expand.ts';
export { Alarms, type Firing, MOST_FIRINGS, MOST_FIRINGS_TRIED } from './fired.ts';
export { FreeBusy } from './freebusy.ts';
export {
    Limits,
    MOST_BYTES,
    MOST_COMPONENTS,
    MOST_DEPTH,
    MOST_LINE_BYTES,
    MOST_PARAMS,
    MOST_PROPERTIES,
} from './limits.ts';
export { type ByDay, FREQUENCIES, type Frequency, Rule, WEEKDAYS } from './rule.ts';
export { MOST_LINE_OCTETS, escaped, fold, unescaped } from './text.ts';
export { Component, Param, Property } from './tree.ts';
export { Duration, type Form, MOST_ZONE_NAME_BYTES, Period, When } from './value.ts';
export { timeZone } from './vtimezone.ts';
export { MOST_VALUES_OF_A_PROPERTY } from './write.ts';
export {
    CYCLE as MOST_DAYS_EXAMINED,
    MOST_STEPS_OF_AN_EXPANSION,
    MOST_TIMES_OF_AN_EXPANSION,
    MOST_TIMES as MOST_TIMES_OF_A_RULE,
} from './walk.ts';
