// The replies to a request by its id, and how far one has come as its client is told of it.

import {
    NewValue,
    RPC_FAILURES,
    type RpcFailure,
    type RpcId,
    number,
    rpcCall,
    rpcReply,
} from '@nightworksio/lunarlight-json';
import { append } from '@nightworksio/lunarlight-shared';

import { McpError } from '../error.ts';
import { PROGRESS } from '../method.ts';
import { failureOf } from '../refusal.ts';
import { type Members, said } from '../written.ts';
import { type Mark, usable } from './mark.ts';

/** The reply that the request named `id` failed as `failure` says. */
export function failed(id: RpcId, failure: RpcFailure): string {
    return rpcReply({ version: '2.0', id, error: failure });
}

/**
 * The reply to an envelope that is no request of the protocol, by its id where that is one the
 * protocol takes.
 */
export function unrequested(id: RpcId | undefined): string {
    return failed(usable(id) ? id : null, RPC_FAILURES.invalidRequest);
}

/**
 * The reply to the request named `id`, whose result is what `write` gives, or whose failure is what
 * it refuses with.
 */
export function replied(id: Mark, write: () => string): string {
    try {
        return rpcReply({ version: '2.0', id, result: NewValue.raw(write()) });
    } catch (error) {
        return failed(id, failureOf(error));
    }
}

/** How far a request has come, as its client is told of it. */
export class Report {
    /** The mark the client wants it told by, where it wants to be. */
    readonly #tag: Mark | undefined;
    /** The last progress reported, which the next is above: below every number before the first. */
    #last = -Infinity;

    /** Nothing reported yet, to be told by `tag` where there is one. */
    constructor(tag: Mark | undefined) {
        this.#tag = tag;
    }

    /** Whether the client wants to be told. */
    wanted(): boolean {
        return this.#tag !== undefined;
    }

    /**
     * The notification that the request has come as far as `progress`, of `total` where that is
     * known, with `message` said of it. None where the client did not ask to be told.
     *
     * @throws {McpError} `bad_progress` where `progress` or `total` is no finite number, or
     * `progress` is not above the last reported, as the protocol has it rise
     */
    come(progress: number, total?: number, message?: string): string | undefined {
        const came = finite(progress);
        const of = total === undefined ? undefined : finite(total);
        if (progress <= this.#last) {
            throw new McpError('bad_progress');
        }
        this.#last = progress;
        if (this.#tag === undefined) {
            return undefined;
        }
        const named: Members = [
            ['progressToken', marked(this.#tag)],
            ['progress', NewValue.number(came)],
        ];
        if (of !== undefined) {
            named.push(['total', NewValue.number(of)]);
        }
        append(named, said('message', message));
        return rpcCall({ version: '2.0', method: PROGRESS, params: { named } });
    }
}

/** `value` as JSON writes a number, where it is a finite one. */
function finite(value: number): string {
    const text = number(value);
    if (text === undefined) {
        throw new McpError('bad_progress');
    }
    return text;
}

/** `mark` as a value to write. */
function marked(mark: Mark): NewValue {
    return typeof mark === 'string' ? NewValue.string(mark) : NewValue.number(mark.written);
}
