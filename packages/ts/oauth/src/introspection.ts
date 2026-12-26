// An opaque access token, asked after at its issuer (RFC 7662).

import type { Clock } from '@nightworksio/lunarlight-clock';
import { Digest, MOST_COMPACT_BYTES } from '@nightworksio/lunarlight-crypto';
import type { HttpRequest, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { Secret, inspectedAs } from '@nightworksio/lunarlight-secret';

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
     * {@link Introspector.LONGEST}. With none, the issuer is asked each time.
     */
    readonly keep?: number;
    /**
     * Whether the endpoint may be plain `http` to any host, for a network the caller trusts that
     * serves no TLS, since the token and the client's proof can be read on the way.
     */
    readonly allowingHttp?: boolean;
}

/** An answer that let a token through, and from when until when it is taken, in milliseconds since 1970. */
interface Kept {
    readonly says: AccessToken;
    readonly at: number;
    readonly until: number;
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
 * most {@link Introspector.MOST_KEPT} are, the oldest let go of first. A refusal is not kept: whoever
 * makes tokens up would push out the answers that serve.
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

    readonly #endpoint: string;
    readonly #client: Client;
    readonly #sending: Sending;
    readonly #issuer: string | undefined;
    readonly #audiences: readonly string[];
    readonly #leeway: number;
    readonly #keep: number;
    /** What was answered, by the SHA-256 of the token, the oldest first. */
    readonly #kept = new Map<string, Kept>();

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
            allowingHttp = false,
        }: Asking = {},
    ) {
        if (!(leeway >= 0 && keep >= 0)) {
            throw new RangeError('the times a token is held to are not negative');
        }
        this.#endpoint = secure(endpoint, false, allowingHttp);
        this.#client = client;
        this.#sending = allowingHttp ? Sending.DEFAULT.allowingHttp() : Sending.DEFAULT;
        this.#issuer = issuer;
        this.#audiences = [...audiences];
        this.#leeway = leeway;
        this.#keep = Math.min(keep, Introspector.LONGEST);
    }

    /**
     * The access token `presented`, where its issuer says it is one the API accepts, at the time
     * `clock` reads: from a kept answer, or asked after with `send`. `presented` is what the
     * request's `Authorization` carries after `Bearer`.
     *
     * It is rejected with a {@link Refused}: `malformed` where it is no bearer token, or longer than
     * 16 KiB, and nobody is asked after it; `inactive`; `bound` and `wrong_type` where the answer's
     * `token_type` is `DPoP` or any other than `Bearer`; `wrong_issuer`, `wrong_audience`, `expired`
     * and `not_yet_valid`. It is `unchecked` where the issuer did not answer, refused the API's own
     * credentials or answered with another status than success, or answered what RFC 7662 does not
     * write.
     */
    async check(send: Send, clock: Clock, presented: string): Promise<AccessToken> {
        if (presented.length > MOST_COMPACT_BYTES || !sendable(presented)) {
            throw new Refused('malformed');
        }
        const hash = Digest.of(presented).hex();
        const asked = clock.now().getTime();
        const kept = this.#kept.get(hash);
        if (kept !== undefined && kept.at <= asked && asked < kept.until) {
            return kept.says;
        }
        try {
            const response = await answered(send, this.#asking(presented));
            const now = clock.now().getTime();
            const says = this.#read(response, now);
            this.#hold(hash, says, now);
            return says;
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
        const type = text(root, 'token_type')?.toLowerCase() ?? 'bearer';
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
        // Written anew, it is the youngest.
        this.#kept.delete(hash);
        const [oldest] = this.#kept.keys();
        if (oldest !== undefined && this.#kept.size >= Introspector.MOST_KEPT) {
            this.#kept.delete(oldest);
        }
        const until = Math.min(
            now + this.#keep * 1000,
            says.expires?.getTime() ?? Number.POSITIVE_INFINITY,
        );
        this.#kept.set(hash, { says, at: now, until });
    }

    /** Where it asks and what it asks for, and nothing that was answered. */
    toJSON(): object {
        return {
            endpoint: this.#endpoint,
            clientId: this.#client.id ?? null,
            issuer: this.#issuer ?? null,
            audiences: this.#audiences,
            kept: this.#kept.size,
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
