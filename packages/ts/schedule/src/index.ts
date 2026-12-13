/**
 * When a cron expression fires and whether a quiet window holds, read on the wall clock of a time
 * zone, the nights the clocks change included, as the Rust crate `lunarlight-schedule` reads them.
 *
 * The two nights a year a wall clock is not a line are answered one way: a time the clocks skip
 * happens at the instant they jump, once however many skipped minutes a schedule names, and a time
 * they repeat happens the first time it is reached. A zone is its name in the IANA time zone
 * database, read through `Intl`.
 *
 * - {@link Cron}, a five-field expression or one of four shortcuts, within {@link MOST_BYTES}.
 * - {@link Schedule}, a `Cron` in a zone: the next instant it fires at, and every one after.
 * - {@link Quiet}, a window of `HH:MM-HH:MM` in a zone, and the {@link Stretch} an instant is in.
 * - {@link ScheduleError}, why a text is not one, by the kind every language names it.
 * - {@link instant}, a {@link Wall} in a zone as the instant it stands for, a skipped time read as a
 *   {@link Gap} says: at the `jump`, as schedules and windows read it, or with RFC 5545's `shift` by
 *   the gap's length; and {@link wallOf}, an instant on a zone's wall clock.
 * - The calendar as numbers: {@link weekday} and {@link leap}, and a wall clock as {@link seconds}
 *   and {@link fromSeconds}. A date as days from 1970 and back, and the days of a month, are
 *   `@nightworksio/lunarlight-calendar`'s.
 */

export {
    FIRST_YEAR,
    LAST_YEAR,
    type Wall,
    fromSeconds,
    leap,
    seconds,
    weekday,
} from './calendar.ts';
export { Cron, MOST_BYTES, SHORTCUTS } from './cron.ts';
export { type Field, type Reason, ScheduleError } from './error.ts';
export { Quiet, Stretch } from './quiet.ts';
export { Schedule } from './schedule.ts';
export { type Gap, instant, wallOf } from './zone.ts';
