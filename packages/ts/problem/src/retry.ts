/**
 * How often to try before saying anything, and how long to wait in between.
 *
 * A service that is still starting, or a connection reset while its host restarts, fails once and
 * works on the next breath. Reporting that teaches a reader that the tool cries wolf, so a failure
 * that might be a blip is tried again, and only what survives is reported, with how often it was
 * tried. Nothing here waits: the caller does, with whatever timer it has.
 */
export interface Retry {
    /** How many times to try in total, the first included. */
    readonly attempts: number;
    /**
     * How long the first retry waits, in milliseconds. Each one after it waits that much longer
     * than the one before: linear, and derived from the attempt, so the waits and the attempts
     * cannot drift apart.
     */
    readonly wait: number;
}

/**
 * Three attempts inside a second, then the truth: one is no evidence, two could be coincidence,
 * and by the third the answer is the same answer.
 */
export const STANDARD: Retry = Object.freeze({ attempts: 3, wait: 200 });

/**
 * How long to wait before trying again, where `attempt` is how many have been made. Nothing once
 * the attempts are spent, when the failure is the answer, and nothing before the first.
 */
export function again({ attempts, wait }: Retry, attempt: number): number | undefined {
    return attempt >= 1 && attempt < attempts ? wait * attempt : undefined;
}

/**
 * How a failure that survived `attempts` reads, so every surface says it the same way. Nothing
 * where it gave up before the attempts were spent, or was only ever tried once: claiming
 * persistence for something nobody tried again overstates it.
 */
export function said(retry: Retry, attempts: number): string | undefined {
    return attempts >= Math.max(retry.attempts, 2)
        ? `still failing after ${attempts} attempts`
        : undefined;
}

/**
 * The plural suffix for a count: nothing for one, an `s` for anything else, zero included, as
 * English has it. Here once, because a reader of "1 others" stops trusting the rest of the line.
 */
export function s(count: number): string {
    return count === 1 ? '' : 's';
}
