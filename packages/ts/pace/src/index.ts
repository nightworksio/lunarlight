/**
 * How fast and how many requests go out, and which are sent again, as the Rust crate
 * `lunarlight-pace` says it.
 *
 * A run that probes a service sends as fast as its loop turns, and a loop that goes wrong sends
 * without end. {@link Pace} holds the requests of a run to a `Rate`, and refuses them once its
 * {@link Budget} is spent. {@link AtOnce} holds them to so many under way at once, {@link Retrying}
 * sends one again where it failed in a way that may pass, and {@link Breaking} stops asking a
 * service that keeps failing. Each wraps a sender, the http package's `Send`, and its `send` is one
 * itself, so they stack: `new Retrying(new Breaking(new AtOnce(new Pace(send, …).send, most).send,
 * clock, kept, trip).send, clock, timer)`. Each sending is then let through or refused by the
 * breaker, takes a place, waits its turn and counts against the budget; a request waiting to be sent
 * again holds no place, and one the breaker refuses takes none and spends nothing.
 *
 * - {@link Allowance}, what a run may spend in a {@link Currency} the caller names, tokens,
 *   characters, requests or bytes, reserved at an estimate before a piece of work starts and
 *   settled to what it came to, with {@link Overdrawn} for a piece of work it cannot pay for. A
 *   text is counted in the `Measure` its limit counts in, which the lines package's `measured`
 *   counts.
 * - {@link Retry}, how many attempts in all and after how long a request is sent again, {@link Hint},
 *   where a service names in its answer's body how long to wait or that it refused for its rate
 *   limit, and `Jitter`, how far a wait the sender chose is moved at random. A {@link Decision} is
 *   what {@link Retrying} asks, a `Retry` unless the caller gives a rule of its own, which answers a
 *   {@link Wait} the answer named or the sender chose.
 * - `Breaker` and `Trip`, the backoff package's circuit breaker, which {@link Breaking} keeps
 *   through a {@link Kept}: in memory with {@link Held}, or in whatever store the caller's processes
 *   share. {@link outcome} says what an answer is to it, and {@link Tripped} why it refused a request.
 * - {@link Gate}, what {@link AtOnce} holds: so many through at once, the rest waiting their turn in
 *   the order they came, for work other than a request.
 * - {@link Failure}, why a piece of work was not done and whether trying again may do it, of a
 *   reason or, by `Failure.answered`, of the answer to a request as a `Retry` would decide it.
 * - {@link Tries}, how often a piece of work is tried, how long it waits between two tries and the
 *   longest wait a failure may name. `Tries.decide` says how long the work waits before its next
 *   try, or throws the {@link GivenUp} that says why there is none: what a queue's message and a
 *   workflow's step are tried again by.
 *
 * A {@link Spent}, an {@link Overdrawn}, a {@link Tripped}, a {@link KeptError} and a
 * {@link Failure} each explain themselves as the problem package's `Problem`. Every wait is in
 * milliseconds.
 */

export { Allowance, Currency, Overdrawn, Reserved } from './allowance.ts';
export { AtOnce } from './at-once.ts';
export { Breaking, Tripped, type TrippedKind, outcome } from './breaking.ts';
export { Budget, Spent, type SpentKind } from './budget.ts';
export { Failure, type FailureKind, GivenUp, type GivenUpKind } from './failure.ts';
export { Gate, Inside } from './gate.ts';
export { Hint } from './hint.ts';
export { Held, type Kept, KeptError } from './kept.ts';
export { Pace } from './pace.ts';
export {
    type Answer,
    type Decision,
    type Heard,
    Retry,
    type Settings,
    type Wait,
} from './retry.ts';
export { MOST_SENDINGS, Retrying } from './retrying.ts';
export { Tries } from './tries.ts';
// The rate a pace keeps, the jitter a retry moves its waits by, and the breaker a breaking sender
// keeps, as a caller names them from the package it configures: they are the backoff package's,
// where a store's bucket of requests coming in is kept by the same rate.
export {
    type Admission,
    type AdmissionKind,
    Backoff,
    Breaker,
    Jitter,
    type Outcome,
    Rate,
    Target,
    Trip,
} from '@nightworksio/lunarlight-backoff';
// How a text is counted, as a limit counts it, for a run whose allowance is in characters.
export { MEASURES, type Measure, fits, measured } from '@nightworksio/lunarlight-lines';
