/** How long a session is kept unused unless the caller says, in seconds: two hours. */
export declare const IDLE = 7200;
/** How long a session is kept from its sign-in, however much it is used, in seconds: a day. */
export declare const ABSOLUTE = 86400;
/**
 * How often, at most, a session's last use is written, in seconds: every request that writes it is
 * a write to the store, and a minute's error is nothing to an idle time of hours. A session kept
 * idle for less is written at half its idle time.
 */
export declare const TOUCH = 60;
/** Where a session stands when a request carries it. */
export type Standing = 'live' | 'touch' | 'idle' | 'expired';
/** Whether a session that stands so holds, written again or not. */
export declare function holds(standing: Standing): boolean;
/**
 * How long a session is kept unused, and how long from its sign-in, each in whole seconds, as a
 * session's times are kept. A session is ended once it is older than its absolute lifetime, and
 * before that once it is left unused for its idle time: both are asked of every request that
 * carries it, by {@link Limits.standing}.
 */
export declare class Limits {
    #private;
    private constructor();
    /** Sessions kept {@link IDLE} unused and {@link ABSOLUTE} at most. */
    static of(): Limits;
    /** The same, a session kept `idle` seconds unused. */
    idle(idle: number): Limits;
    /** The same, a session kept `absolute` seconds at most from its sign-in. */
    absolute(absolute: number): Limits;
    /** How long a session is kept unused, in seconds. */
    mostIdle(): number;
    /** How long a session is kept from its sign-in, in seconds. */
    mostAbsolute(): number;
    /**
     * Where a session signed in to at `created` and last written as used at `seen` stands at `now`,
     * each in whole seconds since the Unix epoch: `expired` from its sign-in and its absolute
     * lifetime on, which is asked first, so a session used all along still ends; `idle` from its
     * last use and its idle time on; and live otherwise, `touch` where its last use was written
     * {@link TOUCH} ago or more, or half its idle time where that is less, and is written again now.
     */
    standing(created: number, seen: number, now: number): Standing;
    /**
     * How long a session signed in to at `created` is kept from `now`, each in whole seconds, at
     * most: what its cookie's `Max-Age` says, none where it has expired. An answer past
     * `Number.MAX_SAFE_INTEGER` is the number nearest the exact one, as JSON reads the crate's.
     */
    left(created: number, now: number): number;
}
