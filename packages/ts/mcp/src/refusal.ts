// A request refused with a failure of JSON-RPC, on its way to the reply that says so.

import { RPC_FAILURES, type RpcFailure } from '@nightworksio/lunarlight-json';

/**
 * A request that is answered with a failure and nothing else: what the reading of one throws, and
 * the session writes as its reply. It leaves the package in no other way.
 */
export class Refusal extends Error {
    override readonly name = 'Refusal';
    /** What the reply says. */
    readonly failure: RpcFailure;

    constructor(failure: RpcFailure) {
        super(failure.message);
        this.failure = failure;
    }
}

/** Refuses a request whose parameters are not what its method takes. */
export function invalidParams(): never {
    throw new Refusal(RPC_FAILURES.invalidParams);
}

/**
 * The failure `error` refuses a request with, where it is a {@link Refusal}; any other is thrown
 * on.
 */
export function failureOf(error: unknown): RpcFailure {
    if (error instanceof Refusal) {
        return error.failure;
    }
    throw error;
}
