import { thrownAs, trimmedEnd } from '@nightworksio/lunarlight-shared';
import { type Clock, systemClock } from '@nightworksio/lunarlight-clock';
import { UNCONNECTED, type Unconnected, malformed } from '@nightworksio/lunarlight-http';
import { messageOf } from '@nightworksio/lunarlight-said';
import { type Secret, inspectedAs, withoutSecrets } from '@nightworksio/lunarlight-secret';

import { Held } from './body.ts';
import {
    Answered,
    Asked,
    type Exchange,
    FAILURES,
    type Failure,
    type Header,
    address,
} from './cassette.ts';
import { Cassette } from './file.ts';
import { REDACTED } from './marker.ts';
import { ReadError, writes } from './read.ts';
import { Refused, Scrub } from './scrub.ts';
import { type Fetch, type FetchInput, type Sent, requested, sent } from './sent.ts';

/** The longest time an answer is said to take, in milliseconds: what 32 bits hold. */
const LONGEST = 0xff_ff_ff_ff;

/**
 * `headers` as a recording holds them: each value without the spaces and tabs at its ends, which RFC
 * 9110 says are no part of it and a client trims as it reads it, and without a header that is still
 * none, as one a host passed on with a control character inside is not.
 *
 * A reader of a recording refuses such a header, so written as it is, it would make the whole
 * recording one that cannot be read back, by the recorder itself among the rest.
 */
function recorded(headers: readonly Header[]): Header[] {
    // Each end read a character at a time: a pattern anchored at the end would be tried again from
    // every character of a long run, and a header is a stranger's text.
    const blank = (character: string) => character === ' ' || character === '\t';
    return headers
        .map(([name, value]): Header => {
            // Past the end is `''`, which is no blank, so the walk stops there.
            let start = 0;
            while (blank(value.charAt(start))) {
                start += 1;
            }
            return [name, trimmedEnd(value.slice(start), ' \t')];
        })
        .filter(([name, value]) => malformed(name, value) === undefined);
}

/**
 * A `fetch` that sends through another and records what was asked and answered.
 *
 * Nothing in a request says which of it is a secret, so the recorder is told: each secret it
 * {@link knows} is written as a marker where a request carries it, and {@link cassette} hands over
 * nothing that still holds one. What the scrub finds by itself, it takes out as well.
 */
export class Recorder {
    readonly #inner: Fetch;
    readonly #clock: Clock;
    #scrub = new Scrub();
    #timing = false;
    #naming = false;
    #secrets: readonly Secret[] = [];
    /** When the first request was made. */
    #began: Date | undefined;
    /** Each exchange, in the order the requests were made. Nothing for one that has no answer yet. */
    readonly #exchanges: (Exchange | undefined)[] = [];

    /** A recorder that sends through `inner` and reads the time from `clock`. */
    constructor(inner: Fetch, clock: Clock = systemClock) {
        this.#inner = inner;
        this.#clock = clock;
    }

    /** The recorder, keeping and replacing what `scrub` says. */
    scrubbing(scrub: Scrub): this {
        this.#scrub = scrub;
        return this;
    }

    /** The recorder, also keeping how long each answer took. It is another time in every recording. */
    timing(): this {
        this.#timing = true;
        return this;
    }

    /**
     * The recorder, writing the name of each secret in a URL or a header: `[REDACTED:API_TOKEN]`.
     * Whoever reads the file can then tell one token from another. A replay matches a named marker
     * as it does any other, to any text.
     */
    naming(): this {
        this.#naming = true;
        return this;
    }

    /** The recorder, knowing `secrets` as what the code under test sends and nothing may keep. */
    knows(secrets: Iterable<Secret>): this {
        this.#secrets = [...this.#secrets, ...secrets];
        return this;
    }

    /** Sends through the fetch it wraps, and records the request and what came of it. */
    readonly fetch = async (input: FetchInput, init?: RequestInit): Promise<Response> => {
        // A request is recorded where it was made, and not where it was answered.
        const index = this.#exchanges.length;
        this.#exchanges.push(undefined);
        const began = this.#clock.now();
        this.#began ??= began;
        const request = requested(input, init);
        const asked = this.#asked(await sent(request.clone()));
        let response: Response;
        let answer: Answered;
        try {
            response = await this.#inner(request);
            answer = new Answered(
                response.status,
                recorded([...response.headers]),
                new Held(new Uint8Array(await response.clone().arrayBuffer())),
            );
        } catch (error) {
            // A request no client sends was never sent, so it is no exchange: its place is left
            // empty.
            const failed = failure(error);
            if (failed !== undefined) {
                this.#exchanges[index] = this.#exchange(asked, failed, began, unmade(error));
            }
            throw error;
        }
        this.#exchanges[index] = this.#exchange(asked, answer, began);
        return response;
    };

    #exchange(
        request: Asked,
        answer: Answered | Failure,
        began: Date,
        unconnected?: Unconnected,
    ): Exchange {
        const took = this.#clock.now().getTime() - began.getTime();
        let latencyMs: number | undefined;
        if (this.#timing) {
            // A clock that went back or tells no time took no time, and one past what the field
            // holds took the longest it holds.
            latencyMs = Number.isNaN(took) ? 0 : Math.min(Math.max(took, 0), LONGEST);
        }
        return { request, answer, unconnected, latencyMs };
    }

    /**
     * What was recorded, scrubbed, and dated by when the first request was made. A time the format
     * does not write, one before the year 0 or an invalid `Date`, leaves it undated: a clock that
     * failed does not take the recording with it.
     *
     * @throws {@link Refused} where it still holds a credential, or cannot be written.
     */
    cassette(): Cassette {
        const began = this.#began ?? this.#clock.now();
        const recorded = new Cassette(
            this.#exchanges.filter((exchange) => exchange !== undefined),
            writes(began) ? began : undefined,
        );
        const scrub = this.#scrub.knowing(this.#secrets.map((secret) => secret.expose()));
        try {
            // As its file holds it, so that the one read and this one are equal.
            return Cassette.fromJson(scrub.scrubbed(recorded).toJson());
        } catch (error) {
            throw error instanceof Refused
                ? error
                : new Refused('format', messageOf(thrownAs(error, ReadError)));
        }
    }

    /**
     * Nothing of what it holds, as its JSON and as what Node's inspector prints: what it recorded
     * is not scrubbed yet, and the secrets it knows are kept with it.
     */
    toJSON(): object {
        return {};
    }

    /** `request` as the cassette keeps it, with a marker for each secret it carries. */
    #asked(request: Sent): Asked {
        return new Asked(
            request.method,
            address(this.#marked(request.url)),
            recorded(request.headers.map(([name, value]) => [name, this.#marked(value)])),
            new Held(request.body),
        );
    }

    /** `text` with a marker for each secret in it, by name where that was asked for. */
    #marked(text: string): string {
        return withoutSecrets(text, this.#secrets, (secret) =>
            this.#naming ? secret.redacted() : REDACTED,
        );
    }
}

inspectedAs(Recorder, 'Recorder', () => ({}));

/**
 * How far a request got that `error` ended, as well as the error says, or nothing where it says no
 * client sends the request, which was then never sent.
 */
function failure(error: unknown): Failure | undefined {
    const { kind, name } = (error ?? {}) as { kind?: unknown; name?: unknown };
    if (kind === 'unsendable') {
        return undefined;
    }
    return (
        FAILURES.find((one) => one === kind) ?? (name === 'TimeoutError' ? 'timed_out' : 'broken')
    );
}

/** Why no connection was made, where `error` says so, as the http package's `HttpError` does. */
function unmade(error: unknown): Unconnected | undefined {
    const { unconnected } = (error ?? {}) as { unconnected?: unknown };
    return UNCONNECTED.find((one) => one === unconnected);
}
