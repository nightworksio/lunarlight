// Tokens that end, renewed before they do.
//
// An `Api` holds the token it was made with, and so does every `Repository` it names. A GitHub
// App's installation token lasts an hour, so a service that runs longer asks for a new one before
// the old one ends. Nothing here sends a request, so the token is not asked for in a flow: a
// `Renewing` sender stands between the flows and the one that sends their requests, asks its
// `Tokens` for a token where the one it holds is near its end, and writes it on each request to
// the API, each forge's own way.
//
// A `Fixed` token is the simple case: lent once, ending never.

import {
    Base,
    Credential,
    type HttpRequest,
    HttpError,
    type HttpResponse,
    type Send,
    type Sending,
    headerIn,
    originOf,
    replacing,
    unsendable,
} from '@nightworksio/lunarlight-http';

import type { Api } from './api.ts';
import type { InstallationToken } from './app.ts';
import { type Forge, Token } from './forge.ts';
import type { Moment } from './moment.ts';

/**
 * How long, in seconds, before a token ends a {@link Renewing} sender asks for a new one, where the
 * caller sets no other: a request sent with a token about to end may reach the forge after it
 * ended.
 */
export const RENEWED_BEFORE: number = 5 * 60;

/** The headers a forge takes a token in: a request that carries one has a credential of its own. */
const CREDENTIALS = ['Authorization', 'JOB-TOKEN'] as const;

/** A token a {@link Tokens} source lent: the token, and when it ends where it does. */
export class Lent {
    readonly #token: Token;
    readonly #ends: Moment | undefined;

    private constructor(token: Token, ends: Moment | undefined) {
        this.#token = token;
        this.#ends = ends;
    }

    /** `token`, which ends never: a personal access token, or one whose end the forge does not say. */
    static lasting(token: Token): Lent {
        return new Lent(token, undefined);
    }

    /** `token`, which ends at `ends`. */
    static until(token: Token, ends: Moment): Lent {
        return new Lent(token, ends);
    }

    /** A GitHub App's installation token, sent as an access token until it expires. */
    static installed(installed: InstallationToken): Lent {
        return Lent.until(Token.access(installed.token()), installed.expires());
    }

    /** The token. */
    token(): Token {
        return this.#token;
    }

    /** When it ends, where it does. */
    ends(): Moment | undefined {
        return this.#ends;
    }
}

/**
 * Where the token an API's requests carry comes from: a source a {@link Renewing} sender asks again
 * before the token it lent ends, such as one that asks GitHub for a new installation token.
 */
export interface Tokens {
    /**
     * A token, and when it ends. Where it throws, no token was had, and the request it was asked
     * for is not sent.
     */
    token(): Lent | Promise<Lent>;
}

/** One token, lent as it is and ending never: what an API holds where it is given a token. */
export class Fixed implements Tokens {
    readonly #token: Token;

    /** `token`, lent each time. */
    constructor(token: Token) {
        this.#token = token;
    }

    token(): Lent {
        return Lent.lasting(this.#token);
    }
}

/** What tells the time a token is held to: `now`, as `lunarlight-clock`'s `Clock` tells it. */
export interface Now {
    now(): Date;
}

/** The token a {@link Renewing} sender holds, checked, and when it ends. */
interface Held {
    readonly job: boolean;
    readonly credential: Credential;
    readonly ends: Moment | undefined;
}

/** The whole seconds since 1970 that `moment` is. */
function secondsOf(moment: Moment): number {
    return Number(moment.epochNanoseconds / 1_000_000_000n);
}

/**
 * A sender that writes a token of its {@link Tokens} on each request to an API and sends it through
 * another, asking for a new token before the one it holds ends: `Api.renewing` makes one.
 *
 * The token goes only on a request to the API's origin, its GraphQL API among it, that carries no
 * credential of its own; any other is sent as it is. So a request made with a token of its own, as
 * the revocation of an installation token is made with the token it revokes, keeps it, and no
 * request carries two. A request with the token written on it is checked as `run` checks one before
 * it is handed on, so a token bound to other hosts is sent nowhere. Two requests sent together as a token nears its end may each ask for a new one; the one
 * asked last is kept. Its JSON shows no token.
 */
export class Renewing {
    readonly #send: Send;
    readonly #tokens: Tokens;
    readonly #clock: Now;
    readonly #forge: Forge;
    readonly #origin: string;
    readonly #before: number;
    #held: Held | undefined;

    private constructor(
        forge: Forge,
        origin: string,
        through: readonly [Send, Tokens, Now],
        before: number,
    ) {
        [this.#send, this.#tokens, this.#clock] = through;
        this.#forge = forge;
        this.#origin = origin;
        this.#before = before;
    }

    /**
     * A sender that sends each request through `send` with a token of `tokens` written on it where
     * it goes to the origin of `api`, a new one asked for {@link RENEWED_BEFORE} the one it holds
     * ends by `clock`.
     *
     * @internal
     */
    static of(api: Api, send: Send, tokens: Tokens, clock: Now): Renewing {
        let origin = '';
        try {
            origin = Base.new(api.base(), 'allowed').origin();
        } catch {
            // An API is made at a base, so it has an origin; a sender with none writes no token.
        }
        return new Renewing(api.forge(), origin, [send, tokens, clock], RENEWED_BEFORE);
    }

    /**
     * The same sender, asking for a new token `before` seconds before the one it holds ends, in
     * place of {@link RENEWED_BEFORE}.
     */
    renewedBefore(before: number): Renewing {
        const through = [this.#send, this.#tokens, this.#clock] as const;
        return new Renewing(this.#forge, this.#origin, through, before);
    }

    /**
     * Forgets the token it holds, so the next request asks for a new one: for a caller whose token
     * the forge refused before it was to end, as it does one revoked.
     */
    forget(): void {
        this.#held = undefined;
    }

    /**
     * Sends `request` through the sender it was made with, with the token written on it where it
     * goes to the API's origin.
     *
     * @throws {HttpError} `unconnected` where the source had no token, or lent one no header
     *   carries as it is, and as `unsendable` refuses the request the token is written on, as one
     *   bound to other hosts than the API's: nothing of the request left
     */
    readonly send = async (request: HttpRequest, sending?: Sending): Promise<HttpResponse> => {
        if (!this.#reaches(request)) {
            return this.#send(request, sending);
        }
        const sent = await this.#authorized(request);
        const fault = unsendable(sent);
        if (fault !== undefined) {
            throw fault;
        }
        return this.#send(sent, sending);
    };

    /** Its forge, its origin and how long before a token ends it asks for a new one. */
    toJSON(): { forge: Forge; origin: string; before: number } {
        return { forge: this.#forge, origin: this.#origin, before: this.#before };
    }

    /** The token held, where it does not end within {@link Renewing.renewedBefore} of now. */
    #fresh(): Held | undefined {
        const held = this.#held;
        if (held?.ends === undefined) {
            return held;
        }
        const now = Math.floor(this.#clock.now().getTime() / 1000);
        return secondsOf(held.ends) - now > this.#before ? held : undefined;
    }

    /**
     * Whether `request` goes to the API's origin, where its token may go, and carries no credential
     * of its own, which it is sent with.
     */
    #reaches(request: HttpRequest): boolean {
        const own = CREDENTIALS.some((name) => headerIn(request, name) !== undefined);
        return !own && this.#origin !== '' && originOf(request.url.expose()) === this.#origin;
    }

    /** `request` with the token written on it: the one held, or a new one where that is near its end. */
    async #authorized(request: HttpRequest): Promise<HttpRequest> {
        let held = this.#fresh();
        if (held === undefined) {
            const refused = (error: unknown): HttpError =>
                new HttpError(
                    'unconnected',
                    request.url,
                    `no token was lent for it: ${String(error)}`,
                );
            let lent: Lent;
            let credential: Credential;
            try {
                lent = await this.#tokens.token();
                credential = Credential.of(lent.token().secret);
            } catch (error) {
                throw refused(error);
            }
            held = { job: lent.token().job, credential, ends: lent.ends() };
            this.#held = held;
        }
        const { job, credential } = held;
        if (job && this.#forge === 'gitlab') {
            return replacing(request, 'JOB-TOKEN', credential.value());
        }
        const scheme = this.#forge === 'forgejo' ? 'token' : 'Bearer';
        return replacing(request, 'Authorization', credential.under(scheme));
    }
}
