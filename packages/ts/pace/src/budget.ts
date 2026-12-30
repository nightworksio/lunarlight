// How many requests a run may send, and how much it may read.

import { counted } from '@nightworksio/lunarlight-shared';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Said, Says, Sentence } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * What a run may spend in all. Past either limit a request is refused and not sent.
 *
 * A run that goes wrong in a loop sends until something stops it. A budget stops it at a number the
 * caller chose, before a service that counts calls, or bills for them, does. It is made as the Rust
 * crate's is, from {@link Budget.UNLIMITED} and a limit set at a time:
 * `Budget.UNLIMITED.requests(200).bytes(16 << 20)`.
 */
export class Budget {
    /** No limit on either, for a {@link Pace} that only paces. */
    static readonly UNLIMITED: Budget = new Budget(undefined, undefined);

    readonly #requests: number | undefined;
    readonly #bytes: number | undefined;

    private constructor(requests: number | undefined, bytes: number | undefined) {
        this.#requests = requests;
        this.#bytes = bytes;
    }

    /**
     * The same budget, with at most `most` requests let through.
     *
     * @throws {RangeError} where `most` is not a whole number, or is negative
     */
    requests(most: number): Budget {
        return new Budget(counted(most, 'a budget of requests'), this.#bytes);
    }

    /**
     * The same budget, with at most `most` bytes of the answers' bodies read.
     *
     * @throws {RangeError} where `most` is not a whole number, or is negative
     */
    bytes(most: number): Budget {
        return new Budget(this.#requests, counted(most, 'a budget of bytes'));
    }

    /**
     * How many requests may be let through, and nothing where there is no limit. A request counts
     * once it is let through, whether or not anything answers it: one that went out and timed out
     * may still have been acted on.
     */
    mostRequests(): number | undefined {
        return this.#requests;
    }

    /**
     * How many bytes of the answers' bodies may be read, and nothing where there is no limit. They
     * are counted as each answer comes, so the answer that crosses the line is kept whole, and the
     * next request is refused.
     */
    mostBytes(): number | undefined {
        return this.#bytes;
    }

    /**
     * The limit that is reached, by a run that has let `sent` requests through and read `read`
     * bytes. The count of requests is told first, because it is the one a caller set out to keep.
     *
     * @internal
     */
    spent(sent: number, read: number): Spent | undefined {
        if (this.#requests !== undefined && sent >= this.#requests) {
            return new Spent('requests', this.#requests);
        }
        if (this.#bytes !== undefined && read >= this.#bytes) {
            return new Spent('bytes', this.#bytes);
        }
        return undefined;
    }
}

/** Which limit of a {@link Budget} is reached, by the name it has in every language. */
export type SpentKind = 'requests' | 'bytes';

/**
 * Which limit of a {@link Budget} is reached, with the limit. It says nothing of the request it
 * refused, so it can be shown and logged as it is.
 */
export class Spent extends Error implements Explain, Says {
    override readonly name = 'Spent';
    /** What it says, in no language. */
    readonly said: Said;
    /** Which limit, the same in every language. */
    readonly kind: SpentKind;
    /** The limit. */
    readonly most: number;
    readonly #sentence: Sentence;

    /** @internal */
    constructor(kind: SpentKind, most: number) {
        const message =
            kind === 'requests' ? messages.budgetRequests(most) : messages.budgetBytes(most);
        super(message.english);
        this.said = message.said;
        this.#sentence = message;
        this.kind = kind;
        this.most = most;
    }

    /**
     * The same sentence, with what to do about it. A spent budget is a limit the caller set, so what
     * to do is to look at the run before raising it.
     */
    explain(code: Code): Problem {
        const todo =
            this.kind === 'requests'
                ? messages.explainedBudgetRequestsTodo()
                : messages.explainedBudgetBytesTodo();
        return Problem.saying(
            code,
            messages.explainedBudgetWhat(this.#sentence),
            messages.explainedBudgetMeans(),
            todo,
        );
    }
}
