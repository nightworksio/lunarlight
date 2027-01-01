import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { inspectedAs, withoutCredentials } from '@nightworksio/lunarlight-secret';

import { bytesOf } from './body.ts';
import { type Answered, type Exchange, shown, why } from './cassette.ts';
import type { Cassette } from './file.ts';
import { listed } from './leak.ts';
import { Compared, Matching } from './matching.ts';
import * as messages from './messages.ts';
import { type FetchInput, type Sent, sent } from './sent.ts';
import { Unanswered } from './unanswered.ts';

/** Where what was asked and what the cassette holds differ. */
export class Strayed extends Error implements Says {
    override readonly name = 'Strayed';
    /** What it says, in no language. */
    readonly said: Said;
    /**
     * What {@link unmatched} and then {@link unused} hold, each as a message of its own, for a page
     * that says them in the reader's language.
     */
    readonly lines: readonly Message[];
    /** Each request the cassette holds no answer to, in a line. */
    readonly unmatched: readonly string[];
    /** Each exchange nothing asked for, by its place in the cassette and in a line. */
    readonly unused: readonly (readonly [index: number, request: string])[];

    constructor(unmatched: readonly string[], unused: readonly (readonly [number, string])[]) {
        const lines = [
            ...unmatched.map((request) => messages.strayedUnmatched(request)),
            ...unused.map(([index, request]) => messages.strayedUnused(request, index)),
        ];
        const message = messages.strayedDiffers(listed(lines));
        super(message.english);
        this.said = message.said;
        this.lines = lines;
        this.unmatched = unmatched;
        this.unused = unused;
    }
}

/**
 * A response a replay answers with, which a log shows by its status and the names of its headers.
 *
 * A `Response` of the platform is logged by Node with every header's value, and a cassette that was
 * written elsewhere may not be scrubbed. What reads the response through its own methods reads it
 * as it would any other.
 */
class Played extends Response {}

inspectedAs(Played, 'Response', (response) => ({
    status: response.status,
    headers: [...response.headers.keys()],
}));

/** The statuses whose response has no body, which `Response` refuses one for. */
const BODILESS: ReadonlySet<number> = new Set([204, 205, 304]);

/**
 * A `fetch` that answers from a cassette.
 *
 * Each exchange answers once, and the first that matches and has not answered does, so a status
 * that is polled can change. With {@link inOrder} only the next exchange may. A request that
 * matches none is refused, and the code under test may well carry on after that. So a test ends
 * with {@link finish}, which fails on it, or builds the replay {@link straysAnswered} where the
 * refusal is what it tests.
 */
export class Replay {
    readonly #cassette: Cassette;
    #matching = new Matching();
    #repeating = false;
    #inOrder = false;
    #straysAnswered = false;
    /** Which exchanges answered, by their place in the cassette. */
    readonly #answered: boolean[];
    readonly #unmatched: string[] = [];

    /** A replay of `cassette`, strict: each exchange answers once, and each has to be asked for. */
    constructor(cassette: Cassette) {
        this.#cassette = cassette;
        this.#answered = cassette.exchanges.map(() => false);
    }

    /** The replay, taking for the same what `matching` does. */
    matching(matching: Matching): this {
        this.#matching = matching;
        return this;
    }

    /**
     * The replay, not strict: the last exchange that matches answers again, and none has to be
     * asked for. For a server that stands in for the real one, which does not know what it will be
     * asked.
     */
    repeating(): this {
        this.#repeating = true;
        return this;
    }

    /**
     * The replay, holding to the order the exchanges were recorded in: a request is answered only
     * by the first exchange that has not answered, and with {@link repeating} also by the last that
     * has. A request asked out of turn is refused as one the cassette holds no answer to, and the
     * exchange it skipped still waits. For a flow whose order is part of what is tested.
     */
    inOrder(): this {
        this.#inOrder = true;
        return this;
    }

    /**
     * The replay, which refuses a request the cassette holds no answer to as it always does, and
     * lets it pass at {@link finish}: for a test of what the code does with that refusal, which
     * looks at what came of it. An exchange that was not asked for still fails it.
     */
    straysAnswered(): this {
        this.#straysAnswered = true;
        return this;
    }

    /** Answers as the cassette says, in place of `fetch`. */
    readonly fetch = async (input: FetchInput, init?: RequestInit): Promise<Response> => {
        const request = await sent(input, init);
        const exchange = this.#answering(request);
        if (exchange === undefined) {
            throw new Unanswered('refused', 'the cassette holds no answer to it');
        }
        const { answer } = exchange;
        if (typeof answer === 'string') {
            throw new Unanswered(answer, 'it was recorded as unanswered', why(exchange));
        }
        return played(answer);
    };

    /**
     * Whether each request was one the cassette holds, and each exchange was asked for.
     *
     * @throws {@link Strayed} with each request and each exchange that was not, without their
     * credentials.
     */
    finish(): void {
        const unused = this.#cassette.exchanges
            .map((exchange, index) => [index, exchange] as const)
            .filter(([index]) => this.#answered[index] === false && !this.#repeating)
            .map(([index, exchange]) => [index, shown(exchange.request)] as const);
        const unmatched = this.#straysAnswered ? [] : [...this.#unmatched];
        if (unused.length > 0 || unmatched.length > 0) {
            throw new Strayed(unmatched, unused);
        }
    }

    /** The exchange that answers `request`. */
    #answering(request: Sent): Exchange | undefined {
        const compared = new Compared(request);
        const found = this.#inOrder ? this.#next(compared) : this.#any(compared);
        if (found === undefined) {
            this.#unmatched.push(`${request.method} ${withoutCredentials(request.url)}`);
        }
        return found;
    }

    /**
     * The first exchange that matches and has not answered, or the last that matches when
     * exchanges repeat. One that answered is compared again only for that, so a request costs no
     * more the later it is asked.
     */
    #any(request: Compared): Exchange | undefined {
        const { exchanges } = this.#cassette;
        const matches = (exchange: Exchange) => this.#matching.same(exchange.request, request);
        const next = exchanges.findIndex(
            (exchange, index) => this.#answered[index] === false && matches(exchange),
        );
        if (next !== -1) {
            this.#answered[next] = true;
            return exchanges[next];
        }
        return this.#repeating ? exchanges.findLast(matches) : undefined;
    }

    /**
     * The next exchange, if it matches, or the one before it when exchanges repeat. Exchanges
     * answer in turn, so the next is the first that has not answered.
     */
    #next(request: Compared): Exchange | undefined {
        let before: Exchange | undefined;
        for (const [index, exchange] of this.#cassette.exchanges.entries()) {
            if (this.#answered[index] === true) {
                before = exchange;
                continue;
            }
            if (this.#matching.same(exchange.request, request)) {
                this.#answered[index] = true;
                return exchange;
            }
            break;
        }
        return this.#repeating &&
            before !== undefined &&
            this.#matching.same(before.request, request)
            ? before
            : undefined;
    }
}

/**
 * The response `recorded` holds. A body that is not in the cassette is none, and so is one of a
 * status that has none.
 */
function played(recorded: Answered): Response {
    const bytes = bytesOf(recorded.body);
    return new Played(
        BODILESS.has(recorded.status) || bytes === undefined ? null : new Uint8Array(bytes),
        {
            status: recorded.status,
            headers: recorded.headers.map(([name, value]): [string, string] => [name, value]),
        },
    );
}
