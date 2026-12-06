// Saying how hard something was tried before it was reported.
//
// A service that is still starting, a connection reset while its host restarts, a name that
// resolved a moment late: these fail once and work on the next breath, so whoever asks tries again
// before it says anything, and reports only what survives. What survived is then worth more than a
// failure nobody tried again: "it did not answer" and "it did not answer three times" are different
// claims, and the second is the one worth acting on.
//
// How often to try and how long to wait is not decided here. Whoever tried knows how many attempts
// it made, and hands that over as a number.

/**
 * How a failure reads that was still there after `attempts` in all, the first among them, so every
 * surface says it the same way.
 *
 * Nothing where it was tried once: claiming persistence for something nobody tried again is an
 * overstatement in the other direction.
 */
export function stillFailing(attempts: number): string | undefined {
    return attempts >= 2 ? `still failing after ${attempts} attempts` : undefined;
}

/**
 * The plural suffix for a count: nothing for one, an `s` for anything else, zero included, as
 * English has it. Here once, because a reader of "1 others" stops trusting the rest of the line.
 */
export function s(count: number): string {
    return count === 1 ? '' : 's';
}
