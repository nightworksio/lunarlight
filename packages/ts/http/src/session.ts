// A session a service opens, kept and carried on every request, and opened again once the service
// refuses a request for it, as the Rust crate's `session` keeps one.
//
// A service that is not asked with a credential on every request opens a session instead, in one
// of two ways. Some are signed in to by a request of their own, and answer it with a cookie or a
// token that later requests carry, until it expires and a request is refused with `401`: the
// client signs in once more and sends the request again. Others hand the session in a header of
// the answer that refuses a request for want of it, a `409` that names a new session id: the
// client keeps it and sends the request again carrying it. A `Session` keeps either, with every
// cookie the service sets in its `Jar`, and `signed` wraps a `Flow` so that each request it asks
// for carries the session, and one refused for it is sent once more after the session is opened
// again. It sends nothing itself, so it runs on any client, as any flow does.

import { Secret, SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';

import { type Flow, type HttpRequest, type Step, replacing } from './flow.ts';
import type { Jar } from './jar.ts';
import { type HttpResponse, cookiesSetBy, headerOf, succeeded } from './response.ts';

/**
 * The status a service refuses a request with where the session it carried was signed in to and is
 * no longer good: RFC 9110's `401 Unauthorized` (section 15.5.2).
 */
export const SIGNED_OUT = 401;

/**
 * The status a service refuses a request with where it hands a new session in a header of the
 * answer: `409 Conflict` (RFC 9110, section 15.5.10), which says the request's state is not the
 * service's.
 */
export const HANDED = 409;

/**
 * What reads the session from the answer that opens it, where it is not in a header of its own: a
 * token in the body of a sign-in's answer, written as the header that carries it is sent, or
 * nothing where the answer holds none.
 */
export type Reader = (response: HttpResponse) => SecretText | undefined;

/** Why a session could not be opened, with a name the same in every language. */
export type SessionKind = 'refused' | 'unopened';

const SAYS: Readonly<Record<SessionKind, string>> = {
    refused: 'the service refused to sign in',
    unopened: 'the service opened no session',
};

/**
 * Why a session could not be opened, and the status of the answer that opened none. It holds
 * nothing of the answer beside its status: a sign-in refused may say why in words that name the
 * account.
 */
export class SessionError extends Error {
    override readonly name = 'SessionError';
    /** The kind's name, the same in every language. */
    readonly kind: SessionKind;
    /** The status of the answer that opened no session. */
    readonly status: number;

    /** @internal */
    constructor(kind: SessionKind, status: number) {
        super(`${SAYS[kind]}: it answered ${String(status)}`);
        this.kind = kind;
        this.status = status;
    }
}

/** Where a flow wrapped by a session is. */
type State =
    | { readonly at: 'idle' }
    | { readonly at: 'signing in'; readonly pending: HttpRequest; readonly again: boolean }
    | {
          readonly at: 'sending';
          readonly request: HttpRequest;
          readonly opened: number;
          readonly again: boolean;
      };

/**
 * A session with one service, kept for every request sent to it: the cookies its answers set, in a
 * `Jar`, and the token it opened where the session rides in a header, and how it is opened again.
 *
 * One session is shared by every flow that asks the service, and one opened by any of them is
 * carried by all. It shows no cookie and no token where it is printed: each is held privately, and
 * as a secret.
 */
export class Session {
    readonly #jar: Jar;
    /** The request that signs in, or nothing where the answer that refuses a request hands it. */
    readonly #signIn: HttpRequest | undefined;
    #carrying: 'cookies' | 'header' | Reader;
    /** The header the session rides in, where it rides in one. */
    #header = '';
    #refused: number;
    /** The session carried in a header, where it is carried in one. */
    #token: SecretText | undefined;
    /**
     * Whether it was opened and not refused since: a session signed in to is opened before a
     * request is sent where it is not.
     */
    #open = false;
    /**
     * Counts each time it was opened, so a flow refused for a session that another flow opened
     * again in the meantime sends its request again carrying that one, and does not open it once more.
     */
    #opened = 0;

    private constructor(jar: Jar, signIn: HttpRequest | undefined, refused: number) {
        this.#jar = jar;
        this.#signIn = signIn;
        this.#refused = refused;
        this.#carrying = signIn === undefined ? 'header' : 'cookies';
    }

    /**
     * A session signed in to by `signIn`, a request sent before the first request and again once
     * one is refused with `SIGNED_OUT`, carried in the cookies its answer sets, which `jar` keeps.
     * The request is the caller's, and carries whatever signs in: a form's body sealed with the
     * password, or an `Authorization` header.
     */
    static signingIn(jar: Jar, signIn: HttpRequest): Session {
        return new Session(jar, signIn, SIGNED_OUT);
    }

    /**
     * A session the service hands in the header `header` of an answer that refuses a request with
     * `HANDED`, carried in the same header; the first request is sent with none, as no session is
     * known before the service names one. Every cookie the service sets is kept in `jar` and
     * carried as well.
     */
    static handed(jar: Jar, header: string): Session {
        const session = new Session(jar, undefined, HANDED);
        session.#header = header;
        return session;
    }

    /**
     * The session carried in the header `header`, read from the same header of the answer that
     * opens it, and no longer in cookies alone.
     */
    carriedIn(header: string): this {
        this.#header = header;
        this.#carrying = 'header';
        return this;
    }

    /**
     * The session carried in the header `header`, read from the answer that opens it by `read`: a
     * token a sign-in answers with in its body, written as the header is sent, such as `Bearer` and
     * the token.
     */
    readBy(header: string, read: Reader): this {
        this.#header = header;
        this.#carrying = read;
        return this;
    }

    /**
     * The session taken for refused where a request is answered with `status`, in place of
     * `SIGNED_OUT` for a sign-in or `HANDED` for a session handed in a header: a service that
     * refuses an expired session with `403`, or `419`.
     */
    refusedWith(status: number): this {
        this.#refused = status;
        return this;
    }

    /**
     * The jar that keeps the cookies the service sets: a client that reads one, or signs out by
     * clearing it, reaches it here.
     */
    jar(): Jar {
        return this.#jar;
    }

    /** Whether the session is open: signed in to, or handed, and not refused since. */
    isOpen(): boolean {
        return this.#open;
    }

    /**
     * The session forgotten, so the next request opens it again: a client that signs out, or holds
     * a session it knows to be spent. The jar's cookies are the jar's to clear.
     */
    forget(): void {
        this.#token = undefined;
        this.#open = false;
    }

    /**
     * How it is opened, what carries it, the status taken for refused and whether it is open, and
     * not its token or its cookies: what a log of it shows.
     */
    toJSON(): {
        readonly opening: 'sign in' | 'handed';
        readonly carried: string;
        readonly refused: number;
        readonly open: boolean;
    } {
        return {
            opening: this.#signIn === undefined ? 'handed' : 'sign in',
            carried: this.#carrying === 'cookies' ? 'cookies' : this.#header,
            refused: this.#refused,
            open: this.#open,
        };
    }

    /**
     * `flow`, each request it asks for carrying the session, and sent once more where it is refused
     * for it after the session is opened again.
     *
     * A request is sent again once at most: the answer to the second sending is the flow's,
     * whatever it is, so a session that cannot be opened again is read by the flow as the service's
     * refusal. Where a sign-in is refused, or the answer that opens a session holds none, the
     * flow's `answer` throws a `SessionError`.
     */
    signed<T>(flow: Flow<T>): Flow<T> {
        let state: State = { at: 'idle' };
        const sending = (request: HttpRequest, again: boolean): HttpRequest => {
            state = { at: 'sending', request, opened: this.#opened, again };
            return this.#carry(request);
        };
        const begin = (request: HttpRequest, again: boolean): HttpRequest => {
            const signIn = this.#signIn;
            if (signIn !== undefined && !this.#open) {
                state = { at: 'signing in', pending: request, again };
                return this.#carry(signIn);
            }
            return sending(request, again);
        };
        const passed = (response: HttpResponse): Step<T> => {
            const step = flow.answer(response);
            return step.act === 'send'
                ? { act: 'send', request: begin(step.request, false) }
                : step;
        };
        return {
            start: (): HttpRequest => begin(flow.start(), false),
            answer: (response: HttpResponse): Step<T> => {
                const was = state;
                state = { at: 'idle' };
                switch (was.at) {
                    case 'signing in': {
                        const signIn = this.#signIn;
                        if (signIn === undefined) {
                            // Only a session signed in to signs in.
                            return { act: 'send', request: sending(was.pending, was.again) };
                        }
                        const kept = this.#keep(signIn, response);
                        if (!succeeded(response)) {
                            throw new SessionError('refused', response.status);
                        }
                        this.#openedBy(response, kept);
                        return { act: 'send', request: sending(was.pending, was.again) };
                    }
                    case 'sending': {
                        this.#keep(was.request, response);
                        if (response.status !== this.#refused || was.again) {
                            return passed(response);
                        }
                        if (this.#opened !== was.opened) {
                            // Another flow opened the session again since this request was sent: it
                            // carries that one.
                            return { act: 'send', request: sending(was.request, true) };
                        }
                        if (this.#signIn !== undefined) {
                            this.forget();
                            return { act: 'send', request: begin(was.request, true) };
                        }
                        this.#openedBy(response, false);
                        return { act: 'send', request: sending(was.request, true) };
                    }
                    case 'idle':
                        // An answer to nothing asked for is the flow's to read.
                        return passed(response);
                }
            },
        };
    }

    /**
     * `request` carrying the session: the jar's cookies for its URL, in the place of any `Cookie`
     * it carried, and the token in its header.
     */
    #carry(request: HttpRequest): HttpRequest {
        const cookies = this.#jar.header(request.url.expose());
        let carried = cookies === undefined ? request : replacing(request, 'Cookie', cookies);
        if (this.#carrying !== 'cookies' && this.#token !== undefined) {
            carried = replacing(carried, this.#header, this.#token);
        }
        return carried;
    }

    /** Every cookie `response` sets kept for the URL `request` was sent to, and whether one was. */
    #keep(request: HttpRequest, response: HttpResponse): boolean {
        const set = cookiesSetBy(response).length;
        return set > this.#jar.store(request.url.expose(), response).length;
    }

    /**
     * The session `response` opens, kept: the token it holds, read as the session is carried, or a
     * cookie the jar kept where it rides in cookies, as `kept` says.
     *
     * @throws {SessionError} of kind `unopened` where it holds none
     */
    #openedBy(response: HttpResponse, kept: boolean): void {
        const carrying = this.#carrying;
        let token: SecretText | undefined;
        if (carrying === 'header') {
            const value = headerOf(response, this.#header);
            token = value === undefined ? undefined : SecretText.of(Secret.of(value));
        } else if (carrying !== 'cookies') {
            token = carrying(response);
        }
        if (carrying === 'cookies' ? !kept : token === undefined) {
            throw new SessionError('unopened', response.status);
        }
        this.#token = token;
        this.#open = true;
        this.#opened += 1;
    }
}

inspectedAs(Session, 'Session', (session) => session.toJSON());
