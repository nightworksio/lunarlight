// A wait that doubles each time, spread between half of it and all of it, and a wait moved by a
// share of it either way, each worked out in whole milliseconds as the Rust crate does.

/**
 * The longest wait, in milliseconds: 2^53 − 1, some 285,000 years, the most a number holds
 * exactly, so that every language works a wait out alike.
 */
export const MOST_WAIT: number = Number.MAX_SAFE_INTEGER;

/** The most failures in a row a wait is asked for: what 32 bits hold, as in Rust. */
export const MOST_FAILURES = 0xffff_ffff;

/** The most a draw is: two bytes, read as a number. */
const MOST_DRAW = 0xffff;

/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;

/** The host's source of random bytes. */
const HOST: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};

/**
 * Two random bytes from `random`, the host's own where none is given, read as a big-endian number
 * from 0 to 65,535; or nothing where it has none to give: a draw only spreads a wait, so a caller
 * that cannot draw waits all of it rather than stopping.
 */
export function draw(random: Random = HOST): number | undefined {
    const bytes = new Uint8Array(2);
    try {
        random(bytes);
    } catch {
        return undefined;
    }
    return ((bytes[0] ?? 0) << 8) | (bytes[1] ?? 0);
}

/**
 * The share of `whole` milliseconds that `drawn` is of 65,536, rounded down: from nothing for a
 * draw of 0 to just short of all of it for one of 65,535.
 */
export function share(whole: number, drawn: number): number {
    checked(whole, 'the whole');
    checkedDraw(drawn);
    // `whole × drawn` passes what a number holds exactly for a long wait, so it is worked out in
    // two parts that do not: the multiples of 65,536, and what is left of them.
    return Math.floor(whole / 65_536) * drawn + Math.floor(((whole % 65_536) * drawn) / 65_536);
}

/**
 * How long to wait before trying again: {@link Backoff.first} after the first failure, doubled
 * after each failure in a row, up to {@link Backoff.longest}, in milliseconds.
 *
 * A success starts the waits from the first again, so a client that was served for an hour and
 * failed waits as little as one that never failed. One that keeps failing asks less and less often.
 *
 * With {@link Backoff.jitter}, each wait falls between half of it and all of it, so clients that
 * failed together do not all try again at once. Where it falls is worked out in whole milliseconds
 * from a draw of 16 bits, so every language waits alike for the same draw:
 *
 * ```text
 * wait  = first × 2^failures, held to longest, in whole milliseconds
 * half  = wait ÷ 2, rounded down
 * moved = half + half × draw ÷ 65,536, rounded down
 * ```
 *
 * Where no draw can be made, the wait is not moved.
 */
export class Backoff {
    /**
     * A second at first, a minute at most, jittered: a client that lost its connection is back
     * within a second, and a service that is down is asked once a minute by each client, spread
     * across the minute.
     */
    static readonly STANDARD: Backoff = new Backoff(1000, 60_000, true);

    /** The wait after the first failure, in milliseconds. */
    readonly first: number;
    /** The longest wait, in milliseconds. One shorter than the first is taken as the first. */
    readonly longest: number;
    /** Whether each wait falls between half of it and all of it. */
    readonly jitter: boolean;

    /** A `RangeError` where `first` or `longest` is not a whole number from 0 to {@link MOST_WAIT}. */
    constructor(first: number, longest: number, jitter: boolean) {
        this.first = checked(first, 'the first wait');
        this.longest = checked(longest, 'the longest wait');
        this.jitter = jitter;
    }

    /**
     * The wait, in milliseconds, after `failures` failures in a row, less one: 0 for the first,
     * moved by `drawn` as the rule above works it out.
     */
    wait(failures: number, drawn?: number): number {
        if (!Number.isInteger(failures) || failures < 0 || failures > MOST_FAILURES) {
            throw new RangeError(
                `the failures in a row are a count from 0 to 4294967295, not ${failures}`,
            );
        }
        if (drawn !== undefined) {
            checkedDraw(drawn);
        }
        const longest = Math.max(this.longest, this.first);
        // Two to the power of 32 or more does not fit the 32 bits Rust counts it in, and is longer
        // than any longest wait in any case.
        let wait = longest;
        if (failures < 32) {
            const times = 2 ** failures;
            if (this.first <= Math.floor(MOST_WAIT / times)) {
                wait = Math.min(this.first * times, longest);
            }
        }
        if (!this.jitter || drawn === undefined) {
            return wait;
        }
        const half = Math.floor(wait / 2);
        return half + share(half, drawn);
    }
}

/**
 * How far, as a share of it, a wait is moved at random, shorter or longer: a tenth moves a wait of
 * a second to anywhere from 900 to 1,100 milliseconds.
 *
 * Many clients that failed at the same moment, because the service they share went down, would
 * otherwise all ask again at the same moment, and again after the same doubled wait, each time all
 * at once. Moved apart at random, they reach the service spread out as it comes back.
 *
 * It is for a wait the client chose. One the service named, in `Retry-After` or anywhere else, is
 * best waited as it is: shorter would ask before the service said to, and the service has already
 * spread its clients as it chose.
 *
 * The move is worked out in whole milliseconds from a draw of 16 bits, so every language moves a
 * wait alike for the same draw:
 *
 * ```text
 * spread = wait × percent ÷ 100, rounded down
 * moved  = wait − spread + (2 × spread × draw) ÷ 65,536, rounded down
 * ```
 *
 * The moved wait is at least `wait − spread` and less than `wait + spread`, and on average `wait`.
 */
export class Jitter {
    /**
     * A tenth of the wait either way: enough to spread clients that failed together, and too
     * little to change how long a run waits in all.
     */
    static readonly TENTH: Jitter = new Jitter(10);

    readonly #percent: number;

    private constructor(percent: number) {
        this.#percent = percent;
    }

    /**
     * `percent` of the wait either way, where that is a whole number from none to all of it: a
     * wait is never moved to below nothing. Nothing otherwise.
     */
    static percent(percent: number): Jitter | undefined {
        return Number.isInteger(percent) && percent >= 0 && percent <= 100
            ? new Jitter(percent)
            : undefined;
    }

    /** The share of the wait it moves it by, in percent. */
    get(): number {
        return this.#percent;
    }

    /** `wait` milliseconds, moved as `drawn` says, and held to {@link MOST_WAIT}. */
    spread(wait: number, drawn: number): number {
        checked(wait, 'the wait');
        checkedDraw(drawn);
        // Each product is worked out in parts a number holds exactly: the hundreds and what is
        // left of them, and the multiples of 32,768 and what is left of those.
        const spread =
            Math.floor(wait / 100) * this.#percent +
            Math.floor(((wait % 100) * this.#percent) / 100);
        const within =
            Math.floor(spread / 32_768) * drawn + Math.floor(((spread % 32_768) * drawn) / 32_768);
        return Math.min(wait - spread + within, MOST_WAIT);
    }
}

/** `wait`, where it is a whole number of milliseconds from 0 to {@link MOST_WAIT}. */
function checked(wait: number, what: string): number {
    if (!Number.isSafeInteger(wait) || wait < 0) {
        throw new RangeError(
            `${what} is a count of milliseconds from 0 to 9007199254740991, not ${wait}`,
        );
    }
    return wait;
}

/** `drawn`, where it is a whole number from 0 to 65,535. */
function checkedDraw(drawn: number): void {
    if (!Number.isInteger(drawn) || drawn < 0 || drawn > MOST_DRAW) {
        throw new RangeError(`a draw is a number from 0 to 65535, not ${drawn}`);
    }
}
