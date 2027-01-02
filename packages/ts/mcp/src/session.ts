// A session: the messages of one client, read one at a time, and what each is answered with.

import { append, byteLength } from '@nightworksio/lunarlight-shared';
import {
    Document,
    NewValue,
    type Node,
    RPC_FAILURES,
    RPC_INTERNAL_ERROR,
    RpcInvalid,
    type RpcRequest,
    rpcBatch,
    rpcCall,
    rpcReply,
    rpcRequests,
} from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Outcome } from './content.ts';
import { McpError } from './error.ts';
import {
    BUSY,
    CANCELLED,
    DISCOVER,
    INITIALIZE,
    INITIALIZED,
    PING,
    PROMPTS_CHANGED,
    RESOURCES_CHANGED,
    TOOLS_CHANGED,
} from './method.ts';
import { member, objectOf, saidOf } from './read.ts';
import { Refusal, failureOf, invalidParams } from './refusal.ts';
import { GREETED, type Revision, batches, negotiate, stateless } from './revision.ts';
import type { Server } from './server.ts';
import { alone, states } from './session/alone.ts';
import {
    type Ask,
    type Called,
    type Wanted,
    paramsOf,
    resulted,
    shownOf,
    wantedOf,
} from './session/calls.ts';
import { greeting } from './session/lists.ts';
import { type Mark, keyOf, markOf, usable } from './session/mark.ts';
import { Report, failed, replied, unrequested } from './session/replied.ts';
import { readBy, sought } from './session/sought.ts';
import { zipped } from './wire.ts';

export type { Ask };

/**
 * How far a session has come: `new`, where no `initialize` was answered, and only that and `ping`
 * are; `greeted`, where `initialize` was answered and the client has not said it is ready; and
 * `ready`, where the client said it is, so it is told of what changes.
 */
export type Phase = 'new' | 'greeted' | 'ready';

/**
 * A list a server keeps, which may change while a session is open; `resources` has their templates
 * too.
 */
export type List = 'tools' | 'resources' | 'prompts';

/** The notification that says each list changed. */
const CHANGED: Readonly<Record<List, string>> = {
    tools: TOOLS_CHANGED,
    resources: RESOURCES_CHANGED,
    prompts: PROMPTS_CHANGED,
};

/** Every list. */
export const LISTS: readonly List[] = Object.keys(CHANGED) as List[];

/**
 * A message to write to the client, as compact JSON on one line. Its JSON and what Node's inspector
 * prints say how long it is, never what it says.
 */
export class Reply {
    readonly kind = 'reply';
    readonly #message: string;

    /** @internal */
    constructor(message: string) {
        this.#message = message;
    }

    /** The message, to write. */
    message(): string {
        return this.#message;
    }

    /** How many bytes the message is. */
    toJSON(): { readonly kind: string; readonly bytes: number } {
        return { kind: this.kind, bytes: byteLength(this.#message) };
    }
}

inspectedAs(Reply, 'Reply', (one) => one.toJSON());

/**
 * A question to the application, and the ticket its answer is given by. Its JSON and what Node's
 * inspector prints say the kind of question and the name the server gave what is asked for, and how
 * long the client's words are, never what they say: arguments may hold a credential.
 */
export class Asked {
    readonly kind = 'ask';
    /** The ticket the answer is given by, which a session counts up from one. */
    readonly ticket: number;
    /**
     * Whether the client asked to be told how far the request has come, so a progress reported for
     * it is written.
     */
    readonly wantsProgress: boolean;
    readonly #ask: Ask;

    /** @internal */
    constructor(ticket: number, ask: Ask, wantsProgress: boolean) {
        this.ticket = ticket;
        this.#ask = ask;
        this.wantsProgress = wantsProgress;
    }

    /** What is asked, with the client's own words: they are read, and are not for a log. */
    ask(): Ask {
        return this.#ask;
    }

    /**
     * The ticket, what is asked for by the server's name for it, and how long the client's words
     * are.
     */
    toJSON(): Readonly<Record<string, string | number | boolean>> {
        const { kind, ticket, wantsProgress } = this;
        return { kind, ticket, wantsProgress, ...shownOf(this.#ask) };
    }
}

inspectedAs(Asked, 'Asked', (one) => one.toJSON());

/**
 * The client wants no answer to the question of this ticket any more: the application stops, and
 * the session takes no answer to it.
 */
export interface Cancelled {
    readonly kind: 'cancelled';
    readonly ticket: number;
}

/** What a session answers a message with, to be carried out in order. */
export type Step = Reply | Asked | Cancelled;

/** The replies of a batch, kept until each of its requests is answered. */
interface Batch {
    readonly replies: string[];
    /** Whether every message of it was read: it is written no sooner. */
    whole: boolean;
}

/** A request the application was asked for and has not answered. */
interface Pending {
    readonly ticket: number;
    /** The revision its answer is written in. */
    readonly revision: Revision;
    readonly id: Mark;
    readonly wanted: Wanted;
    /** How far it has come, and whether the client is told. */
    readonly report: Report;
    /** The batch its reply is written in, where it came in one. */
    readonly batch: Batch | undefined;
}

/** A question to the application, and the request it is held as until it is answered. */
interface Question {
    readonly pending: Pending;
    readonly ask: Ask;
}

/**
 * The messages of one client, read one at a time.
 *
 * A session holds how far it has come, the revision it speaks, and the requests the application has
 * not answered. It holds no server: each call is handed the server as it is then, so an application
 * whose lists change hands over a new one. Its JSON and what Node's inspector prints say how far it
 * has come and how many requests it holds, never an id or an argument of one.
 *
 * `Session.onLines` is one for a transport that has no headers, and also answers a client of
 * `2026-07-28`, which begins none.
 */
export class Session {
    /** Whether a request that states its own revision is answered by itself. */
    #alone = false;
    #phase: Phase = 'new';
    #revision: Revision = GREETED;
    /** The number of the next ticket or batch. */
    #next = 1;
    readonly #pending: Pending[] = [];

    /**
     * A session no client has begun, on a transport of lines and no headers: a program's standard
     * input and output, or a socket.
     *
     * It serves clients of every revision, and both kinds at once. An `initialize` begins a session
     * as in any other. A request that states its own revision in its `_meta`, as each of
     * `2026-07-28` does, is answered by itself, before a session was begun or after, and so is
     * `server/discover`, by which a client finds out what a server speaks. Each is held, cancelled
     * and told of as a session's request is.
     *
     * Before `initialize`, a request that states no revision is refused as invalid parameters, and
     * `ping` is answered.
     *
     * Behind HTTP a request that states its revision says it in its headers too, which an
     * `Exchange` holds it to. So a session there is one of `new Session()`.
     */
    static onLines(): Session {
        const session = new Session();
        session.#alone = true;
        return session;
    }

    /**
     * A session taken up where another process left it: in `phase`, and speaking `revision`. It
     * holds none of the requests the other held.
     *
     * A session never speaks a revision that has none, so one of those is taken as `GREETED`.
     */
    static resumed(revision: Revision, phase: Phase): Session {
        const session = new Session();
        session.#revision = stateless(revision) ? GREETED : revision;
        session.#phase = phase;
        return session;
    }

    /** How far it has come. */
    phase(): Phase {
        return this.#phase;
    }

    /**
     * The revision it speaks: the one settled on once it was greeted, and before, the newest
     * that has sessions. A request that states its own is answered in that.
     */
    revision(): Revision {
        return this.#revision;
    }

    /** How many requests the application has not answered. */
    pending(): number {
        return this.#pending.length;
    }

    /**
     * What `message`, one message a client sent, is answered with: the steps to carry out, in
     * order, and none for a notification.
     *
     * Nothing a client sends is an error here. A message that cannot be read, that the protocol
     * does not allow, or that asks for what the server does not have is answered with the reply the
     * protocol names for it, and the session goes on.
     */
    receive(server: Server, message: string): Step[] {
        const document = readBy(server, message);
        if (!(document instanceof Document)) {
            return [new Reply(failed(null, document))];
        }
        const root = document.root();
        const read = rpcRequests(document);
        const steps: Step[] = [];
        if ('one' in read) {
            return written(steps, this.#one(server, message, root, read.one, undefined, steps));
        }
        const taken = this.#phase !== 'new' && batches(this.#revision);
        if (!taken || read.batch.length > server.limits().mostBatch()) {
            return [new Reply(failed(null, RPC_FAILURES.invalidRequest))];
        }
        // A batch takes a number as a ticket does.
        this.#number();
        const batch: Batch = { replies: [], whole: false };
        for (const [node, one] of zipped(root.children, read.batch)) {
            append(batch.replies, taking(this.#one(server, message, node, one, batch, steps)));
        }
        // The batch is written once each of its requests is answered, which is at once where
        // none asked the application.
        batch.whole = true;
        return written(steps, this.#settled(batch, undefined));
    }

    /**
     * Answers the question of `ticket` with `outcome`, and gives the message to write to the
     * client: none where the request came in a batch that has others open, which is written with
     * the last of them.
     *
     * @throws {McpError} `unasked` where the ticket names no open question; `mismatched` where the
     * outcome is of another kind than the question; `unsupported` where it holds what the
     * request's revision has no form for; `bad_structured` where what a tool gave is no JSON object
     * within the limits; and `off_schema` where it does not meet the tool's output schema. The
     * question stays open after each, to be answered again.
     */
    answer(server: Server, ticket: number, outcome: Outcome): string | undefined {
        const index = this.#pending.findIndex((held) => held.ticket === ticket);
        const pending = this.#pending[index];
        if (pending === undefined) {
            throw new McpError('unasked');
        }
        const { id, revision, wanted } = pending;
        const reply = replied(id, () => resulted(server, revision, wanted, outcome));
        this.#pending.splice(index, 1);
        return this.#settled(pending.batch, reply);
    }

    /**
     * The notification that `list` of `server` changed, where the client is to be told: it said it
     * is ready, and the server said in its greeting that its lists change.
     */
    listChanged(server: Server, list: List): string | undefined {
        const told = this.#phase === 'ready' && server.changes();
        return told ? rpcCall({ version: '2.0', method: CHANGED[list] }) : undefined;
    }

    /**
     * The notification that the request of `ticket` has come as far as `progress`, of `total` where
     * that is known, with `message` said of it. None where the client did not ask to be told.
     *
     * @throws {McpError} `unasked` where the ticket names no open question, and `bad_progress`
     * where `progress` or `total` is no finite number, or `progress` is not above the last reported
     * for the request, as the protocol has it rise
     */
    progress(
        ticket: number,
        progress: number,
        total?: number,
        message?: string,
    ): string | undefined {
        const pending = this.#pending.find((held) => held.ticket === ticket);
        if (pending === undefined) {
            throw new McpError('unasked');
        }
        return pending.report.come(progress, total, message);
    }

    /** How far it has come, the revision it speaks, and how many requests it holds. */
    toJSON(): { readonly phase: Phase; readonly revision: Revision; readonly pending: number } {
        return { phase: this.#phase, revision: this.#revision, pending: this.#pending.length };
    }

    /**
     * What one envelope is answered with at once, where it is answered with a reply; a question it
     * asks is added to `steps`.
     */
    #one(
        server: Server,
        message: string,
        node: Node,
        read: RpcRequest | RpcInvalid,
        batch: Batch | undefined,
        steps: Step[],
    ): string | undefined {
        if (read instanceof RpcInvalid) {
            // A reply to a request this server never sent is passed over, as answering it would
            // start an exchange of errors.
            return isReply(node) ? undefined : unrequested(read.id);
        }
        // The protocol is JSON-RPC 2.0: an envelope of 1.0 is no request of it, and no
        // notification either.
        if (read.version !== '2.0') {
            return read.notification ? undefined : unrequested(read.id);
        }
        const { id } = read;
        if (id === undefined) {
            this.#notified(read, steps);
            return undefined;
        }
        // An id is a string or an integer and never null, and not that of a request still open.
        if (!usable(id)) {
            return failed(null, RPC_FAILURES.invalidRequest);
        }
        if (this.#pending.some((held) => keyOf(held.id) === keyOf(id))) {
            return failed(id, RPC_FAILURES.invalidRequest);
        }
        try {
            const done = this.#requested(server, message, read, id, batch);
            if (typeof done === 'string') {
                return rpcReply({ version: '2.0', id, result: NewValue.raw(done) });
            }
            this.#pending.push(done.pending);
            steps.push(new Asked(done.pending.ticket, done.ask, done.pending.report.wanted()));
            return undefined;
        } catch (error) {
            return failed(id, failureOf(error));
        }
    }

    /** What the request `request`, named by `id`, comes to: a result, or a question. */
    #requested(
        server: Server,
        message: string,
        request: RpcRequest,
        id: Mark,
        batch: Batch | undefined,
    ): string | Question {
        const name = request.method;
        if (name === INITIALIZE) {
            return this.#initialize(server, request);
        }
        const byItself = this.#isAlone(request);
        if (!byItself && name === PING) {
            return '{}';
        }
        // The revisions that state themselves have no batches.
        if (byItself ? batch !== undefined : this.#phase === 'new') {
            throw new Refusal(RPC_FAILURES.invalidRequest);
        }
        const [revision, called] = byItself
            ? alone(server, undefined, request, message)
            : [this.#revision, sought(server, this.#revision, request, message)];
        return typeof called === 'string' ? called : this.#ask(server, revision, called, id, batch);
    }

    /**
     * Whether `request` is answered by itself, and not as one of a session: it states its revision,
     * or is of a method no session has, or no session was begun that it could be of.
     */
    #isAlone(request: RpcRequest): boolean {
        const name = request.method;
        const unbegun = this.#phase === 'new' && name !== PING;
        return this.#alone && (unbegun || name === DISCOVER || states(request.params));
    }

    /**
     * The answer to `initialize`: the revision settled on, what the server offers and who it is. It
     * is answered once, and a client that says neither which revision it speaks nor who it is, is
     * refused.
     */
    #initialize(server: Server, request: RpcRequest): string {
        if (this.#phase !== 'new') {
            throw new Refusal(RPC_FAILURES.invalidRequest);
        }
        const params = paramsOf(request);
        const asked = saidOf(params, 'protocolVersion') ?? invalidParams();
        const client = objectOf(params, 'clientInfo');
        const known =
            saidOf(client, 'name') !== undefined &&
            saidOf(client, 'version') !== undefined &&
            objectOf(params, 'capabilities') !== undefined;
        if (!known) {
            invalidParams();
        }
        this.#revision = negotiate(asked);
        this.#phase = 'greeted';
        return greeting(server, this.#revision);
    }

    /**
     * Takes the notification `request`, which is answered with nothing. One this server does not
     * know is passed over.
     */
    #notified(request: RpcRequest, steps: Step[]): void {
        if (request.method === INITIALIZED && this.#phase === 'greeted') {
            this.#phase = 'ready';
        }
        if (request.method === CANCELLED) {
            this.#cancelled(request, steps);
        }
    }

    /**
     * Takes a cancellation: the request it names is answered no more, and the application is told
     * to stop. One that names no request this session holds is passed over, as the protocol says,
     * since a cancellation and an answer may cross.
     */
    #cancelled(request: RpcRequest, steps: Step[]): void {
        const named = markOf(member(request.params, 'requestId'));
        const index = this.#pending.findIndex(
            (held) => named !== undefined && keyOf(held.id) === keyOf(named),
        );
        const pending = this.#pending[index];
        if (pending === undefined) {
            return;
        }
        this.#pending.splice(index, 1);
        append(steps, [
            { kind: 'cancelled', ticket: pending.ticket },
            ...written([], this.#settled(pending.batch, undefined)),
        ]);
    }

    /**
     * The question `called` asks in `revision`, held until the application answers it, where the
     * session has room for one more.
     */
    #ask(
        server: Server,
        revision: Revision,
        called: Called,
        id: Mark,
        batch: Batch | undefined,
    ): Question {
        if (this.#pending.length >= server.limits().mostPending()) {
            // From `2026-07-28` on the protocol has no server use a code of its own where `BUSY`
            // is.
            const code = stateless(revision) ? RPC_INTERNAL_ERROR : BUSY;
            throw new Refusal({ code, message: 'Too many requests in flight' });
        }
        const { ask, tag } = called;
        const pending: Pending = {
            ticket: this.#number(),
            revision,
            id,
            wanted: wantedOf(ask),
            report: new Report(tag),
            batch,
        };
        return { pending, ask };
    }

    /** The next number, for a ticket or a batch. */
    #number(): number {
        const taken = this.#next;
        this.#next = taken + 1;
        return taken;
    }

    /**
     * What is to be written once a request of `batch` is done with, with `reply` where it was
     * answered: the reply itself outside a batch, and within one the whole batch once every message
     * of it was read and none of its requests is open, or nothing where none of them was answered
     * with a reply.
     */
    #settled(batch: Batch | undefined, reply: string | undefined): string | undefined {
        if (batch === undefined) {
            return reply;
        }
        append(batch.replies, taking(reply));
        const open = !batch.whole || this.#pending.some((held) => held.batch === batch);
        return open ? undefined : rpcBatch(batch.replies);
    }
}

inspectedAs(Session, 'Session', (one) => one.toJSON());

/** `reply` alone, where there is one. */
function taking(reply: string | undefined): string[] {
    return reply === undefined ? [] : [reply];
}

/** `steps`, with `reply` to write after them where there is one. */
function written(steps: Step[], reply: string | undefined): Step[] {
    return [...steps, ...taking(reply).map((message) => new Reply(message))];
}

/** Whether `node` is a reply: an object with a `result` or an `error` and no `method`. */
function isReply(node: Node): boolean {
    const has = (name: string): boolean => member(node, name) !== undefined;
    return !has('method') && (has('result') || has('error'));
}
