// Tokens that end, renewed before they do.
//
// An `Api` holds the token it was made with, and so does every `Repository` it names. A GitHub
// App's installation token lasts an hour, so a service that runs longer asks for a new one before
// the old one ends. Nothing here sends a request, so the token is not asked for in a flow: a
// `Renewing` sender stands between the flows and the one that sends their requests, asks its
// `Tokens` for a token where the one it holds is near its end, and writes it on each request to
// the API, each forge's own way.
//
// A `Fixed` token is the simple case: lent once, ending never. A GitHub App's is an
// `InstallationTokens`, which makes each by the app's private key.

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
import { Asking } from '@nightworksio/lunarlight-shared';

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
    /** Whether it was asked for because the forge refused the one before. */
    readonly instead: boolean;
    /** Whether the forge took it once. */
    taken: boolean;
}

/** The status a forge refuses a token with. */
const UNAUTHORIZED = 401;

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
 * it is handed on, so a token bound to other hosts is sent nowhere.
 *
 * The source is asked once however many requests need a token at once: each waits for what it is
 * answered, a refusal too.
 *
 * A forge may refuse a token before it was to end, as it does one revoked, with `401`. So a request
 * answered so asks the source for a new token and is sent once more with it, a write too, and never
 * a third time: what it is answered then is its answer.
 *
 * That a write refused so did nothing is taken from what `401` means: the request was not applied, as
 * it lacks credentials that are good (RFC 9110, section 15.5.2). It is not something a forge says of
 * each answer, and a proxy in between could answer `401` of its own once the forge did what was
 * asked. Behind one that does, a write may be made twice.
 *
 * Where the
 * source lends the same token again, or none, the first answer is. A token asked for so and refused
 * itself, before the forge took it once, is not asked for again: the refusal is not of the token,
 * and a source that makes one each time would make them without end.
 *
 * Its JSON shows no token.
 */
export class Renewing {
    readonly #send: Send;
    readonly #tokens: Tokens;
    readonly #clock: Now;
    readonly #forge: Forge;
    readonly #origin: string;
    readonly #before: number;
    #held: Held | undefined;
    /** What the source is being asked, where it is. */
    readonly #asking = new Asking<Held>();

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
        // An API is made at a base `Base.new` takes, so it has an origin.
        const origin = Base.new(api.base(), 'allowed').origin();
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
     * Forgets the token it holds, so the next request asks for a new one: for a caller that revoked
     * it itself.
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
        const held = await this.#lent().catch((error: unknown): never => {
            const said = `no token was lent for it: ${String(error)}`;
            throw new HttpError('unconnected', request.url, said);
        });
        const response = await this.#sent(request, held, sending);
        if (response.status !== UNAUTHORIZED) {
            return response;
        }
        const another = await this.#instead(held);
        return another === undefined ? response : this.#sent(request, another, sending);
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
        return !own && originOf(request.url.expose()) === this.#origin;
    }

    /** What `request` is answered with `held` written on it, and whether the forge took that. */
    async #sent(request: HttpRequest, held: Held, sending?: Sending): Promise<HttpResponse> {
        const sent = this.#written(request, held);
        const fault = unsendable(sent);
        if (fault !== undefined) {
            throw fault;
        }
        const response = await this.#send(sent, sending);
        held.taken ||= response.status !== UNAUTHORIZED;
        return response;
    }

    /**
     * The token a request is sent with: the one held, or a new one where that is near its end, there
     * is none, or it is `refused`, the one the forge refused.
     */
    async #lent(refused?: Held): Promise<Held> {
        for (;;) {
            const held = this.#fresh();
            if (held !== undefined && held !== refused) {
                return held;
            }
            if (!this.#asking.under) {
                return this.#asking.begin(() => this.#asked(refused !== undefined));
            }
            const lent = await this.#asking.ended();
            if (lent !== undefined) {
                return lent.value;
            }
        }
    }

    /** What the source lends, held from then on; where it lends none, none is. */
    async #asked(instead: boolean): Promise<Held> {
        this.#held = undefined;
        const lent = await this.#tokens.token();
        const { job, secret } = lent.token();
        const credential = Credential.of(secret);
        const held = { job, credential, ends: lent.ends(), instead, taken: false };
        this.#held = held;
        return held;
    }

    /**
     * The token to send a request once more with, where the forge refused it with `held`: another
     * than that, or nothing where there is none.
     */
    async #instead(held: Held): Promise<Held | undefined> {
        if (held.instead && !held.taken) {
            return undefined;
        }
        const another = await this.#lent(held).catch(() => undefined);
        const same =
            another?.job === held.job &&
            another.credential.secret().sameAs(held.credential.secret());
        return same ? undefined : another;
    }

    /** `request` with the token `held` written on it, as its forge takes one. */
    #written(request: HttpRequest, held: Held): HttpRequest {
        const { job, credential } = held;
        if (job && this.#forge === 'gitlab') {
            return replacing(request, 'JOB-TOKEN', credential.value());
        }
        const scheme = this.#forge === 'forgejo' ? 'token' : 'Bearer';
        return replacing(request, 'Authorization', credential.under(scheme));
    }
}
