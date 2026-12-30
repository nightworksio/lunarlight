/**
 * When a cron expression fires and whether a quiet window holds, on every day or on chosen days of
 * the week, read on the wall clock of a time zone, the nights the clocks change included, as the
 * Rust crate `lunarlight-schedule` reads them.
 *
 * The two nights a year a wall clock is not a line are answered one way: a time the clocks skip
 * happens at the instant they jump, once however many skipped minutes a schedule names, and a time
 * they repeat happens the first time it is reached. A zone is its name in the IANA time zone
 * database, read through `Intl`.
 *
 * - {@link Cron}, a five-field expression or one of {@link SHORTCUTS}, within {@link MOST_BYTES}.
 * - {@link Schedule}, a `Cron` in a zone: the next instant it fires at, and every one after.
 * - {@link Interval}, an instant every so many minutes, up to {@link MOST_MINUTES}, counted from
 *   1970, so that every process names the same ones.
 * - {@link Quiet}, a window of `HH:MM-HH:MM` in a zone, and the {@link Stretch} an instant is in.
 * - {@link Weekly}, quiet hours on chosen {@link Days} of the week, each {@link Part} the hours of a
 *   day or the whole of it, joined into one window: `Mon-Fri 22:00-07:00; Sat-Sun` is one stretch
 *   from Friday at 22:00 to Monday's midnight, the nights the clocks change included.
 * - {@link ScheduleError}, why a text is not one, by the kind every language names it.
 * - {@link instant}, a {@link Wall} in a zone as the instant it stands for, a skipped time read as a
 *   {@link Gap} says: at the `jump`, as schedules and windows read it, or with RFC 5545's `shift` by
 *   the gap's length; and {@link wallOf}, an instant on a zone's wall clock.
 * - The calendar as cron counts it: {@link weekday}, and a wall clock as {@link seconds} and
 *   {@link fromSeconds}. A date as days from 1970 and back, a leap year and the days of a month are
 *   `@nightworksio/lunarlight-calendar`'s.
 */

export { FIRST_YEAR, LAST_YEAR, type Wall, fromSeconds, seconds, weekday } from './calendar.ts';
export { Cron, SHORTCUTS } from './cron.ts';
export { type Field, MOST_BYTES, MOST_MINUTES, type Reason, ScheduleError } from './error.ts';
export { Interval } from './interval.ts';
export { Quiet, Stretch } from './quiet.ts';
export { Schedule } from './schedule.ts';
export { Days, Part, Weekly } from './weekly.ts';
export { type Gap, instant, wallOf } from './zone.ts';
