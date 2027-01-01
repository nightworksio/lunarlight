// An OpenID provider's signing keys, fetched from where its metadata says they are, kept, and fetched
// again as they are due.

import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    ALGORITHMS,
    type Algorithm,
    Compact,
    JwkSet,
    KeyError,
    Limits,
    keyOf,
} from '@nightworksio/lunarlight-crypto';
import {
    type HttpRequest,
    type HttpResponse,
    type Send,
    hostAndPort,
    httpRequest,
} from '@nightworksio/lunarlight-http';
import { Bound, type Carried, Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { based } from './address.ts';
import { bodyWithin } from './answer.ts';
import type { Metadata } from './discovery.ts';
import { Failure, unfailed } from './failure.ts';
import { freshness } from './freshness.ts';

/** The member of a provider's metadata that says where its keys are. */
const JWKS_URI = 'jwks_uri';

/**
 * What a key set is asked for as: the media type RFC 7517 registers (section 8.5.2), and plain JSON,
 * which most providers answer it as.
 */
const ACCEPTED = 'application/jwk-set+json, application/json';

/** How a provider's keys are kept, each time in seconds. */
export interface Keeping {
    /** The least a set is kept, whatever its answer says: {@link ProviderKeys.LEAST}. */
    readonly least?: number;
    /** The most a set is kept, whatever its answer says and `least` too: {@link ProviderKeys.MOST}. */
    readonly most?: number;
    /** How old a set grows before it is used no more, whatever else is said: {@link ProviderKeys.LAST}. */
    readonly last?: number;
    /** The least time between two requests: {@link ProviderKeys.BETWEEN}. */
    readonly between?: number;
    /** What an answer is read within, 256 KiB and 64 keys where left out. */
    readonly limits?: Limits;
}

/** A set that was read, when, in milliseconds since 1970, and how many seconds pass before it is due. */
interface Kept {
    readonly keys: JwkSet;
    readonly at: number;
    readonly lasts: number;
}

/**
 * The last request for the set: when it was sent, and once it was answered, when it was; and why it
 * gave no set, where it failed.
 */
interface Tried {
    readonly at: number;
    readonly failed: Failure | undefined;
}

/** The key a token is checked with, as its header names it. */
interface Wanted {
    readonly id: string | undefined;
    readonly algorithm: Algorithm;
}

/**
 * The set of the one key of `keys` that is wanted, or why there is none: `unknown_key` where a key is
 * named that the set does not hold, and `unfit_key` where no key it holds is for the algorithm, or
 * none is named and there is not one alone.
 *
 * Two keys of a set may share an id where they are of two kinds (RFC 7517, section 4.5), so the one
 * of that id that fits is taken, and not the first. A token names its key where the set holds
 * several (OpenID Connect Core 1.0, section 10.1), so one that names none is checked by the only key
 * there is.
 */
function among(keys: JwkSet, { id, algorithm }: Wanted): JwkSet | Failure {
    const named = id === undefined ? [keys.only()] : keys.keys().filter((key) => key.id() === id);
    if (id !== undefined && named.length === 0 && !keys.skips(id)) {
        return new Failure('unknown_key');
    }
    const found = named.find((key) => key?.fits(algorithm));
    return found === undefined ? new Failure('unfit_key') : JwkSet.of([found]);
}

/**
 * Whether less than `lasts` seconds have passed from `at` to `now`. A clock set back to before `at`
 * cannot say how much has, so it is none that has not.
 */
export function within(at: number, now: number, lasts: number): boolean {
    return at <= now && now - at < lasts * 1000;
}

/**
 * The keys an OpenID provider signs its ID tokens with (RFC 7517), fetched from the `jwks_uri` of its
 * metadata and kept, for the check of each token it signs.
 *
 * A provider changes its keys, and signs with one no kept set holds (OpenID Connect Core 1.0, section
 * 10.1.1). So a set is fetched again once it is due, and once more for a token that names a key it
 * does not hold. Whoever presents a token chooses the key it names, so a stranger could have the
 * provider asked for each made-up name. What they can have done here is bounded:
 *
 * - One request is under way at a time. Who comes meanwhile is answered from the kept set where it
 *   holds the key, and waits otherwise.
 * - Two requests are at least `between` apart, whoever asks and whatever for.
 * - An answer is read within `limits`, on its bytes and on its keys.
 *
 * A set is kept as long as the answer's `Cache-Control` says (RFC 9111), but no less than `least` and
 * no more than `most`. While it cannot be fetched again it is still used, until it is `last` old and
 * never after: a key its provider took back is not trusted for as long as somebody keeps the provider
 * out of reach.
 *
 * It is made from {@link Metadata} alone, which was read for the issuer that was asked, so nobody
 * names another place for the keys. The request goes over `https`, or to this machine, and is held to
 * the host of that URL: a client that follows redirects follows none to another host, nor to plain
 * `http`, as http's `misdirectedTo` tells it.
 *
 * It is held in memory, as one value for each provider: nothing here is global, and what sends and
 * the clock are handed over with each call. Who comes while a request is under way waits for that
 * one, so what sends gives a request up after a time of its own.
 *
 * The URL the keys are fetched from is no secret, since the provider publishes it in its metadata,
 * nor is a key's public half, which it publishes for whoever checks its tokens. A private or a
 * shared key, which no provider should publish, is shown as its redaction.
 */
export class ProviderKeys {
    /**
     * The least a set is kept, by default, in seconds: five minutes, so that a provider that says
     * `max-age=0` is not asked for each token.
     */
    static readonly LEAST: number = 300;

    /**
     * The most a set is kept, by default, in seconds: a day, so that a key its provider takes back is
     * let go of within one.
     */
    static readonly MOST: number = 86_400;

    /**
     * How old a set grows, by default, in seconds, before it is used no more though no other could be
     * fetched: two days, a day past the longest it is kept.
     */
    static readonly LAST: number = 172_800;

    /** The least time between two requests, by default, in seconds. */
    static readonly BETWEEN: number = 30;

    /** The issuer whose keys they are, as its metadata was read for it. */
    readonly issuer: string;
    /** Where the keys are fetched from: the `jwks_uri` of the metadata. */
    readonly jwksUri: string;
    readonly #least: number;
    readonly #most: number;
    readonly #last: number;
    readonly #between: number;
    readonly #limits: Limits;
    readonly #request: HttpRequest;
    #kept: Kept | undefined;
    #tried: Tried | undefined;
    /** The request under way, which settles once what it answered is kept. */
    #asking: Promise<JwkSet | Failure> | undefined;

    /**
     * The keys of the provider `metadata` is of, none fetched yet, kept as `keeping` says.
     *
     * It throws `malformed` where the metadata names no `jwks_uri` that was read, which an OpenID
     * provider's does (OpenID Connect Discovery 1.0, section 3), and `bad_url` where it is plain
     * `http` to another host than this machine, as metadata read allowing `http` may name, or its
     * host is not one a request can be held to, each naming the endpoint; and a `RangeError` for a
     * time that is negative or no number.
     */
    constructor(
        metadata: Metadata,
        {
            least = ProviderKeys.LEAST,
            most = ProviderKeys.MOST,
            last = ProviderKeys.LAST,
            between = ProviderKeys.BETWEEN,
            limits = new Limits(),
        }: Keeping = {},
    ) {
        if (![least, most, last, between].every((time) => time >= 0)) {
            throw new RangeError('the times keys are kept by are not negative');
        }
        const uri = metadata.jwksUri();
        if (uri === undefined) {
            throw new Failure('malformed', { endpoint: JWKS_URI });
        }
        this.issuer = metadata.issuer;
        this.jwksUri = uri;
        this.#least = least;
        this.#most = most;
        this.#last = last;
        this.#between = between;
        this.#limits = limits;
        this.#request = httpRequest({
            method: 'GET',
            url: SecretText.of(uri),
            headers: [['Accept', SecretText.of(ACCEPTED)]],
            mostBytes: limits.mostBytes(),
            carries: place(uri, JWKS_URI),
        });
    }

    /**
     * The set of the one key a token is checked with, whose header names `id` as its `kid`, where it
     * names one, and `algorithm`: from the kept set, or fetched with `send` where that is due at the
     * time `clock` reads, or does not hold the key. The answer is a set, as what checks a token takes
     * one, and holds no key but the one that is for the algorithm.
     *
     * It is rejected with `unknown_key` where the provider publishes no key of that id, and
     * `unfit_key` where the key it publishes is for another algorithm or use, or cannot be read, or
     * the token names none and there is not one alone; an algorithm of a shared secret fits no key a
     * provider publishes. Where the set could not be fetched and none that is kept has the key, it is
     * rejected with `unanswered` where `send` threw; `rate_limited`, `busy` and `refused` for a
     * status that is no success, a redirect not followed among them; `too_large` for an answer past the limits; and
     * `malformed` for one that is no key set. The last failure is answered again until the provider
     * may be asked again.
     */
    async key(
        send: Send,
        clock: Clock,
        id: string | undefined,
        algorithm: Algorithm,
    ): Promise<JwkSet> {
        if (keyOf(algorithm) === 'shared') {
            throw new Failure('unfit_key');
        }
        const wanted = { id, algorithm };
        while (this.#asking !== undefined) {
            const held = this.#held(wanted, clock.now().getTime());
            if (held !== undefined) {
                return held;
            }
            // Whoever asked may have fetched what is wanted here.
            await this.#asking;
        }
        const now = clock.now().getTime();
        const answered = this.#answered(wanted, now);
        if (answered !== undefined) {
            return unfailed(answered);
        }
        this.#tried = { at: now, failed: undefined };
        this.#asking = this.#asked(send, clock);
        const read = await this.#asking;
        if (read instanceof JwkSet) {
            return unfailed(among(read, wanted));
        }
        return this.#held(wanted, clock.now().getTime()) ?? unfailed<JwkSet>(read);
    }

    /**
     * The set of the one key the JWS `token` is checked with, as {@link ProviderKeys.key} answers it
     * for the `kid` and the `alg` its header names.
     *
     * Nothing the token says is believed: its header says which key to look for, and what checks the
     * token takes the algorithms it accepts. A caller that holds a token to its issuer, its audience
     * and its times first asks a provider nothing for a token that cannot pass.
     *
     * It is rejected with `malformed` where `token` is no JWS in the compact form, marks a member of
     * its header as critical or names no algorithm JWS registers a signature under, and as
     * {@link ProviderKeys.key} says.
     */
    async keyOf(send: Send, clock: Clock, token: string): Promise<JwkSet> {
        let named: Wanted;
        try {
            const read = Compact.read(token);
            named = { id: read.keyId(), algorithm: read.algorithm(ALGORITHMS) };
        } catch {
            throw new Failure('malformed');
        }
        return await this.key(send, clock, named.id, named.algorithm);
    }

    /**
     * The key `wanted` of the kept set, where that holds it and is not past its last at `now`,
     * whether it is due or not.
     */
    #held(wanted: Wanted, now: number): JwkSet | undefined {
        const kept = this.#usable(now);
        const found = kept === undefined ? undefined : among(kept.keys, wanted);
        return found instanceof JwkSet ? found : undefined;
    }

    /** The kept set, where it is not past its last at `now`. */
    #usable(now: number): Kept | undefined {
        const kept = this.#kept;
        return kept !== undefined && within(kept.at, now, this.#last) ? kept : undefined;
    }

    /**
     * What `wanted` is answered at `now` with no request, or nothing where the provider is to be
     * asked.
     *
     * A set that is not due answers for every key it holds. For any other, the provider is asked
     * unless it was within the least time, and then what is known answers: the kept set, though it is
     * due, or why the last request failed.
     */
    #answered(wanted: Wanted, now: number): JwkSet | Failure | undefined {
        const kept = this.#usable(now);
        const found = kept === undefined ? undefined : among(kept.keys, wanted);
        const due = kept === undefined || !within(kept.at, now, kept.lasts);
        const unknown = found instanceof Failure && found.kind === 'unknown_key';
        if (!due && !unknown) {
            return found;
        }
        const tried = this.#tried;
        if (tried === undefined || !within(tried.at, now, this.#between)) {
            return undefined;
        }
        return found instanceof JwkSet ? found : (tried.failed ?? found);
    }

    /** What the provider answers with `send`, kept, or why it gave no set, as the last that was tried. */
    async #asked(send: Send, clock: Clock): Promise<JwkSet | Failure> {
        try {
            const read = await this.#fetched(send);
            const at = clock.now().getTime();
            if (read instanceof Failure) {
                this.#tried = { at, failed: read };
                return read;
            }
            const [keys, lasts] = read;
            this.#kept = { keys, at, lasts };
            this.#tried = { at, failed: undefined };
            return keys;
        } finally {
            this.#asking = undefined;
        }
    }

    /** The set the provider answers with `send`, and how many seconds it is kept, or why it gave none. */
    async #fetched(send: Send): Promise<readonly [JwkSet, number] | Failure> {
        let response: HttpResponse;
        try {
            response = await send(this.#request);
        } catch {
            return new Failure('unanswered');
        }
        try {
            const keys = JwkSet.read(bodyWithin(response, this.#limits.mostBytes()), this.#limits);
            const lasts = Math.min(Math.max(freshness(response.headers), this.#least), this.#most);
            return [keys, lasts];
        } catch (error) {
            // What refuses a set is a `KeyError`, and what refuses an answer a `Failure`.
            if (error instanceof KeyError) {
                return new Failure(error.kind === 'too_large' ? 'too_large' : 'malformed');
            }
            return error as Failure;
        }
    }
}

/**
 * The host of `uri`, as a request is held to one: by a secret named `name` bound to it, of which a
 * request keeps the name and the hosts alone. What is fetched there is no secret; what is held is
 * where it comes from. A refusal names `name` as its endpoint.
 */
export function place(uri: string, name: string): readonly Carried[] {
    // An origin is a scheme and an authority, whose host and port are read.
    const [scheme, authority] = based(uri, false, 'loopback', name).origin().split('://') as [
        string,
        string,
    ];
    const [host] = hostAndPort(authority);
    let bound: Bound;
    try {
        bound = Bound.of([host]);
    } catch {
        throw new Failure('bad_url', { fault: 'host', endpoint: name });
    }
    const held = scheme === 'http' ? bound.overPlain() : bound;
    return SecretText.of(Secret.named(name, uri).boundTo(held)).carried();
}
