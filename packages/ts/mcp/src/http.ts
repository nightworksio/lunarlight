// The streamable HTTP transport: what a request is taken as, what it is answered with, and what a
// stream keeps to be resumed.
//
// One endpoint takes `POST`, `GET` and `DELETE`. A client posts each message, and is answered with
// JSON or with a stream of events; it may listen for what the server says unasked with `GET`,
// resume a stream it lost by the id of the last event it saw, and end its session with `DELETE`.
// Nothing here listens or holds a session: a `Gate` judges a request by its method and its headers,
// and a `Stream` is a value the application keeps.
//
// From `2026-07-28` on the endpoint takes a `POST` alone, and there is no session and no resuming:
// each request says its revision in its headers and in its body, and `exchangeOf` tells such a post
// from one of a session's, so one endpoint serves both.

import { trimmedWhite } from '@nightworksio/lunarlight-bytes';
import {
    type Headers,
    type HttpRequest,
    JSON_TYPE,
    MediaType,
    header,
    headerValues,
} from '@nightworksio/lunarlight-http';
import {
    type Document,
    RPC_INVALID_REQUEST,
    RpcInvalid,
    parse,
    rpcReply,
    rpcRequests,
} from '@nightworksio/lunarlight-json';
import { SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';
import { Frame, Reconnect } from '@nightworksio/lunarlight-sse';

import { McpError, saysOf } from './error.ts';
import { EventId, SessionId } from './http/id.ts';
import { Mirrored } from './http/mirrored.ts';
import { Limits } from './limits.ts';
import { INITIALIZE, PROTOCOL_VERSION } from './method.ts';
import { member, objectOf } from './read.ts';
import { ASSUMED, type Revision, revisionHeld } from './revision.ts';

export { EventId, MOST_SESSION_ID, SessionId } from './http/id.ts';
export { METHOD_HEADER, Mirrored, NAME_HEADER, VERSION_HEADER } from './http/mirrored.ts';
export { Stream, retry } from './http/stream.ts';

/** The header that names a session. A header's name is read in any case. */
export const SESSION_HEADER = 'Mcp-Session-Id';

/** The media type of a stream of events. */
export const EVENT_STREAM = 'text/event-stream';

/**
 * What a request names: its session, and the revision it says it speaks. Its JSON and what Node's
 * inspector prints show the session's id as a redaction.
 */
export class Named {
    readonly #held: SessionId | undefined;
    readonly #revision: Revision | undefined;
    readonly #mirrored: Mirrored;

    /** @internal */
    constructor(
        session: SessionId | undefined,
        revision: Revision | undefined,
        mirrored: Mirrored,
    ) {
        this.#held = session;
        this.#revision = revision;
        this.#mirrored = mirrored;
    }

    /**
     * What the request's headers say of its body.
     *
     * @internal
     */
    mirrored(): Mirrored {
        return this.#mirrored;
    }

    /** The session the request names, where it names one. */
    session(): SessionId | undefined {
        return this.#held;
    }

    /**
     * The session the request names, for a request that has to name one: every one but the
     * `initialize` that begins it.
     *
     * @throws {McpError} `no_session` where it names none
     */
    required(): SessionId {
        if (this.#held === undefined) {
            throw new McpError('no_session');
        }
        return this.#held;
    }

    /** The revision the request says it speaks, where it says. */
    stated(): Revision | undefined {
        return this.#revision;
    }

    /**
     * The revision the request speaks: the one it says, and otherwise the one the protocol has a
     * server assume, the last that had no header for it.
     */
    revision(): Revision {
        return this.#revision ?? ASSUMED;
    }

    /** Whether it names a session, and the revision it says it speaks. */
    toJSON(): { readonly named: boolean; readonly stated: Revision | undefined } {
        return { named: this.#held !== undefined, stated: this.#revision };
    }
}

inspectedAs(Named, 'Named', (one) => one.toJSON());

/**
 * What a request is taken as: `post`, a message posted, whose body goes to the session it names, or
 * begins one where it is an `initialize` and names none; `exchange`, a message posted that says it
 * speaks a revision with no session, or one this server does not know, which an `Exchange` answers
 * by itself; `listen`, a stream to listen on for what
 * the server says unasked, or, with `resume`, the last event the client saw, the stream that event
 * is of, from the event after it; or `end`, the end of the session the request names.
 */
export type Entry =
    | { readonly kind: 'post'; readonly named: Named }
    | { readonly kind: 'exchange'; readonly mirrored: Mirrored }
    | { readonly kind: 'listen'; readonly named: Named; readonly resume: EventId | undefined }
    | { readonly kind: 'end'; readonly named: Named };

/**
 * What a request is answered with: its status, its headers, each value a `SecretText`, so a session
 * id is not shown where the answer is printed, and its body, a text.
 */
export interface Answer {
    readonly status: number;
    readonly headers: HttpRequest['headers'];
    readonly body: string;
}

/** What a request of each method the endpoint takes has to accept. */
const ACCEPTED: ReadonlyMap<string, readonly string[]> = new Map([
    ['POST', [EVENT_STREAM, JSON_TYPE]],
    ['GET', [EVENT_STREAM]],
    ['DELETE', []],
]);

/**
 * What judges a request before its body is read.
 *
 * A browser sends an `Origin` with what a page makes it send, so a server on a user's own machine
 * that takes any origin can be driven by any page the user visits. A gate takes a request with no
 * `Origin`, as a client that is no browser sends, and one whose origin it was given.
 */
export class Gate {
    readonly #origins: ReadonlySet<string>;
    readonly #stateless: boolean;

    /**
     * A gate that takes a request of each of `origins`, written as a browser sends one,
     * `https://app.example`, and holds sessions unless it is `stateless`: none and holding them,
     * where nothing is given.
     */
    constructor(origins?: readonly string[], stateless = false) {
        this.#origins = new Set(origins);
        this.#stateless = stateless;
    }

    /** The same, taking a request of the origin `origin` as well. */
    origin(origin: string): Gate {
        return new Gate([...this.#origins, origin], this.#stateless);
    }

    /**
     * The same, holding no sessions: a session id is neither given nor read, and there is nothing
     * to listen on or to end.
     */
    stateless(): Gate {
        return new Gate([...this.#origins], true);
    }

    /**
     * What the request of `method`, in upper case, with `headers` is taken as.
     *
     * @throws {McpError} the first of these that holds, each with the status it is answered with:
     * `origin` for an origin the gate was not given; `method` for a method the endpoint does not
     * take; `not_acceptable` where a `POST` does not accept both JSON and a stream of events, or a
     * `GET` not a stream; `bad_version` for a revision header that names none of a session's, but on a
     * `POST`, which an exchange answers;
     * `bad_session` for a session id not written as one; `no_session` where a `GET` or a `DELETE`
     * names no session; and `bad_event_id` for a `Last-Event-ID` that is none of a stream's
     */
    judge(method: string, headers: Headers): Entry {
        const origin = header(headers, 'origin');
        if (origin !== undefined && !this.#origins.has(origin)) {
            throw new McpError('origin');
        }
        const accepted = ACCEPTED.get(method);
        if (accepted === undefined || (this.#stateless && method !== 'POST')) {
            throw new McpError('method');
        }
        if (!accepted.every((media) => accepts(headers, media))) {
            throw new McpError('not_acceptable');
        }
        const mirrored = Mirrored.of(headers);
        const stated = mirrored.version();
        const revision = stated === undefined ? undefined : revisionHeld(stated);
        if (stated !== undefined && revision === undefined) {
            if (method === 'POST') {
                return { kind: 'exchange', mirrored };
            }
            throw new McpError('bad_version');
        }
        const id = this.#stateless ? undefined : header(headers, SESSION_HEADER);
        const session = id === undefined ? undefined : SessionId.read(id);
        const named = new Named(session, revision, mirrored);
        if (method === 'POST') {
            return { kind: 'post', named };
        }
        named.required();
        if (method === 'DELETE') {
            return { kind: 'end', named };
        }
        const last = header(headers, Reconnect.HEADER);
        return {
            kind: 'listen',
            named,
            resume: last === undefined ? undefined : EventId.read(last),
        };
    }

    /**
     * The answer to a request refused as `error`: its status, `400` where the reason has none of
     * its own, the methods the endpoint takes where the method was refused, and a JSON-RPC error
     * that names no request and says the reason.
     */
    refused(error: McpError): Answer {
        const allowed = this.#stateless ? 'POST' : 'GET, POST, DELETE';
        const failure = { code: RPC_INVALID_REQUEST, message: saysOf(error.kind) };
        return {
            status: error.status ?? 400,
            headers: [
                ...typed(JSON_TYPE, undefined),
                ...(error.kind === 'method' ? [['Allow', SecretText.of(allowed)] as const] : []),
            ],
            body: rpcReply({ version: '2.0', id: null, error: failure }),
        };
    }
}

/**
 * Whether the `Accept` of `headers` takes the media type `wanted`: by its name, by the wildcard of
 * its kind, or by the wildcard of all, and not at a weight of zero, which is how a client says it
 * does not.
 */
function accepts(headers: Headers, wanted: string): boolean {
    const [kind] = wanted.split('/');
    return headerValues(headers, 'accept')
        .flatMap((value) => value.split(','))
        .flatMap((part) => MediaType.parse(trimmedWhite(part)) ?? [])
        .some((media) => {
            const essence = media.essence();
            const weight = media.parameter('q');
            const refused = weight !== undefined && /^0[0.]*$/.test(weight);
            const named =
                essence === wanted ||
                essence === '*/*' ||
                (media.subtype() === '*' && media.type() === kind);
            return named && !refused;
        });
}

/**
 * The headers of an answer of the media type `media`, with the session `session` named where one
 * is.
 */
function typed(media: string, session: SessionId | undefined): (readonly [string, SecretText])[] {
    const named = session === undefined ? [] : [[SESSION_HEADER, session.header()] as const];
    return [['Content-Type', SecretText.of(media)], ...named];
}

/**
 * Whether `body` begins a session: it is one request, `initialize`, and no batch. Such a request
 * names no session, and its answer names the one it began.
 */
export function begins(body: string, limits: Limits = new Limits()): boolean {
    const document = readWithin(body, limits);
    const read = document === undefined ? undefined : rpcRequests(document);
    return (
        read !== undefined &&
        'one' in read &&
        !(read.one instanceof RpcInvalid) &&
        read.one.method === INITIALIZE &&
        read.one.id !== undefined
    );
}

/**
 * What the headers of the post `entry` say of the request in `body`, where that is one an
 * `Exchange` answers: its headers say so, or its body states its own revision, in its `_meta`,
 * which no request of a session does. Nothing where it is a session's, or no post at all.
 */
export function exchangeOf(
    entry: Entry,
    body: string,
    limits: Limits = new Limits(),
): Mirrored | undefined {
    if (entry.kind === 'exchange') {
        return entry.mirrored;
    }
    if (entry.kind !== 'post') {
        return undefined;
    }
    const meta = objectOf(objectOf(readWithin(body, limits)?.root(), 'params'), '_meta');
    return member(meta, PROTOCOL_VERSION) === undefined ? undefined : entry.named.mirrored();
}

/** `body` read as JSON within `limits`, or nothing where it is none. */
function readWithin(body: string, limits: Limits): Document | undefined {
    try {
        return parse(body, limits.json());
    } catch {
        return undefined;
    }
}

/** The answer to a post that needs none: notifications alone, or replies. */
export function accepted(): Answer {
    return { status: 202, headers: [], body: '' };
}

/**
 * The answer to a post as JSON: `reply`, the one message a session wrote for it, with `session`
 * named where the post began one.
 */
export function answered(reply: string, session?: SessionId): Answer {
    return { status: 200, headers: typed(JSON_TYPE, session), body: reply };
}

/**
 * The answer to a post as JSON that an exchange wrote at once: `reply`, with the status the
 * protocol has for it.
 */
export function replied(status: number, reply: string): Answer {
    return { status, headers: typed(JSON_TYPE, undefined), body: reply };
}

/**
 * `message` as an event of the stream an exchange is answered with, which has no id, as such a
 * stream is not resumed.
 */
export function event(message: string): string {
    return Frame.message(message).write();
}

/**
 * The headers of an answer that is a stream of events, with `session` named where the post began
 * one. No cache keeps a stream, and no proxy that heeds `X-Accel-Buffering` holds its events back.
 */
export function streaming(session?: SessionId): HttpRequest['headers'] {
    return [
        ...typed(EVENT_STREAM, session),
        ['Cache-Control', SecretText.of('no-cache')],
        ['X-Accel-Buffering', SecretText.of('no')],
    ];
}

/** The answer to the end of a session. */
export function ended(): Answer {
    return { status: 200, headers: [], body: '' };
}
