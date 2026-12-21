import { type Document, JsonNumber, type Node } from './document.ts';
import { NewValue } from './new.ts';
/** The version of JSON-RPC an envelope is written in. */
export type RpcVersion = '1.0' | '2.0';
/**
 * What a call is named by, which its answer repeats: a string, a number as it is written, or
 * `null`. A number is kept as it is written, so `1` and `1.0` are two ids.
 */
export type RpcId = string | JsonNumber | null;
/** The parameters of a call: by position, or by name, an object's members in their order. */
export type RpcParams = {
    readonly positional: readonly NewValue[];
} | {
    readonly named: readonly (readonly [string, NewValue])[];
};
/** A call of a method, as a client writes one: a notification where it has no id. */
export interface RpcCall {
    readonly version: RpcVersion;
    readonly method: string;
    readonly params?: RpcParams;
    readonly id?: RpcId;
}
/** The code of a text that is no JSON. */
export declare const RPC_PARSE_ERROR = -32700;
/** The code of a request that is no JSON-RPC request. */
export declare const RPC_INVALID_REQUEST = -32600;
/** The code of a method the server does not have. */
export declare const RPC_METHOD_NOT_FOUND = -32601;
/** The code of parameters the method does not take. */
export declare const RPC_INVALID_PARAMS = -32602;
/** The code of an error within the server. */
export declare const RPC_INTERNAL_ERROR = -32603;
/** Why a call failed, as a server answers it: a code, a message, and anything more as `data`. */
export interface RpcFailure {
    /**
     * A whole number within ±(2⁵³ − 1), as the Rust crate's is an `i64` and its readers read a
     * code: {@link rpcReply} throws a `RangeError` for any other, such as `NaN`, `1.5` or `1e21`,
     * which it would write as no JSON, or as a code no reader takes.
     */
    readonly code: number;
    readonly message: string;
    readonly data?: NewValue;
}
/** The failures the specification names, with its messages. */
export declare const RPC_FAILURES: Readonly<Record<'parseError' | 'invalidRequest' | 'methodNotFound' | 'invalidParams' | 'internalError', RpcFailure>>;
/** A server's answer to a call: what it gave, or why it failed. */
export type RpcReply = {
    readonly version: RpcVersion;
    readonly id: RpcId;
    readonly result: NewValue;
} | {
    readonly version: RpcVersion;
    readonly id: RpcId;
    readonly error: RpcFailure;
};
/** Whether a call of `version` named `id` is answered with nothing. */
export declare function isNotification(version: RpcVersion, id: RpcId | undefined): boolean;
/**
 * The call as compact JSON, as the Rust crate's `Call::compact` writes it: `jsonrpc` in 2.0,
 * `method`, `params` and `id`. In 2.0 a call with no parameters or no id leaves the member out; in
 * 1.0 it writes `[]` and `null`, since every call of 1.0 has both.
 */
export declare function rpcCall(call: RpcCall): string;
/**
 * The reply as compact JSON, as the Rust crate's `Reply::compact` writes it: in 2.0 `jsonrpc`, then
 * `result` or `error`, then `id`; in 1.0 `result` and `error`, the one that does not hold `null`,
 * then `id`.
 *
 * @throws {RangeError} where the error's code is not a whole number within ±(2⁵³ − 1)
 */
export declare function rpcReply(reply: RpcReply): string;
/**
 * The calls or the replies `written`, each as {@link rpcCall} or {@link rpcReply} wrote it, as one
 * batch, in their order; nothing where there are none, since an empty array is no batch.
 */
export declare function rpcBatch(written: readonly string[]): string | undefined;
/**
 * What makes an envelope no JSON-RPC one, by the name it has in every language: `not_an_object`,
 * `repeated` for a key twice, `version`, `method`, `params`, `id`, `outcome` for an answer that is
 * not a result or an error alone, `error` for an error of 2.0 without an integer code and a string
 * message, and `empty` for a batch of nothing.
 */
export type RpcFlaw = 'not_an_object' | 'repeated' | 'version' | 'method' | 'params' | 'id' | 'outcome' | 'error' | 'empty';
/**
 * An envelope that is no JSON-RPC one: its flaw as its `reason`, the byte of the text it is at, the
 * version a reply to it is written in, and its id where one was read before the flaw was found.
 */
export declare class RpcInvalid {
    readonly reason: RpcFlaw;
    readonly at: number;
    readonly version: RpcVersion;
    readonly id: RpcId | undefined;
    /** @internal */
    constructor(reason: RpcFlaw, at: number, version: RpcVersion, id: RpcId | undefined);
    /** The reply a server answers it with: `Invalid Request`, to its id, or to `null`. */
    reply(): string;
}
/** A call a server received; its parameters are the document's own value, an array or an object. */
export interface RpcRequest {
    readonly version: RpcVersion;
    readonly method: string;
    readonly params: Node | undefined;
    readonly id: RpcId | undefined;
    /** Whether it is answered with nothing: no id, or, in 1.0, the id `null`. */
    readonly notification: boolean;
}
/**
 * Why a call failed, as an answer says it: in 2.0 an integer code within ±(2⁵³ − 1) and a string
 * message; 1.0 names no shape, so either may be missing, and the whole error is `node`.
 */
export interface RpcFault {
    readonly code: number | undefined;
    readonly message: string | undefined;
    readonly data: Node | undefined;
    readonly node: Node;
}
/** An answer a client received: the call's result, `null` among them, or its fault. */
export type RpcAnswer = {
    readonly version: RpcVersion;
    readonly id: RpcId | undefined;
    readonly result: Node;
} | {
    readonly version: RpcVersion;
    readonly id: RpcId | undefined;
    readonly fault: RpcFault;
};
/** One envelope, or a batch of them, each read on its own. */
export type RpcBatched<T> = {
    readonly one: T;
} | {
    readonly batch: readonly T[];
};
/**
 * The calls a server received in `document`, one or a batch, as the Rust crate's `rpc::requests`
 * reads them. An empty array is one invalid envelope, `empty`, answered with one reply.
 */
export declare function rpcRequests(document: Document): RpcBatched<RpcRequest | RpcInvalid>;
/** The answers a client received in `document`, one or a batch, as `rpc::answers` reads them. */
export declare function rpcAnswers(document: Document): RpcBatched<RpcAnswer | RpcInvalid>;
