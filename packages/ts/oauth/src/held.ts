// A token held in memory until shortly before it ends.

import { LATEST_TIMESTAMP_MILLIS } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { inspectedAs, type Secret } from '@nightworksio/lunarlight-secret';

import type { Token } from './token.ts';

/** How long before its end a token is no longer sent, by default, in seconds. */
export const MARGIN = 300;

/**
 * The longest a token is held, by default, in seconds, whatever it says it lasts: an hour, as long
 * as most services let one last, so a lifetime a service wrote wrongly is not trusted for long.
 */
export const LONGEST = 3600;

/**
 * The access token the last request gave, and the instant it is let go at.
 *
 * A token is asked for once and sent until a margin before it ends, so a request that is slow to
 * arrive, or a clock that is a little behind the service's, never sends one that has ended. One
 * that lasts no longer than the margin, or whose end was not said, is sent once and not held. The
 * time is read through a `Clock`, so a test moves it as it likes. It is held in memory alone.
 */
export class Held {
    readonly #margin: number;
    readonly #longest: number;
    #token: Secret | undefined;
    #until = 0;

    /**
     * Nothing held, letting a token go `margin` seconds before its end, and holding it for at most
     * `longest` seconds from when it is kept.
     */
    constructor({
        margin = MARGIN,
        longest = LONGEST,
    }: { readonly margin?: number; readonly longest?: number } = {}) {
        if (!(margin >= 0 && longest >= 0)) {
            throw new RangeError('a margin and a longest time are not negative');
        }
        this.#margin = margin;
        this.#longest = longest;
    }

    /**
     * The access token it holds at the clock's now, where it holds one still to be sent: as
     * {@link Held.currentAt} answers at that instant.
     */
    current(clock: Clock): Secret | undefined {
        return this.currentAt(clock.now());
    }

    /**
     * The access token it holds at `now`, where it holds one still to be sent then: for a caller that
     * read the time itself, and has no `Clock` to hand over. A token is sent until the instant it is
     * let go at, and not at that instant; an invalid date is no instant, at which none is sent.
     */
    currentAt(now: Date): Secret | undefined {
        return now.getTime() < this.#until ? this.#token : undefined;
    }

    /**
     * It, holding `token`'s access token from the clock's now until its margin before its end; or
     * holding nothing, where it lasts no longer than the margin or did not say. Whether it is held.
     */
    keep(token: Token, clock: Clock): boolean {
        const left =
            token.expiresIn === undefined
                ? 0
                : Math.min(token.expiresIn, this.#longest) - this.#margin;
        const now = clock.now().getTime();
        const held = left > 0 && now + left * 1000 <= LATEST_TIMESTAMP_MILLIS;
        this.#token = held ? token.accessToken : undefined;
        this.#until = held ? now + left * 1000 : 0;
        return held;
    }

    /**
     * It, holding `token` until `until`, the instant it is let go at: for a token the caller read
     * itself, whose margin and longest time it worked out. Neither this one's margin nor its longest
     * time is taken off, so a token is held exactly as long as the caller says, and one whose
     * instant has passed is held for no instant at all.
     */
    keepUntil(token: Secret, until: Date): void {
        this.#token = token;
        this.#until = until.getTime();
    }

    /** It, holding nothing: for a token the service refused before its end, which is asked for again. */
    forget(): void {
        this.#token = undefined;
        this.#until = 0;
    }

    /** Its margin, its longest time and the token it holds, redacted: its JSON, and what Node's inspector prints. */
    toJSON(): object {
        return { margin: this.#margin, longest: this.#longest, token: this.#token ?? null };
    }
}

inspectedAs(Held, 'Held', (one) => one.toJSON());
