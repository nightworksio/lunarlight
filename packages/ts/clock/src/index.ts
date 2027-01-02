/**
 * The clock a component reads the time from and the timer it waits through, as the Rust crates
 * `lunarlight-port` and `lunarlight-testkit` hand them, a clock and a timer that stand still for a
 * test, and the whole second an instant is in, as `lunarlight-clock` counts it. The crate's
 * `Timeout` has no twin: a host's `AbortSignal` does its work.
 *
 * A component that asks the host for the time cannot be tested at a chosen instant, so the time is
 * handed in.
 *
 * - {@link Clock}, the one method a component asks, `now()`.
 * - {@link systemClock}, the host's time.
 * - {@link StoppedClock}, which tells the time it was given until it is set or moved.
 * - {@link Timer}, what a component that waits is handed, apart from the clock as in Rust;
 *   {@link systemTimer}, the host's `setTimeout`; and {@link StoppedTimer}, which waits no real
 *   time and moves a stopped clock on by each wait instead.
 * - {@link wholeSecond}, the whole second an instant is in, rounded down on either side of 1970.
 *
 * The two that stand still are here, in the package itself, as there is no TypeScript testkit; the
 * Rust crate keeps its own, of the same names, in `lunarlight-testkit`.
 */

export { type Clock, StoppedClock, systemClock } from './clock.ts';
export { wholeSecond } from './second.ts';
export { StoppedTimer, type Timer, systemTimer } from './timer.ts';
