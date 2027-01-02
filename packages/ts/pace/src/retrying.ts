// A sender that sends a request again where it failed in a way that may pass.

import { Jitter } from '@nightworksio/lunarlight-backoff';
import { type Random, draw } from '@nightworksio/lunarlight-shared';
import type { Clock, Timer } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Sending,
    repeats,
} from '@nightworksio/lunarlight-http';

import type { Hint } from './hint.ts';
import { type Decision, Retry, type Wait } from './retry.ts';
import { answerOf, waited } from './sent.ts';

/**
 * The most times a {@link Retrying} sends one request, the first included, whatever its decision
 * answers: the last answer is then the answer. A {@link Retry} keeps its own count, far below it; a
 * rule of the caller's own need not, and one that never answers that a request is not sent again,
 * under no deadline, would send it without end.
 */
export const MOST_SENDINGS = 100;

/** A share to move waits by, and the source that draws each move. */
interface Jittering {
    readonly jitter: Jitter;
    readonly random: Random;
}

/** What a sender is made of, which each of its changes copies. */
interface Parts<C extends Clock | undefined> {
    readonly send: Send;
    readonly clock: C;
    readonly timer: Timer | undefined;
    readonly decision: Decision;
    readonly hints: readonly Hint[];
    /** Whether a wait of so many milliseconds from now ends before the deadline, where there is one. */
    readonly inTime: (wait: number) => boolean;
    readonly jitter: Jittering | undefined;
}

/**
 * Any sender, sending a request again where it failed in a way that may pass, as a {@link Retry},
 * or a {@link Decision} of the caller's own, says. Its {@link Retrying.send} is a sender itself.
 *
 * Only a request that repeats is sent again: a `GET` or a `HEAD`, or one the caller said is
 * `repeatable`. Any other is sent once, because sending it twice may do twice what it asks. One made
 * with {@link Retrying.once} sends every request once, and needs no timer to.
 *
 * A wait is waited through a `Timer`, and a deadline, where one is set with {@link Retrying.until}, or
 * read again before each wait from a source the caller shares with {@link Retrying.untilRead}, is read
 * on a `Clock`: no wait is taken that would end at or past it, and the answer the request had is the
 * answer, so the run is told why the request failed rather than that it ran out of time. One made
 * with {@link Retrying.withoutClock} holds no clock, for a host that sets no deadline: its type has
 * no `until` and no `untilRead`, so a deadline it could not read is refused where the code is
 * compiled, not passed over while it runs.
 *
 * The deadline bounds the waits, not the sending. A request is sent for as long as the sender takes
 * to answer it, so a run ends past its deadline by up to as long as one request takes. The sender's
 * own timeout is what bounds that.
 *
 * A wait it chose itself, where the answer named none, is moved at random where it is
 * {@link Retrying.jittered}, so that clients that failed together do not all ask again together.
 * Where nothing answered the last time, the `HttpError` says how many times the request was sent,
 * through its `attempts`: one that did not answer once may have been busy, and one that did not
 * answer three times is down. A request whose signal is aborted, before it is sent or while it
 * waits to be sent again, throws the signal's reason, and is not sent again.
 *
 * Put it outside a {@link Pace}, an {@link AtOnce} and a {@link Breaking}: then each sending waits its
 * turn, takes a place, is let through or refused by the breaker and counts against the budget, as
 * every request on the wire does, and a request waiting to be sent again holds no place. A request
 * the budget or the breaker refuses is not sent again.
 */
export class Retrying<C extends Clock | undefined = Clock> {
    #parts: Parts<C>;

    /**
     * `send`, sending again as `decision` says, a {@link Retry.STANDARD} where it is left out, reading
     * the time from `clock` and waiting through `timer`. Where there is no timer, as a host may give
     * none, it sends each request once, as {@link Retrying.once} does.
     */
    constructor(
        send: Send,
        clock: C,
        timer: Timer | undefined,
        decision: Decision = Retry.STANDARD,
    ) {
        this.#parts = {
            send,
            clock,
            timer,
            decision,
            hints: [],
            inTime: () => true,
            jitter: undefined,
        };
    }

    /**
     * `send`, sending again as `decision` says and waiting through `timer`, with no clock: for a host
     * that sets no deadline. It takes every wait its decision answers, and a deadline cannot be set
     * on it.
     */
    static withoutClock(
        send: Send,
        timer: Timer,
        decision: Decision = Retry.STANDARD,
    ): Retrying<undefined> {
        return new Retrying(send, undefined, timer, decision);
    }

    /**
     * `send`, sending each request once, with nothing to wait with: it needs neither a clock nor a
     * timer. It is what a caller makes where its host gives it no timer, of the type it makes where
     * the host gives one, so that the two are told apart where the host is read and nowhere else. It
     * takes no wait, so it reads no hint, deadline or draw it is given.
     */
    static once(send: Send): Retrying<undefined> {
        return new Retrying(send, undefined, undefined, Retry.NEVER);
    }

    /** The same, reading a wait an answer's body names where `hint` says, after any hints it already reads. */
    hinted(hint: Hint): Retrying<C> {
        return this.#with({ hints: [...this.#parts.hints, hint] });
    }

    /**
     * The same, moving each wait it chose itself as `jitter` says, by a draw of two bytes from
     * `random` for each. The moved wait is still never longer than the longest its decision names,
     * and is held to the deadline as any wait is. A draw the source cannot make leaves the wait as
     * it was: a request is not given up for want of randomness.
     */
    jittered(jitter: Jitter, random: Random): Retrying<C> {
        return this.#with({ jitter: { jitter, random } });
    }

    /** The same, taking no wait that ends at or past `deadline`, in place of any deadline it had. */
    until<K extends Clock>(this: Retrying<K>, deadline: Date): Retrying<K> {
        const { clock } = this.#parts;
        return this.#with({ inTime: (wait) => clock.now().getTime() + wait < deadline.getTime() });
    }

    /**
     * The same, taking no wait that ends at or past the moment `deadline` answers, asked again before
     * each wait, in place of any deadline it had. Where it answers nothing, the wait is not bounded.
     *
     * A sender that runs under way share, each with a deadline of its own, is bounded by the earliest
     * of them: the runs keep their deadlines where `deadline` reads them, and it answers the
     * earliest, or nothing where no run under way must end.
     */
    untilRead<K extends Clock>(this: Retrying<K>, deadline: () => Date | undefined): Retrying<K> {
        const { clock } = this.#parts;
        return this.#with({
            inTime: (wait) => {
                const end = deadline();
                return end === undefined || clock.now().getTime() + wait < end.getTime();
            },
        });
    }

    /**
     * What `request` came to, sent with `sending`, again where it repeats as the decision says.
     *
     * @throws {HttpError} where the last sending went unanswered, with how many times it was sent;
     *     the reason of the signal `sending` carries where it is aborted before a sending; and
     *     whatever else the sender throws, as it came
     */
    readonly send: (request: HttpRequest, sending?: Sending) => Promise<HttpResponse> = async (
        request: HttpRequest,
        sending?: Sending,
    ): Promise<HttpResponse> => {
        const { send, timer, decision, hints, inTime } = this.#parts;
        const signal = sending?.signal;
        signal?.throwIfAborted();
        if (timer === undefined || !repeats(request)) {
            return send(request, sending);
        }
        for (let sent = 0; ; sent++) {
            const answer = await answerOf(send, request, sending);
            const decided = decision.decide(sent, answer, hints);
            // The sending numbered `sent` is the last where it is the most.
            const last = sent + 1 >= MOST_SENDINGS;
            const wait = decided === undefined || last ? undefined : this.#moved(decided);
            if (wait === undefined || !inTime(wait)) {
                if (answer instanceof HttpError) {
                    throw sent === 0 ? answer : answer.after(sent + 1);
                }
                return answer;
            }
            await waited(timer, wait, signal);
        }
    };

    /** How long `wait` is waited: moved where it is jittered and the sender chose it, and then held to its longest. */
    #moved(wait: Wait): number {
        if (wait.kind === 'named') {
            return wait.after;
        }
        const jittering = this.#parts.jitter;
        const moved = jittering === undefined ? wait.after : spread(jittering, wait.after);
        return Math.min(moved, wait.longest);
    }

    /** The same, with `changes`. */
    #with(changes: Partial<Parts<C>>): Retrying<C> {
        const made = new Retrying(this.#parts.send, this.#parts.clock, this.#parts.timer);
        made.#parts = { ...this.#parts, ...changes };
        return made;
    }
}

/** `wait` moved as `jittering` says, by a draw from its source, or as it was where none can be drawn. */
function spread({ jitter, random }: Jittering, wait: number): number {
    const drawn = draw(random);
    return drawn === undefined ? wait : jitter.spread(wait, drawn);
}
