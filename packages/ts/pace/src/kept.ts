// The port a breaker is kept through, and one that keeps it in memory.

import { Breaker } from '@nightworksio/lunarlight-backoff';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import { type Said, type Says, messageOf } from '@nightworksio/lunarlight-said';
import { withheldText } from '@nightworksio/lunarlight-secret';

import * as messages from './messages.ts';

/**
 * Why a store could not read or write a breaker. It holds the store's own words with every
 * credential in them withheld, so neither it nor a refusal that carries it can print one: a store's
 * error can quote what it connects with, such as a database address with its password.
 */
export class KeptError extends Error implements Explain, Says {
    override readonly name = 'KeptError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language, and the same as the {@link Tripped} that carries it. */
    readonly kind = 'unkept';

    /** A store that failed for `reason`, what reads as a credential withheld before anything keeps it. */
    constructor(reason: string) {
        const message = messages.breakerStore(withheldText(reason));
        super(message.english);
        this.said = message.said;
    }

    /**
     * The store a breaker is kept in did not answer, so whether the service may be asked is not
     * known; the store's own words are withheld as they were made.
     */
    explain(code: Code): Problem {
        return Problem.saying(
            code,
            messages.explainedStoreWhat(),
            messages.explainedStoreMeans(),
            messages.explainedStoreTodo(),
        ).withDetail(messageOf(this));
    }
}

/**
 * Where a {@link Breaker} is kept.
 *
 * It is a port because only the application knows what its processes share: isolates and workers
 * that share no memory keep one breaker in a store they all reach, as the JSON its `toJSON()`
 * writes. {@link Held} keeps one in memory, for a breaker of one process.
 *
 * A breaker is changed by reading it and writing it back only where the store still holds what was
 * read, as a key-value store's conditional write does. With a read and then a plain write, two
 * processes that both read a half-open breaker would both let a trial through.
 *
 * A store that fails rejects with a {@link KeptError}, which withholds what reads as a credential;
 * whatever else it rejects with is taken as one, its message the store's words.
 */
export interface Kept {
    /** The breaker as it is kept: a closed one where none is. */
    read(): Promise<Breaker>;
    /**
     * Writes `now` where the store still holds `read`, and answers whether it did. A breaker that
     * was never written holds a closed one.
     */
    swap(read: Breaker, now: Breaker): Promise<boolean>;
}

/** Whether `one` and `other` are the same breaker, as a store compares what it holds. */
export function same(one: Breaker, other: Breaker): boolean {
    return JSON.stringify(one) === JSON.stringify(other);
}

/**
 * A breaker kept in memory, for a breaker of one process: its requests share it, and another
 * process keeps one of its own.
 */
export class Held implements Kept {
    #breaker: Breaker;

    /** A breaker kept in memory, starting as `breaker`, a closed one where it is left out. */
    constructor(breaker: Breaker = Breaker.CLOSED) {
        this.#breaker = breaker;
    }

    /** The breaker as it is. */
    breaker(): Breaker {
        return this.#breaker;
    }

    read(): Promise<Breaker> {
        return Promise.resolve(this.#breaker);
    }

    swap(read: Breaker, now: Breaker): Promise<boolean> {
        const still = same(this.#breaker, read);
        if (still) {
            this.#breaker = now;
        }
        return Promise.resolve(still);
    }
}
