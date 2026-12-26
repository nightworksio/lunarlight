// One request of a revision with no session, answered by itself.

import {
    Document,
    NewValue,
    RPC_FAILURES,
    RPC_METHOD_NOT_FOUND,
    type RpcFailure,
    type RpcId,
    RpcInvalid,
    type RpcRequest,
    rpcRequests,
} from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Outcome } from './content.ts';
import type { Mirrored } from './http/mirrored.ts';
import {
    CLIENT_CAPABILITIES,
    DISCOVER,
    HEADER_MISMATCH,
    PROMPTS_GET,
    PROTOCOL_VERSION,
    RESOURCES_READ,
    TOOLS_CALL,
    UNSUPPORTED_VERSION,
} from './method.ts';
import { objectOf, saidOf } from './read.ts';
import { Refusal, failureOf, invalidParams } from './refusal.ts';
import { type Revision, revisionNamed, stateless } from './revision.ts';
import type { Server } from './server.ts';
import { type Ask, type Called, paramsOf, resulted, shownOf, wantedOf } from './session/calls.ts';
import { discovered, spoken } from './session/lists.ts';
import { type Mark, usable } from './session/mark.ts';
import { Report, failed, replied } from './session/replied.ts';
import { readBy, sought } from './session/sought.ts';
import { Reply } from './session.ts';

/**
 * What a post of one request comes to: `passed`, where it is a notification, which is answered with
 * nothing, and none that a server of this revision acts on; `reply`, where it is answered at once,
 * with the status its answer has over HTTP, `200` with a result, `404` for a method the server does
 * not have, and `400` for any other refusal; or `ask`, where it asks the application.
 */
export type Opened =
    | { readonly kind: 'passed' }
    | { readonly kind: 'reply'; readonly status: number; readonly reply: Reply }
    | { readonly kind: 'ask'; readonly exchange: Exchange };

/** Each method whose request names what it is of, and the parameter that names it. */
const NAMING: ReadonlyMap<string, string> = new Map([
    [TOOLS_CALL, 'name'],
    [PROMPTS_GET, 'name'],
    [RESOURCES_READ, 'uri'],
]);

/**
 * One request of `2026-07-28` that asks the application, until it is answered.
 *
 * It holds all there is to hold of the request, so nothing is kept between two of them, and a
 * client that goes away takes it with it: what answers it is dropped, as the protocol has a closed
 * connection cancel a request. Its JSON and what Node's inspector prints say what is asked as an
 * `Asked` does, and never the id.
 */
export class Exchange {
    readonly #revision: Revision;
    readonly #id: Mark;
    readonly #ask: Ask;
    readonly #report: Report;

    private constructor(revision: Revision, id: Mark, called: Called) {
        this.#revision = revision;
        this.#id = id;
        this.#ask = called.ask;
        this.#report = new Report(called.tag);
    }

    /**
     * What `message`, the body of a post whose headers say `mirrored`, comes to for `server`.
     *
     * Nothing a client sends is an error here: what cannot be read, what states no revision or one
     * this server does not speak, what its headers do not agree with and what the server does not
     * have are each answered with the reply the protocol names for it.
     */
    static open(server: Server, mirrored: Mirrored, message: string): Opened {
        const document = readBy(server, message);
        if (!(document instanceof Document)) {
            return refused(null, document);
        }
        const read = rpcRequests(document);
        if (!('one' in read)) {
            return refused(null, RPC_FAILURES.invalidRequest);
        }
        const request = read.one;
        if (request instanceof RpcInvalid || request.version !== '2.0') {
            const named = usable(request.id) ? request.id : null;
            return refused(named, RPC_FAILURES.invalidRequest);
        }
        const { id } = request;
        if (id === undefined) {
            return { kind: 'passed' };
        }
        if (!usable(id)) {
            return refused(null, RPC_FAILURES.invalidRequest);
        }
        try {
            const revision = stated(mirrored, request);
            const called =
                request.method === DISCOVER
                    ? discovered(server, revision)
                    : sought(server, revision, request, message);
            if (typeof called !== 'string') {
                return { kind: 'ask', exchange: new Exchange(revision, id, called) };
            }
            return { kind: 'reply', status: 200, reply: new Reply(replied(id, () => called)) };
        } catch (error) {
            return refused(id, failureOf(error));
        }
    }

    /** What is asked, with the client's own words: they are read, and are not for a log. */
    ask(): Ask {
        return this.#ask;
    }

    /**
     * Whether the client asked to be told how far the request has come, so a progress reported for
     * it is written.
     */
    wantsProgress(): boolean {
        return this.#report.wanted();
    }

    /**
     * The notification that the request has come as far as `progress`, of `total` where that is
     * known, with `message` said of it: an event of the stream the request is answered with, before
     * its answer. None where the client did not ask to be told.
     *
     * @throws {McpError} `bad_progress` as `Session.progress` has it
     */
    progress(progress: number, total?: number, message?: string): string | undefined {
        return this.#report.come(progress, total, message);
    }

    /**
     * The message that answers the request with `outcome`, whose status is `200` whatever it says.
     *
     * @throws {McpError} as `Session.answer`, but that no ticket is asked for
     */
    answer(server: Server, outcome: Outcome): string {
        const wanted = wantedOf(this.#ask);
        return replied(this.#id, () => resulted(server, this.#revision, wanted, outcome));
    }

    /** The revision, and what is asked as an `Asked` shows it. */
    toJSON(): Readonly<Record<string, string | number | boolean>> {
        return {
            revision: this.#revision,
            wantsProgress: this.wantsProgress(),
            ...shownOf(this.#ask),
        };
    }
}

inspectedAs(Exchange, 'Exchange', (one) => one.toJSON());

/**
 * The revision `request` states, where this server answers it by itself, the request says what its
 * client can do, and its headers say what it says.
 *
 * @throws {Refusal} where one of these does not hold
 */
function stated(mirrored: Mirrored, request: RpcRequest): Revision {
    const params = paramsOf(request);
    const meta = objectOf(params, '_meta');
    const version = saidOf(meta, PROTOCOL_VERSION) ?? invalidParams();
    if (objectOf(meta, CLIENT_CAPABILITIES) === undefined) {
        invalidParams();
    }
    if (mirrored.version() !== version) {
        mismatched();
    }
    const revision = revisionNamed(version);
    if (revision === undefined || !stateless(revision)) {
        throw new Refusal({
            code: UNSUPPORTED_VERSION,
            message: 'Unsupported protocol version',
            data: NewValue.object([
                ['supported', spoken()],
                ['requested', NewValue.string(version)],
            ]),
        });
    }
    const naming = NAMING.get(request.method);
    const name = naming === undefined ? undefined : saidOf(params, naming);
    if (mirrored.method() !== request.method || (name !== undefined && mirrored.name() !== name)) {
        mismatched();
    }
    return revision;
}

/** Refuses a request whose headers do not say what its body says. */
function mismatched(): never {
    throw new Refusal({ code: HEADER_MISMATCH, message: 'Header mismatch' });
}

/**
 * The answer to the request named `id`, refused as `failure` says before the application was asked.
 */
function refused(id: RpcId, failure: RpcFailure): Opened {
    const status = failure.code === RPC_METHOD_NOT_FOUND ? 404 : 400;
    return { kind: 'reply', status, reply: new Reply(failed(id, failure)) };
}
