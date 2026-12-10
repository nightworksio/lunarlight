/**
 * iCalendar (RFC 5545) files read within bounds and written so that nothing in a value can start a
 * property of its own, as the Rust crate `lunarlight-ical` reads and writes them; the shared vectors
 * in `vectors/ical` hold both to that.
 *
 * - {@link Calendar.read} and {@link Calendar.readAll} read one calendar or a stream of several
 *   within {@link Limits}; {@link Calendar.events} reads each `VEVENT` into an {@link Event}.
 * - {@link Calendar.new}, {@link Component}, {@link Property} and {@link Event} build a calendar,
 *   and {@link Calendar.write} writes it, each line folded by {@link fold} and each text escaped by
 *   {@link escaped}.
 * - {@link IcalError}, why a file or a calendar is refused, by the kind every language names it.
 */

export { Calendar } from './calendar.ts';
export { IcalError, KINDS, type Reason, says } from './error.ts';
export { Event, STATUSES, type Status, TRANSPARENCIES, type Transparency } from './event.ts';
export {
    Limits,
    MOST_BYTES,
    MOST_COMPONENTS,
    MOST_DEPTH,
    MOST_LINE_BYTES,
    MOST_PARAMS,
    MOST_PROPERTIES,
} from './limits.ts';
export { MOST_LINE_OCTETS, escaped, fold, unescaped } from './text.ts';
export { Component, Param, Property } from './tree.ts';
export { Duration, type Form, When } from './value.ts';
