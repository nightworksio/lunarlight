/**
 * The clock a component reads the time from, as in the Rust crate `lunarlight-clock`, and one that
 * stands still for a test.
 *
 * A component that asks the host for the time cannot be tested at a chosen instant, so the time is
 * handed in.
 *
 * - {@link Clock}, the one method a component asks, `now()`.
 * - {@link systemClock}, the host's time.
 * - {@link StoppedClock}, which tells the time it was given until it is set or moved.
 */

export { type Clock, StoppedClock, systemClock } from './clock.ts';
