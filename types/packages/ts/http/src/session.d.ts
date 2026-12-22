import { SecretText } from '../../secret/src/index.ts';
import { type Flow, type HttpRequest } from './flow.ts';
import type { Jar } from './jar.ts';
import { type HttpResponse } from './response.ts';
/**
 * The status a service refuses a request with where the session it carried was signed in to and is
 * no longer good: RFC 9110's `401 Unauthorized` (section 15.5.2).
 */
export declare const SIGNED_OUT = 401;
/**
 * The status a service refuses a request with where it hands a new session in a header of the
 * answer: `409 Conflict` (RFC 9110, section 15.5.10), which says the request's state is not the
 * service's.
 */
export declare const HANDED = 409;
/**
 * What reads the session from the answer that opens it, where it is not in a header of its own: a
 * token in the body of a sign-in's answer, written as the header that carries it is sent, or
 * nothing where the answer holds none.
 */
export type Reader = (response: HttpResponse) => SecretText | undefined;
/** Why a session could not be opened, with a name the same in every language. */
export type SessionKind = 'refused' | 'unopened';
/**
 * Why a session could not be opened, and the status of the answer that opened none. It holds
 * nothing of the answer beside its status: a sign-in refused may say why in words that name the
 * account.
 */
export declare class SessionError extends Error {
    readonly name = "SessionError";
    /** The kind's name, the same in every language. */
    readonly kind: SessionKind;
    /** The status of the answer that opened no session. */
    readonly status: number;
    /** @internal */
    constructor(kind: SessionKind, status: number);
}
/**
 * A session with one service, kept for every request sent to it: the cookies its answers set, in a
 * `Jar`, and the token it opened where the session rides in a header, and how it is opened again.
 *
 * One session is shared by every flow that asks the service, and one opened by any of them is
 * carried by all. It shows no cookie and no token where it is printed: each is held privately, and
 * as a secret.
 */
export declare class Session {
    #private;
    private constructor();
    /**
     * A session signed in to by `signIn`, a request sent before the first request and again once
     * one is refused with `SIGNED_OUT`, carried in the cookies its answer sets, which `jar` keeps.
     * The request is the caller's, and carries whatever signs in: a form's body sealed with the
     * password, or an `Authorization` header.
     */
    static signingIn(jar: Jar, signIn: HttpRequest): Session;
    /**
     * A session the service hands in the header `header` of an answer that refuses a request with
     * `HANDED`, carried in the same header; the first request is sent with none, as no session is
     * known before the service names one. Every cookie the service sets is kept in `jar` and
     * carried as well.
     */
    static handed(jar: Jar, header: string): Session;
    /**
     * The session carried in the header `header`, read from the same header of the answer that
     * opens it, and no longer in cookies alone.
     */
    carriedIn(header: string): this;
    /**
     * The session carried in the header `header`, read from the answer that opens it by `read`: a
     * token a sign-in answers with in its body, written as the header is sent, such as `Bearer` and
     * the token.
     */
    readBy(header: string, read: Reader): this;
    /**
     * The session taken for refused where a request is answered with `status`, in place of
     * `SIGNED_OUT` for a sign-in or `HANDED` for a session handed in a header: a service that
     * refuses an expired session with `403`, or `419`.
     */
    refusedWith(status: number): this;
    /**
     * The jar that keeps the cookies the service sets: a client that reads one, or signs out by
     * clearing it, reaches it here.
     */
    jar(): Jar;
    /** Whether the session is open: signed in to, or handed, and not refused since. */
    isOpen(): boolean;
    /**
     * The session forgotten, so the next request opens it again: a client that signs out, or holds
     * a session it knows to be spent.
     *
     * Its token goes, and the cookies its sign-in set are let go from the jar, whatever value a later
     * answer gave them: neither the next sign-in nor any request after it carries the session it
     * replaces. Every other cookie is the jar's to clear.
     */
    forget(): void;
    /**
     * How it is opened, what carries it, the status taken for refused and whether it is open, and
     * not its token or its cookies: what a log of it shows.
     */
    toJSON(): {
        readonly opening: 'sign in' | 'handed';
        readonly carried: string;
        readonly refused: number;
        readonly open: boolean;
    };
    /**
     * `flow`, each request it asks for carrying the session, and sent once more where it is refused
     * for it after the session is opened again.
     *
     * A request is sent again once at most: the answer to the second sending is the flow's,
     * whatever it is, so a session that cannot be opened again is read by the flow as the service's
     * refusal. Where a sign-in is refused, or the answer that opens a session holds none, the
     * flow's `answer` throws a `SessionError`.
     */
    signed<T>(flow: Flow<T>): Flow<T>;
}
