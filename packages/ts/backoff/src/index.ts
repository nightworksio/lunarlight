/**
 * How long to wait before trying again, how a wait is spread at random, and when to stop asking a
 * service that keeps failing, as the Rust crate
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
 * - {@link share}, the part of a wait a draw is. The draw is the caller's: two random bytes read
 *   as a big-endian number, so the rule needs no source of its own.
 * - {@link Breaker}, a circuit breaker: a plain value a store can hold, which opens after a
 *   {@link Trip}'s failures in a row, pauses for its `Backoff`'s waits, and lets one request at a
 *   time through as a trial once a pause is over, each answered with its {@link Outcome}. A failure
 *   about the {@link Target} counted last is not counted again, and a refusal for a rate limit
 *   opens it at once. It reads no clock, and is kept as the same JSON as in Rust.
 * - {@link Bucket}, a token bucket of a {@link Rate}: a plain value a store can hold, which lets a
 *   burst of requests through at once and one more each interval, and says of a request it refuses
 *   how long until it would go, as {@link Taken}. It is kept as one instant, when it is full again,
 *   the same JSON as in Rust, so processes that share no memory share one bucket through a store.
 */

export { Backoff, Jitter, MOST_FAILURES, MOST_WAIT, share } from './backoff.ts';
export {
    type Admission,
    type AdmissionKind,
    Breaker,
    type Kept,
    MOST_INSTANT,
    type Outcome,
    Target,
    Trip,
    UnreadableBreaker,
} from './breaker.ts';
export { Bucket, type KeptBucket, Rate, type Taken, UnreadableBucket } from './bucket.ts';
