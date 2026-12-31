// An issuer's metadata, fetched from where it publishes it, kept, and fetched again as it is due.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type HttpRequest,
    type HttpResponse,
    type Send,
    httpRequest,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { MOST_ANSWER_BYTES } from './answer.ts';
import { Metadata, type WellKnown } from './discovery.ts';
import { Failure, unfailed } from './failure.ts';
import { freshness } from './freshness.ts';
import { place, within } from './keys.ts';

/** What the request for the metadata is held to the host of, by name. */
const METADATA = 'metadata';

/** How an issuer's metadata is kept, each time in seconds. */
export interface KeepingMetadata {
    /** The least it is kept, whatever its answer says: {@link ProviderMetadata.LEAST}. */
    readonly least?: number;
    /** The most it is kept, whatever its answer says and `least` too: {@link ProviderMetadata.MOST}. */
    readonly most?: number;
    /** How old it grows before it is used no more, whatever else is said: {@link ProviderMetadata.LAST}. */
    readonly last?: number;
    /** The least time between two requests: {@link ProviderMetadata.BETWEEN}. */
    readonly between?: number;
}

/** Metadata that was read, when, in milliseconds since 1970, and how many seconds pass before it is due. */
interface Kept {
    readonly metadata: Metadata;
    readonly at: number;
    readonly lasts: number;
}

/**
 * The last request for the metadata: when it was sent, and once it was answered, when it was; and
 * why it gave none, where it failed.
 */
interface Tried {
    readonly at: number;
    readonly failed: Failure | undefined;
}

/**
 * The metadata of one issuer (OpenID Connect Discovery 1.0; RFC 8414), fetched from where it
 * publishes it and kept, so that an application that signs people in is not stopped by a provider
 * that is out of reach for a while.
 *
 * What it does is bounded as `ProviderKeys` bounds a set of keys:
 *
 * - One request is under way at a time. Who comes meanwhile is answered from the kept metadata where
 *   there is one, and waits otherwise.
 * - Two requests are at least `between` apart, whoever asks.
 * - An answer is read as {@link Metadata.read} reads it, within {@link MOST_ANSWER_BYTES}.
 *
 * It is kept as long as the answer's `Cache-Control` says (RFC 9111), but no less than `least` and
 * no more than `most`. While it cannot be fetched again it is still used, until it is `last` old and
 * never after: an issuer may move an endpoint, and one it left is not asked for ever.
 *
 * The request goes over `https`, or to this machine, and is held to the issuer's host: a client
 * that follows redirects follows none to another host, nor to plain `http`, as http's
 * `misdirectedTo` tells it. An answer is read for the issuer it was made for alone.
 *
 * It is held in memory, as one value for each issuer: nothing here is global, and what sends and
 * the clock are handed over with each call. Who comes while a request is under way waits for that
 * one, so what sends gives a request up after a time of its own.
 */
export class ProviderMetadata {
    /**
     * The least metadata is kept, by default, in seconds: five minutes, so that an issuer that says
     * `max-age=0` is not asked for each sign-in.
     */
    static readonly LEAST: number = 300;

    /**
     * The most metadata is kept, by default, in seconds: a day, so that an endpoint the issuer moves
     * is followed within one.
     */
    static readonly MOST: number = 86_400;

    /**
     * How old metadata grows, by default, in seconds, before it is used no more though none other
     * could be fetched: a week. What it names is no key, and an issuer moves an endpoint seldom, so
     * it is used longer than a set of keys is.
     */
    static readonly LAST: number = 604_800;

    /** The least time between two requests, by default, in seconds. */
    static readonly BETWEEN: number = 30;

    /** The issuer whose metadata it is, as it was handed over. */
    readonly issuer: string;
    /** Where the metadata is fetched from. */
    readonly url: string;
    readonly #least: number;
    readonly #most: number;
    readonly #last: number;
    readonly #between: number;
    readonly #request: HttpRequest;
    #kept: Kept | undefined;
    #tried: Tried | undefined;
    /** The request under way, which settles once what it answered is kept. */
    #asking: Promise<Metadata | Failure> | undefined;

    /**
     * The metadata of `issuer`, published where `wellKnown` says, none fetched yet, kept as `keeping`
     * says.
     *
     * It throws `bad_url` where `issuer` is not one a credential may be sent to, or has a query or a
     * fragment, as {@link WellKnown.url} says, or its host is not one a request can be held to; and
     * a `RangeError` for a time that is negative or no number.
     */
    constructor(
        wellKnown: WellKnown,
        issuer: string,
        {
            least = ProviderMetadata.LEAST,
            most = ProviderMetadata.MOST,
            last = ProviderMetadata.LAST,
            between = ProviderMetadata.BETWEEN,
        }: KeepingMetadata = {},
    ) {
        if (![least, most, last, between].every((time) => time >= 0)) {
            throw new RangeError('the times metadata is kept by are not negative');
        }
        const url = wellKnown.url(issuer);
        this.issuer = issuer;
        this.url = url;
        this.#least = least;
        this.#most = most;
        this.#last = last;
        this.#between = between;
        this.#request = httpRequest({
            method: 'GET',
            url: SecretText.of(url),
            headers: [['Accept', SecretText.of('application/json')]],
            mostBytes: MOST_ANSWER_BYTES,
            carries: place(url, METADATA),
        });
    }

    /**
     * The issuer's metadata: the kept one, or fetched with `send` where that is due at the time
     * `clock` reads.
     *
     * Where it could not be fetched and none is kept that is younger than `last`, it is rejected with
     * `unanswered` where `send` threw, and as {@link Metadata.read} throws for the answer. The last
     * failure is answered again until the issuer may be asked again.
     */
    async metadata(send: Send, clock: Clock): Promise<Metadata> {
        while (this.#asking !== undefined) {
            const held = this.#held(clock.now().getTime());
            if (held !== undefined) {
                return held.metadata;
            }
            // Whoever asked may have fetched it.
            await this.#asking;
        }
        const now = clock.now().getTime();
        const answered = this.#answered(now);
        if (answered !== undefined) {
            return unfailed(answered);
        }
        this.#tried = { at: now, failed: undefined };
        this.#asking = this.#asked(send, clock);
        // Metadata that was read is kept, so it answers either way: as what is held, or as what was
        // read where it is past its last at once. A failure falls back on what was kept before.
        const read = await this.#asking;
        return this.#held(clock.now().getTime())?.metadata ?? unfailed<Metadata>(read);
    }

    /** The kept metadata, where it is not past its last at `now`, whether it is due or not. */
    #held(now: number): Kept | undefined {
        const kept = this.#kept;
        return kept !== undefined && within(kept.at, now, this.#last) ? kept : undefined;
    }

    /**
     * What is answered at `now` with no request, or nothing where the issuer is to be asked.
     *
     * Metadata that is not due answers. Where it is due, the issuer is asked unless it was within the
     * least time, and then what is known answers: the kept metadata, though it is due, or why the
     * last request failed.
     */
    #answered(now: number): Metadata | Failure | undefined {
        const held = this.#held(now);
        if (held !== undefined && within(held.at, now, held.lasts)) {
            return held.metadata;
        }
        const tried = this.#tried;
        if (tried === undefined || !within(tried.at, now, this.#between)) {
            return undefined;
        }
        return held?.metadata ?? tried.failed;
    }

    /** What the issuer answers with `send`, kept, or why it gave none, as the last that was tried. */
    async #asked(send: Send, clock: Clock): Promise<Metadata | Failure> {
        try {
            const read = await this.#fetched(send);
            const at = clock.now().getTime();
            if (read instanceof Failure) {
                this.#tried = { at, failed: read };
                return read;
            }
            const [metadata, lasts] = read;
            this.#kept = { metadata, at, lasts };
            this.#tried = { at, failed: undefined };
            return metadata;
        } finally {
            this.#asking = undefined;
        }
    }

    /** The metadata the issuer answers with `send`, and how many seconds it is kept, or why it gave none. */
    async #fetched(send: Send): Promise<readonly [Metadata, number] | Failure> {
        let response: HttpResponse;
        try {
            response = await send(this.#request);
        } catch {
            return new Failure('unanswered');
        }
        try {
            const metadata = Metadata.read(response, this.issuer);
            const lasts = Math.min(Math.max(freshness(response.headers), this.#least), this.#most);
            return [metadata, lasts];
        } catch (error) {
            // What refuses an answer is a `Failure`.
            return error as Failure;
        }
    }
}
