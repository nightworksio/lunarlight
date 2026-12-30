// An opaque access token, asked after at its issuer (RFC 7662).

import { lower } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { Digest, MOST_COMPACT_BYTES } from '@nightworksio/lunarlight-crypto';
import type { HttpRequest, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { Secret, SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';

import { secure } from './address.ts';
import { body, object, text } from './answer.ts';
import type { Client } from './client.ts';
import { Failure } from './failure.ts';
import { Form } from './form.ts';
import { AccessToken, unbound } from './granted.ts';
import { Refused } from './refused.ts';
import { Sending } from './sending.ts';
import { sendable } from './token.ts';
import { TokenForm } from './token-form.ts';

/** What an API asks of an opaque token, and how it asks after one. */
export interface Asking {
    /**
     * The issuer an answer has to name as its `iss`. An answer need not name one (RFC 7662, section
     * 2.2), so this is for an issuer that does.
     */
    readonly issuer?: string;
    /** The names the API is known by, of which an answer has to name one in its `aud`, where any is given. */
    readonly audiences?: readonly string[];
    /** How many seconds the issuer's clock and this one may differ: {@link Introspector.LEEWAY}. */
    readonly leeway?: number;
    /**
     * How many seconds an answer is kept, {@link Introspector.KEEP}, and never more than
     * {@link Introspector.LONGEST}. One that refuses a token is kept no longer either. With none, the
     * issuer is asked each time.
     */
    readonly keep?: number;
    /**
     * How many seconds an answer that refuses a token is kept, {@link Introspector.REFUSED}, and
     * never more. With none, the issuer is asked each time after a token it refused, for an
     * application whose tokens have to work the moment they are given: a rate limit is then all that
     * holds whoever sends one over and over.
     */
    readonly keepRefused?: number;
    /**
     * What a token starts with, one of them, where any is given: for an issuer that writes each of
     * its tokens alike, as `nwt_` and what it drew. Any other is `malformed`, and nobody is asked
     * after it.
     */
    readonly prefixes?: readonly string[];
    /**
     * Whether the endpoint may be plain `http` to any host, for a network the caller trusts that
     * serves no TLS, since the token and the client's proof can be read on the way.
     */
    readonly allowingHttp?: boolean;
}

/** What a token was answered with, and from when until when it is taken, in milliseconds since 1970. */
interface Kept<T> {
    readonly says: T;
    readonly at: number;
    readonly until: number;
}

/** What was answered, by the SHA-256 of the token, the oldest first. */
type Answers<T> = Map<string, Kept<T>>;

/** What `answers` keep for the token of `hash`, where it is still taken at `now`. */
function held<T>(answers: Answers<T>, hash: string, now: number): T | undefined {
    const kept = answers.get(hash);
    return kept !== undefined && kept.at <= now && now < kept.until ? kept.says : undefined;
}

/** Keeps `kept` in `answers` for the token of `hash`, and at most `most` in all. */
function hold<T>(answers: Answers<T>, hash: string, kept: Kept<T>, most: number): void {
    // Written anew, it is the youngest.
    answers.delete(hash);
    const [oldest] = answers.keys();
    if (oldest !== undefined && answers.size >= most) {
        answers.delete(oldest);
    }
    answers.set(hash, kept);
}

/**
 * The opaque access tokens an API accepts, each asked after at the issuer that gave it (RFC 7662): a
 * token that says nothing by itself, which the issuer's introspection endpoint says is active, for
 * whom and until when.
 *
 * The API asks as a {@link Client} of the issuer's, which proves itself as it does at the token
 * endpoint. That a token is active says no more than that its issuer gave it and has not taken it
 * back: an issuer that serves several APIs says so of a token meant for another. So where the API
 * names its audience or the issuer, an answer that does not say the same is refused, one that leaves
 * it out among them.
 *
 * An answer that lets a token through is kept for a short time, so that a client that calls often has
 * its issuer asked once, and never past the token's own expiry. For so long a token that is revoked
 * is still taken. It is kept in memory under the SHA-256 of the token, which is held nowhere, and at
 * most {@link Introspector.MOST_KEPT} are, the oldest let go of first.
 *
 * An answer that refuses a token is kept too, for {@link Introspector.REFUSED} seconds at most, so
 * that a token the issuer knows nothing of, sent over and over, has it asked once in that time. An
 * application whose tokens have to work at once keeps none, with `keepRefused`. Refusals are kept
 * apart, at most {@link Introspector.MOST_REFUSED} of them, so that whoever makes tokens up pushes
 * out no answer that serves. Whoever sends another token each time has the issuer asked after each:
 * `prefixes` refuses one that is not written as the issuer writes its own, and a rate limit is what
 * holds the rest.
 *
 * It is one value for each issuer: nothing here is global, and what sends and the clock are handed
 * over with each call.
 */
export class Introspector {
    /** How many seconds the issuer's clock and this one may differ, by default: a minute. */
    static readonly LEEWAY: number = 60;

    /** How many seconds an answer is kept, by default. */
    static readonly KEEP: number = 30;

    /**
     * The most seconds an answer is kept, whatever is asked: five minutes, for which a token that is
     * revoked is still taken.
     */
    static readonly LONGEST: number = 300;

    /** The most answers that are kept. */
    static readonly MOST_KEPT: number = 1024;

    /**
     * The most seconds an answer that refuses a token is kept, for which a token given in the
     * meantime is still refused.
     */
    static readonly REFUSED: number = 10;

    /** The most answers that refuse a token that are kept, beside the others. */
    static readonly MOST_REFUSED: number = 1024;

    readonly #endpoint: string;
    readonly #client: Client;
    readonly #sending: Sending;
    readonly #issuer: string | undefined;
    readonly #audiences: readonly string[];
    readonly #leeway: number;
    readonly #keep: number;
    readonly #keepRefused: number;
    readonly #prefixes: readonly string[];
    /** The answers that let a token through. */
    readonly #kept: Answers<AccessToken> = new Map();
    /** Those that refused one. */
    readonly #refused: Answers<Refused> = new Map();

    /**
     * The tokens the introspection endpoint `endpoint` answers for, asked as `client`: the
     * `introspection_endpoint` of the issuer's {@link Metadata}, where it names one.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, and a `RangeError`
     * for a time that is negative or no number.
     */
    constructor(
        endpoint: string,
        client: Client,
        {
            issuer,
            audiences = [],
            leeway = Introspector.LEEWAY,
            keep = Introspector.KEEP,
            keepRefused = Introspector.REFUSED,
            prefixes = [],
            allowingHttp = false,
        }: Asking = {},
    ) {
        if (!(leeway >= 0 && keep >= 0 && keepRefused >= 0)) {
            throw new RangeError('the times a token is held to are not negative');
        }
        this.#endpoint = secure(endpoint, false, allowingHttp);
        this.#client = client;
        this.#sending = allowingHttp ? Sending.DEFAULT.allowingHttp() : Sending.DEFAULT;
        this.#issuer = issuer;
        this.#audiences = [...audiences];
        this.#prefixes = [...prefixes];
        this.#leeway = leeway;
        this.#keep = Math.min(keep, Introspector.LONGEST);
        this.#keepRefused = Math.min(keepRefused, Introspector.REFUSED);
    }

    /**
     * The access token `presented`, where its issuer says it is one the API accepts, at the time
     * `clock` reads: from a kept answer, or asked after with `send`. `presented` is what the
     * request's `Authorization` carries after `Bearer`.
     *
     * It is rejected with a {@link Refused}: `malformed` where it is no bearer token, longer than
     * 16 KiB, or starts as none of the issuer's does, and nobody is asked after it; `inactive`;
     * `bound` and `wrong_type` where the answer's `token_type` is `DPoP` or any other than `Bearer`;
     * `wrong_issuer`, `wrong_audience`, `expired` and `not_yet_valid`. It is `unchecked` where the
     * issuer did not answer, refused the API's own credentials or answered with another status than
     * success, or answered what RFC 7662 does not write.
     */
    async check(send: Send, clock: Clock, presented: string): Promise<AccessToken> {
        const formed =
            this.#prefixes.length === 0 || this.#prefixes.some((it) => presented.startsWith(it));
        if (presented.length > MOST_COMPACT_BYTES || !sendable(presented) || !formed) {
            throw new Refused('malformed');
        }
        const hash = Digest.of(presented).hex();
        const asked = clock.now().getTime();
        const kept = held(this.#kept, hash, asked);
        if (kept !== undefined) {
            return kept;
        }
        const refused = held(this.#refused, hash, asked);
        if (refused !== undefined) {
            throw refused;
        }
        try {
            const response = await answered(send, this.#asking(presented));
            return this.#said(hash, response, clock.now().getTime());
        } catch (error) {
            // What asks and reads throws a `Failure`, and what holds the token to its rules a
            // `Refused`.
            if (error instanceof Failure) {
                throw Refused.of(error);
            }
            throw error;
        }
    }

    /**
     * The request that asks after `presented` (RFC 7662, section 2.1): the `token`, that it is taken
     * for an access token, and the client's parameters.
     */
    #asking(presented: string): HttpRequest {
        return this.#sending.written(this.#endpoint, this.#client, 'sent', () =>
            new Form()
                .add('token', Secret.of(presented))
                .add('token_type_hint', 'access_token')
                .followedBy(this.#client.form()),
        );
    }

    /** What `response`, answered at `now`, says of the token of `hash`, kept for the next that asks. */
    #said(hash: string, response: HttpResponse, now: number): AccessToken {
        try {
            const says = this.#read(response, now);
            this.#hold(hash, says, now);
            return says;
        } catch (error) {
            this.#holdRefusal(hash, error, now);
            throw error;
        }
    }

    /** What `response` says of a token, where the API accepts it at `now`. */
    #read(response: HttpResponse, now: number): AccessToken {
        const root = object(body(response));
        const active = root.member('active');
        if (typeof active !== 'boolean') {
            throw new Failure('malformed');
        }
        if (!active) {
            throw new Refused('inactive');
        }
        unbound(root);
        // A refresh token is active too, and one that was stolen is not to open an API: an answer
        // that says what type a token is, says it.
        const type = lower(text(root, 'token_type') ?? 'bearer');
        if (type !== 'bearer') {
            throw new Refused(type === 'dpop' ? 'bound' : 'wrong_type');
        }
        const says = AccessToken.read(root, TokenForm.RFC_9068);
        if (this.#issuer !== undefined && says.issuer !== this.#issuer) {
            throw new Refused('wrong_issuer');
        }
        if (this.#audiences.length > 0 && !says.isFor(this.#audiences)) {
            throw new Refused('wrong_audience');
        }
        says.timely(now, this.#leeway);
        return says;
    }

    /**
     * Keeps `says`, answered at `now`, for the token of `hash`: for as long as it is kept, and no
     * longer than until the token expires, the leeway not counted.
     */
    #hold(hash: string, says: AccessToken, now: number): void {
        const until = Math.min(
            now + this.#keep * 1000,
            says.expires?.getTime() ?? Number.POSITIVE_INFINITY,
        );
        hold(this.#kept, hash, { says, at: now, until }, Introspector.MOST_KEPT);
    }

    /**
     * Keeps `error`, met at `now`, for the token of `hash`, for a moment and no longer than an answer
     * is, where it is a refusal that stays one: a token that is not valid yet soon is, and any other
     * error says nothing of the token.
     */
    #holdRefusal(hash: string, error: unknown, now: number): void {
        if (error instanceof Refused && error.kind !== 'not_yet_valid') {
            const until = now + Math.min(this.#keep, this.#keepRefused) * 1000;
            hold(this.#refused, hash, { says: error, at: now, until }, Introspector.MOST_REFUSED);
        }
    }

    /** Where it asks and what it asks for, and nothing that was answered. */
    toJSON(): object {
        return {
            // A token may be written into the query of an endpoint.
            endpoint: SecretText.of(this.#endpoint).withoutCredentials(),
            clientId: this.#client.id ?? null,
            issuer: this.#issuer ?? null,
            audiences: this.#audiences,
            prefixes: this.#prefixes,
            kept: this.#kept.size,
            refused: this.#refused.size,
        };
    }
}

inspectedAs(Introspector, 'Introspector', (one) => one.toJSON());

/** What `request` is answered with `send`, or `unanswered` where nothing answers. */
async function answered(send: Send, request: HttpRequest): Promise<HttpResponse> {
    try {
        return await send(request);
    } catch {
        throw new Failure('unanswered');
    }
}
