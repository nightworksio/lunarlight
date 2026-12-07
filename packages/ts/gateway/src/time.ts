// The instants a session is told and names, in milliseconds since 1970.

/** The last instant Rust's timestamps hold, late in the year 9999, where every later one ends. */
const LAST = 253_402_207_200_999;

/** The instant `wait` milliseconds after `now`, or the last there is where that is past it. */
export function later(now: number, wait: number): number {
    return Math.min(now + wait, LAST);
}

/** `now` in milliseconds since 1970: a `RangeError` where it is no time. */
export function millis(now: Date): number {
    const at = now.getTime();
    if (Number.isNaN(at)) {
        throw new RangeError('the time is not a valid date');
    }
    return at;
}

/** The instant `at` names, where it names one. */
export function instant(at: number | undefined): Date | undefined {
    return at === undefined ? undefined : new Date(at);
}
