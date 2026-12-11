// A number read as a span of time, as a service names a wait in a body: Discord's `retry_after` in
// seconds, Matrix's `retry_after_ms` in milliseconds. It is read as `units` reads a number of a unit
// in decimal, as it is written and not through a double, so `2500.5` milliseconds is 2.5005 seconds
// exactly, as the Rust crate reads it.

import { readDecimalDuration } from '@nightworksio/lunarlight-units';

/** What a number of time counts: `seconds`, as `1.5`, or `millis`, as `2500`. */
export type TimeUnit = 'seconds' | 'millis';

/**
 * The nanoseconds `number`, written as JSON writes a number, counts in `unit`, or nothing where it
 * is less than nothing or longer than the Rust crate's `Duration` holds. A part of a nanosecond
 * is taken as a whole one, so that a wait is never shorter than the number asks.
 *
 * @internal
 */
export function nanoseconds(number: string, unit: TimeUnit): bigint | undefined {
    return readDecimalDuration(number, unit === 'seconds' ? 's' : 'ms');
}
