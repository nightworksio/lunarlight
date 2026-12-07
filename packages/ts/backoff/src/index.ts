/**
 * How long to wait before trying again, and how a wait is spread at random, as the Rust crate
 * `lunarlight-backoff` works them out.
 *
 * A client that failed tries again, and each that tries again at once makes the failure worse: a
 * service that is struggling is asked as often as it can answer, and clients that failed together
 * all ask again together. Waiting longer each time, and moving each wait by a random share, answers
 * both. Every wait is worked out in whole milliseconds from a draw of 16 bits, so the same draw gives
 * the same wait in every language, as the shared vectors of `vectors/backoff/` hold.
 *
 * - {@link Backoff}, a wait that doubles from a first to a longest, spread, where it is jittered,
 *   between half of it and all of it.
 * - {@link Jitter}, a wait moved by a share of it either way.
 * - {@link draw}, two random bytes read as a big-endian number, the draw every spread is worked
 *   out from, and {@link share}, the part of a wait a draw is.
 */

export { Backoff, Jitter, MOST_FAILURES, MOST_WAIT, type Random, draw, share } from './backoff.ts';
