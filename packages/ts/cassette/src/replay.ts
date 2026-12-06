import { withoutCredentials } from '@nightworksio/lunarlight-problem';

import { bytesOf } from './body.ts';
import { type Answered, type Exchange, type Failure, shown } from './cassette.ts';
import type { Cassette } from './file.ts';
import { inspectedAs } from './inspected.ts';
import { Matching } from './matching.ts';
import { type Sent, sent } from './sent.ts';

/**
 * A request that was not answered, as `fetch` fails one: a `TypeError`, which also says how far
 * the request got in the words every language uses.
 */
export class Unanswered extends TypeError {
    override readonly name = 'Unanswered';
    readonly kind: Failure;

    constructor(kind: Failure, reason: string) {
        super(reason);
        this.kind = kind;
    }
}

/** Where what was asked and what the cassette holds differ. */
export class Strayed extends Error {
    override readonly name = 'Strayed';
    /** Each request the cassette holds no answer to, in a line. */
    readonly unmatched: readonly string[];
    /** Each exchange nothing asked for, by its place in the cassette and in a line. */
    readonly unused: readonly (readonly [index: number, request: string])[];

    constructor(unmatched: readonly string[], unused: readonly (readonly [number, string])[]) {
        const lines = [
            ...unmatched.map((request) => `asked, and not recorded: ${request}`),
            ...unused.map(
                ([index, request]) => `recorded, and not asked: ${request} (exchange ${index})`,
            ),
        ];
        super(['what was asked is not what the cassette holds', ...lines].join('\n- '));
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
const BODILESS = [204, 205, 304];

/**
 * A `fetch` that answers from a cassette.
 *
 * Each exchange answers once, and the first that matches and has not answered does, so a status
 * that is polled can change. A request that matches none is refused, and the code under test may
 * well carry on after that. So a test ends with {@link finish}.
 */
export class Replay {
    readonly #cassette: Cassette;
    #matching = new Matching();
    #repeating = false;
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

    /** Answers as the cassette says, in place of `fetch`. */
    readonly fetch = async (
        input: string | URL | Request,
        init?: RequestInit,
    ): Promise<Response> => {
        const request = await sent(input, init);
        const exchange = this.#answering(request);
        if (exchange === undefined) {
            throw new Unanswered('refused', 'the cassette holds no answer to it');
        }
        const { answer } = exchange;
        if (typeof answer === 'string') {
            throw new Unanswered(answer, 'it was recorded as unanswered');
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
        if (unused.length > 0 || this.#unmatched.length > 0) {
            throw new Strayed([...this.#unmatched], unused);
        }
    }

    /** The exchange that answers `request`. */
    #answering(request: Sent): Exchange | undefined {
        let last: Exchange | undefined;
        for (const [index, exchange] of this.#cassette.exchanges.entries()) {
            if (this.#matching.matches(exchange.request, request)) {
                if (this.#answered[index] === false) {
                    this.#answered[index] = true;
                    return exchange;
                }
                last = this.#repeating ? exchange : undefined;
            }
        }
        if (last === undefined) {
            this.#unmatched.push(`${request.method} ${withoutCredentials(request.url)}`);
        }
        return last;
    }
}

/**
 * The response `recorded` holds. A body that is not in the cassette is none, and so is one of a
 * status that has none.
 */
function played(recorded: Answered): Response {
    const bytes = bytesOf(recorded.body);
    return new Played(
        BODILESS.includes(recorded.status) || bytes === undefined ? null : new Uint8Array(bytes),
        {
            status: recorded.status,
            headers: recorded.headers.map(([name, value]): [string, string] => [name, value]),
        },
    );
}
