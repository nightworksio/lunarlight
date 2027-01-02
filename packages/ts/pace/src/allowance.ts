// What a run may spend in a unit the caller names.

import { counted } from '@nightworksio/lunarlight-shared';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Said, Says, Sentence } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * The most a count holds exactly, 2^53 − 1: a sum past it is held there, as the Rust crate holds
 * one at the most its counts hold, so a count never wraps or rounds.
 */
const MOST = Number.MAX_SAFE_INTEGER;

/** `one` and `other` added, and held to {@link MOST}. */
function sum(one: number, other: number): number {
    return Math.min(one + other, MOST);
}

/**
 * What an {@link Allowance} counts, as a sentence names one of it and many.
 *
 * The unit is the caller's: a run that pays a service by the token, by the character of what it
 * sends or by the request counts in that, and a refusal names it, so whoever reads it knows which
 * limit was met.
 */
export class Currency {
    /** Requests sent. */
    static readonly REQUESTS: Currency = new Currency('request', 'requests');
    /** Bytes sent or read. */
    static readonly BYTES: Currency = new Currency('byte', 'bytes');
    /** The tokens a language model counts. */
    static readonly TOKENS: Currency = new Currency('token', 'tokens');
    /** Characters, counted as the lines package's `Measure` the caller chooses counts them. */
    static readonly CHARACTERS: Currency = new Currency('character', 'characters');

    /** Its name where there is one of it. */
    readonly one: string;
    /** Its name where there are none or several. */
    readonly many: string;

    /** A unit named `one` where there is one of it and `many` otherwise. */
    constructor(one: string, many: string) {
        this.one = one;
        this.many = many;
    }

    /** Its name beside `count`. */
    of(count: number): string {
        return count === 1 ? this.one : this.many;
    }
}

/**
 * What a run may spend in all, in a {@link Currency} the caller names, and what it has spent.
 *
 * A run that pays for what it asks reserves what a piece of work will cost before it starts it, at
 * an estimate, and settles the reservation to what the work came to once the service has counted
 * it. A piece of work that the allowance cannot pay for is refused before it starts, as an
 * {@link Overdrawn}, so a run stops at the number the caller chose rather than at the bill.
 *
 * What is reserved is held, so pieces of work that run at once cannot together reserve more than is
 * left. A reservation settled at more than it held is counted at what it came to, past the
 * allowance if need be: the work was done, and the next reservation is refused. One dropped without
 * being settled or released counts at its estimate, because the work it held for may have been
 * done and paid for all the same.
 *
 * Every amount is a count, a whole number from 0 to 2^53 − 1; a `RangeError` where one is not.
 */
export class Allowance {
    /** What it counts. */
    readonly unit: Currency;
    /** The most it pays for. */
    readonly most: number;
    #spent = 0;
    #held = 0;

    /** An allowance of `most` of `unit`, of which nothing is spent. */
    constructor(unit: Currency, most: number) {
        this.unit = unit;
        this.most = counted(most, 'an allowance');
    }

    /**
     * What it has spent: every reservation settled, at what it came to, every one dropped, at its
     * estimate, and all it was told was spent.
     */
    spent(): number {
        return this.#spent;
    }

    /** What the reservations that are out hold. */
    held(): number {
        return this.#held;
    }

    /** What is left to reserve: none once what is spent and held reaches the most. */
    left(): number {
        return Math.max(this.most - this.#spent - this.#held, 0);
    }

    /**
     * Holds `estimate` for a piece of work about to start, to be settled once it is done.
     *
     * @throws {Overdrawn} where less than `estimate` is left: nothing is held, and the work is not to
     *     start
     */
    reserve(estimate: number): Reserved {
        const asked = counted(estimate, 'an estimate');
        const left = this.left();
        if (asked > left) {
            throw new Overdrawn(this.unit, this.most, asked, left);
        }
        this.#held = sum(this.#held, asked);
        return new Reserved(asked, (spent) => {
            this.#held -= asked;
            this.#spent = sum(this.#spent, spent);
        });
    }

    /**
     * Spends `amount` at once, where that much is left: a reservation settled at what it held.
     *
     * @throws {Overdrawn} where less than `amount` is left: nothing is spent
     */
    spend(amount: number): void {
        this.reserve(amount).settle(amount);
    }

    /**
     * Counts `amount` as spent, whatever is left: what a piece of work that was not reserved for
     * came to, as an answer read whole. The next reservation is refused where it went past the most.
     */
    count(amount: number): void {
        this.#spent = sum(this.#spent, counted(amount, 'an amount'));
    }
}

/**
 * What an {@link Allowance} holds for a piece of work under way: settled with what the work came
 * to, released where it never started, or dropped, and counted at what it holds.
 *
 * The first of the three ends it, and each after is passed over. A JavaScript value is never told
 * that it is no longer held, so a reservation that is neither settled nor released is dropped, in a
 * `finally`, where the Rust crate's is dropped at the end of its scope.
 */
export class Reserved {
    /** What it holds. */
    readonly held: number;
    #close: ((spent: number) => void) | undefined;

    /** @internal */
    constructor(held: number, close: (spent: number) => void) {
        this.held = held;
        this.#close = close;
    }

    /** Counts what the work came to, `actual`, in place of what was held, more or less than it. */
    settle(actual: number): void {
        this.#end(counted(actual, 'what the work came to'));
    }

    /** Gives what it holds back: the work never started, and cost nothing. */
    release(): void {
        this.#end(0);
    }

    /** Counts what it holds: the work it held for may have been done and paid for all the same. */
    drop(): void {
        this.#end(this.held);
    }

    /** Ends it, counting `spent`, unless it has ended. */
    #end(spent: number): void {
        this.#close?.(spent);
        this.#close = undefined;
    }
}

/**
 * An {@link Allowance} that cannot pay for what it was asked: what it counts, the most it pays for,
 * what was asked and what was left. It says nothing of the work it refused, so it can be shown and
 * logged as it is.
 */
export class Overdrawn extends Error implements Explain, Says {
    override readonly name = 'Overdrawn';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language. */
    readonly kind = 'overdrawn';
    /** What the allowance counts. */
    readonly unit: Currency;
    /** The most the allowance pays for. */
    readonly most: number;
    /** What was asked of it. */
    readonly asked: number;
    /** What was left when it was asked. */
    readonly left: number;
    readonly #sentence: Sentence;

    /** @internal */
    constructor(unit: Currency, most: number, asked: number, left: number) {
        const message = messages.allowanceOverdrawn(
            most,
            unit.of(most),
            asked,
            unit.of(asked),
            left,
        );
        super(message.english);
        this.said = message.said;
        this.#sentence = message;
        this.unit = unit;
        this.most = most;
        this.asked = asked;
        this.left = left;
    }

    /**
     * The work was refused before it started, so nothing was spent on it. The allowance is a limit
     * the caller set, so what to do is to look at the run before raising it.
     */
    explain(code: Code): Problem {
        return Problem.saying(
            code,
            messages.explainedAllowanceWhat(this.#sentence),
            messages.explainedAllowanceMeans(),
            messages.explainedAllowanceTodo(),
        );
    }
}
