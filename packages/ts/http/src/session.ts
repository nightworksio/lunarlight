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
//
// A session signed in to again is a new one. The cookies the sign-in before it set are let go from
// the jar first, so the new sign-in does not carry the id the service refused, and a service that
// keeps the id a sign-in arrives with cannot bind the new sign-in to it: whoever learnt that id, or
// planted it, holds nothing. Every cookie that then rides as the session is one the new sign-in set.
//
// A token a session rides in goes where its cookies go, and no further. It is bound as it is read
// (`Secret.boundTo`) to the host it was read from: the sign-in's, or the host whose answer first
// handed it, or the hosts the caller names for a service that spans several (`forHosts`). A request
// a flow asks for at another host carries it all the same, so `misdirected` names the token and no
// client sends the request: a flow that follows a URL a service gave it fails loudly, where one sent
// bare would read as a session expired. A handed token is taken from those hosts alone: an answer
// from another that refuses a request, as one handing a session does, is the flow's.

import { Bound, Secret, SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';

import { agreed } from './base.ts';
import { type Flow, type HttpRequest, type Step, replacing } from './flow.ts';
import type { Jar } from './jar.ts';
import type { SetCookie } from './cookie.ts';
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
    | {
          readonly at: 'signing in';
          readonly signIn: HttpRequest;
          readonly pending: HttpRequest;
          readonly again: boolean;
      }
    | {
          readonly at: 'sending';
          readonly request: HttpRequest;
          readonly opened: object;
          readonly again: boolean;
      };

/**
 * What carries a session: the jar's cookies alone, or a header as well, whose value is read from the
 * answer that opens it, from the header of the same name or by `read`.
 */
type Carrying =
    | { readonly by: 'cookies' }
    | { readonly by: 'header'; readonly header: string; readonly read: Reader | undefined };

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
    #carrying: Carrying;
    #refused: number;
    /** The hosts its token is carried to and taken from, where the caller names them. */
    #hosts: Bound | undefined;
    /**
     * The host whose answer opened the session: where it is handed and the caller named no hosts,
     * the one its token is taken from and carried to, forgotten or not, as a token is taken from it
     * alone once it is.
     */
    #home: string | undefined;
    /** The header the session is carried in and its value, where it is carried in one. */
    #token: readonly [string, SecretText] | undefined;
    /**
     * Whether it was opened and not refused since: a session signed in to is opened before a
     * request is sent where it is not.
     */
    #open = false;
    /**
     * Which opening it is at, a new one each time it is opened, so a flow refused for a session that
     * another flow opened again in the meantime sends its request again carrying that one, and does
     * not open it once more.
     */
    #opened: object = {};
    /**
     * The cookies the sign-in that opened it set, which the jar kept: the session's id, let go when
     * it is signed in to again.
     */
    #signed: readonly SetCookie[] = [];

    private constructor(
        jar: Jar,
        signIn: HttpRequest | undefined,
        refused: number,
        carrying: Carrying,
    ) {
        this.#jar = jar;
        this.#signIn = signIn;
        this.#refused = refused;
        this.#carrying = carrying;
    }

    /**
     * A session signed in to by `signIn`, a request sent before the first request and again once
     * one is refused with `SIGNED_OUT`, carried in the cookies its answer sets, which `jar` keeps.
     * The request is the caller's, and carries whatever signs in: a form's body sealed with the
     * password, or an `Authorization` header.
     */
    static signingIn(jar: Jar, signIn: HttpRequest): Session {
        return new Session(jar, signIn, SIGNED_OUT, { by: 'cookies' });
    }

    /**
     * A session the service hands in the header `header` of an answer that refuses a request with
     * `HANDED`, carried in the same header; the first request is sent with none, as no session is
     * known before the service names one. Every cookie the service sets is kept in `jar` and
     * carried as well.
     */
    static handed(jar: Jar, header: string): Session {
        return new Session(jar, undefined, HANDED, { by: 'header', header, read: undefined });
    }

    /**
     * The session carried in the header `header`, read from the same header of the answer that
     * opens it, and no longer in cookies alone.
     */
    carriedIn(header: string): this {
        this.#carrying = { by: 'header', header, read: undefined };
        return this;
    }

    /**
     * The session carried in the header `header`, read from the answer that opens it by `read`: a
     * token a sign-in answers with in its body, written as the header is sent, such as `Bearer` and
     * the token.
     */
    readBy(header: string, read: Reader): this {
        this.#carrying = { by: 'header', header, read };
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
     * The session's token carried to the hosts of `hosts` alone, and a handed one taken from them
     * alone, in place of the host it was signed in to at or first handed by: for a service that
     * answers at several, such as an API and the host it uploads to.
     *
     * The hosts are matched exactly, as `hosts` holds them. A token read over plain `http` is carried
     * over it to them too, as it came in the clear already; one read over `https` goes over `https`
     * alone where `hosts` does not say otherwise. The jar's cookies go where the jar sends them,
     * whatever the hosts.
     */
    forHosts(hosts: Bound): this {
        this.#hosts = hosts;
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
     * a session it knows to be spent.
     *
     * Its token goes, and the cookies its sign-in set are let go from the jar, whatever value a later
     * answer gave them: neither the next sign-in nor any request after it carries the session it
     * replaces. Every other cookie is the jar's to clear. The host a handed session is taken from
     * stays: it is a session with one service.
     */
    forget(): void {
        this.#token = undefined;
        this.#open = false;
        const signed = this.#signed;
        this.#signed = [];
        const url = this.#signIn?.url.expose();
        if (url !== undefined) {
            for (const cookie of signed) {
                this.#jar.letGo(url, cookie);
            }
        }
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
            carried: this.#carrying.by === 'cookies' ? 'cookies' : this.#carrying.header,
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
                state = { at: 'signing in', signIn, pending: request, again };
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
                        const kept = this.#keep(was.signIn, response);
                        if (!succeeded(response)) {
                            throw new SessionError('refused', response.status);
                        }
                        this.#openedBy(response, kept, was.signIn.url);
                        return { act: 'send', request: sending(was.pending, was.again) };
                    }
                    case 'sending': {
                        this.#keep(was.request, response);
                        // A refusal from a host the session's token is not for says nothing of the
                        // session: it is the flow's.
                        if (
                            response.status !== this.#refused ||
                            was.again ||
                            !this.#takesFrom(was.request.url)
                        ) {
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
                        this.#openedBy(response, [], was.request.url);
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
        const token = this.#token;
        if (token !== undefined) {
            carried = replacing(carried, ...token);
        }
        return carried;
    }

    /** Every cookie `response` sets kept for the URL `request` was sent to, and those the jar kept. */
    #keep(request: HttpRequest, response: HttpResponse): SetCookie[] {
        const url = request.url.expose();
        return cookiesSetBy(response).filter((cookie) => {
            try {
                this.#jar.set(url, cookie);
                return true;
            } catch {
                return false;
            }
        });
    }

    /**
     * The session `response`, to a request sent to `from`, opens, kept: the token it holds, read as
     * the session is carried and bound to the session's hosts, or a cookie the jar kept where it
     * rides in cookies. `kept` are the cookies of it the jar kept: those a sign-in set, and none where
     * a refusal hands the session.
     *
     * @throws {SessionError} of kind `unopened` where it holds none, or a token from an answer whose
     * host is none every reader finds, which could be bound to nowhere it could go
     */
    #openedBy(response: HttpResponse, kept: readonly SetCookie[], from: SecretText): void {
        const carrying = this.#carrying;
        const place = agreed(from.expose());
        if (carrying.by === 'cookies') {
            if (kept.length === 0) {
                throw new SessionError('unopened', response.status);
            }
            this.#token = undefined;
        } else {
            const { header, read } = carrying;
            const token = read === undefined ? secretHeader(response, header) : read(response);
            const bound = token === undefined ? undefined : this.#bind(token, place);
            if (bound === undefined) {
                throw new SessionError('unopened', response.status);
            }
            this.#token = [header, bound];
        }
        this.#home = place?.[1];
        this.#open = true;
        this.#opened = {};
        this.#signed = kept;
    }

    /**
     * `token` bound to the session's hosts, read from an answer from `place`: carried over plain
     * `http` too where it came over it. Nothing where the session has no hosts yet and `place` is
     * none every reader finds, as a token bound to nothing could go nowhere.
     */
    #bind(token: SecretText, place: ReturnType<typeof agreed>): SecretText | undefined {
        const home = this.#homes() ?? (place === undefined ? undefined : hostsOf(place[1]));
        if (home === undefined) {
            return undefined;
        }
        const plain = place !== undefined && place[0] !== 'https';
        return SecretText.of(token.whole().boundTo(plain ? home.overPlain() : home));
    }

    /**
     * The hosts the session's token goes to and is taken from: those the caller named, or the host
     * of the sign-in, or the host whose answer handed it; nothing where a handed session was never
     * opened, or the sign-in's URL has no host every reader finds.
     */
    #homes(): Bound | undefined {
        if (this.#hosts !== undefined) {
            return this.#hosts;
        }
        const host =
            this.#signIn === undefined ? this.#home : agreed(this.#signIn.url.expose())?.[1];
        return host === undefined ? undefined : hostsOf(host);
    }

    /**
     * Whether the session is taken from an answer to a request sent to `url`: always where it rides
     * in cookies, which the jar holds to where they go, and otherwise where `url`'s host is one of
     * the session's, or a handed session was never opened.
     */
    #takesFrom(url: SecretText): boolean {
        if (this.#carrying.by === 'cookies') {
            return true;
        }
        const home = this.#homes();
        if (home === undefined) {
            return true;
        }
        const host = agreed(url.expose())?.[1];
        return host !== undefined && home.admits(host, true);
    }
}

inspectedAs(Session, 'Session', (session) => session.toJSON());

/**
 * The binding to `host`, or nothing where it is none a binding holds, as the Rust crate's
 * `Bound::new` refuses one.
 */
function hostsOf(host: string): Bound | undefined {
    try {
        return Bound.of([host]);
    } catch {
        return undefined;
    }
}

/** The value of the header `name` of `response`, held as a secret, where it was sent. */
function secretHeader(response: HttpResponse, name: string): SecretText | undefined {
    const value = headerOf(response, name);
    return value === undefined ? undefined : SecretText.of(Secret.of(value));
}
