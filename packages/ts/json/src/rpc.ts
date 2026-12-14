// JSON-RPC, 2.0 and 1.0: a call written and its answer read, and a server's side of both, as the
// Rust crate's `rpc` module writes and reads them.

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
export type RpcParams =
    | { readonly positional: readonly NewValue[] }
    | { readonly named: readonly (readonly [string, NewValue])[] };

/** A call of a method, as a client writes one: a notification where it has no id. */
export interface RpcCall {
    readonly version: RpcVersion;
    readonly method: string;
    readonly params?: RpcParams;
    readonly id?: RpcId;
}

/** The code of a text that is no JSON. */
export const RPC_PARSE_ERROR = -32_700;
/** The code of a request that is no JSON-RPC request. */
export const RPC_INVALID_REQUEST = -32_600;
/** The code of a method the server does not have. */
export const RPC_METHOD_NOT_FOUND = -32_601;
/** The code of parameters the method does not take. */
export const RPC_INVALID_PARAMS = -32_602;
/** The code of an error within the server. */
export const RPC_INTERNAL_ERROR = -32_603;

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
export const RPC_FAILURES: Readonly<
    Record<
        'parseError' | 'invalidRequest' | 'methodNotFound' | 'invalidParams' | 'internalError',
        RpcFailure
    >
> = {
    parseError: { code: RPC_PARSE_ERROR, message: 'Parse error' },
    invalidRequest: { code: RPC_INVALID_REQUEST, message: 'Invalid Request' },
    methodNotFound: { code: RPC_METHOD_NOT_FOUND, message: 'Method not found' },
    invalidParams: { code: RPC_INVALID_PARAMS, message: 'Invalid params' },
    internalError: { code: RPC_INTERNAL_ERROR, message: 'Internal error' },
};

/** A server's answer to a call: what it gave, or why it failed. */
export type RpcReply =
    | { readonly version: RpcVersion; readonly id: RpcId; readonly result: NewValue }
    | { readonly version: RpcVersion; readonly id: RpcId; readonly error: RpcFailure };

/** `id` as a value to write. */
function idValue(id: RpcId): NewValue {
    if (id === null) {
        return NewValue.null();
    }
    return typeof id === 'string' ? NewValue.string(id) : NewValue.number(id.written);
}

/** Whether a call of `version` named `id` is answered with nothing. */
export function isNotification(version: RpcVersion, id: RpcId | undefined): boolean {
    return id === undefined || (version === '1.0' && id === null);
}

/**
 * The call as compact JSON, as the Rust crate's `Call::compact` writes it: `jsonrpc` in 2.0,
 * `method`, `params` and `id`. In 2.0 a call with no parameters or no id leaves the member out; in
 * 1.0 it writes `[]` and `null`, since every call of 1.0 has both.
 */
export function rpcCall(call: RpcCall): string {
    const members: [string, NewValue][] = [];
    if (call.version === '2.0') {
        members.push(['jsonrpc', NewValue.string('2.0')]);
    }
    members.push(['method', NewValue.string(call.method)]);
    if (call.params !== undefined) {
        const params = call.params;
        members.push([
            'params',
            'positional' in params
                ? NewValue.array(params.positional)
                : NewValue.object(params.named),
        ]);
    } else if (call.version === '1.0') {
        members.push(['params', NewValue.array([])]);
    }
    if (call.id !== undefined) {
        members.push(['id', idValue(call.id)]);
    } else if (call.version === '1.0') {
        members.push(['id', NewValue.null()]);
    }
    return NewValue.object(members).compact();
}

/**
 * The reply as compact JSON, as the Rust crate's `Reply::compact` writes it: in 2.0 `jsonrpc`, then
 * `result` or `error`, then `id`; in 1.0 `result` and `error`, the one that does not hold `null`,
 * then `id`.
 *
 * @throws {RangeError} where the error's code is not a whole number within ±(2⁵³ − 1)
 */
export function rpcReply(reply: RpcReply): string {
    let result: NewValue | undefined;
    let error: NewValue | undefined;
    if ('result' in reply) {
        result = reply.result;
    } else {
        const code = reply.error.code;
        if (!Number.isSafeInteger(code)) {
            throw new RangeError(
                `a failure's code is a whole number within ±(2⁵³ − 1), and ${String(code)} is not`,
            );
        }
        const members: [string, NewValue][] = [
            ['code', NewValue.number(String(code))],
            ['message', NewValue.string(reply.error.message)],
        ];
        if (reply.error.data !== undefined) {
            members.push(['data', reply.error.data]);
        }
        error = NewValue.object(members);
    }
    const members: [string, NewValue][] = [];
    if (reply.version === '2.0') {
        members.push(['jsonrpc', NewValue.string('2.0')]);
        if (result !== undefined) {
            members.push(['result', result]);
        }
        if (error !== undefined) {
            members.push(['error', error]);
        }
    } else {
        members.push(['result', result ?? NewValue.null()], ['error', error ?? NewValue.null()]);
    }
    members.push(['id', idValue(reply.id)]);
    return NewValue.object(members).compact();
}

/**
 * The calls or the replies `written`, each as {@link rpcCall} or {@link rpcReply} wrote it, as one
 * batch, in their order; nothing where there are none, since an empty array is no batch.
 */
export function rpcBatch(written: readonly string[]): string | undefined {
    return written.length === 0 ? undefined : `[${written.join(',')}]`;
}

/**
 * What makes an envelope no JSON-RPC one, by the name it has in every language: `not_an_object`,
 * `repeated` for a key twice, `version`, `method`, `params`, `id`, `outcome` for an answer that is
 * not a result or an error alone, `error` for an error of 2.0 without an integer code and a string
 * message, and `empty` for a batch of nothing.
 */
export type RpcFlaw =
    | 'not_an_object'
    | 'repeated'
    | 'version'
    | 'method'
    | 'params'
    | 'id'
    | 'outcome'
    | 'error'
    | 'empty';

/**
 * An envelope that is no JSON-RPC one: its flaw as its `reason`, the byte of the text it is at, the
 * version a reply to it is written in, and its id where one was read before the flaw was found.
 */
export class RpcInvalid {
    readonly reason: RpcFlaw;
    readonly at: number;
    readonly version: RpcVersion;
    readonly id: RpcId | undefined;

    /** @internal */
    constructor(reason: RpcFlaw, at: number, version: RpcVersion, id: RpcId | undefined) {
        this.reason = reason;
        this.at = at;
        this.version = version;
        this.id = id;
    }

    /** The reply a server answers it with: `Invalid Request`, to its id, or to `null`. */
    reply(): string {
        return rpcReply({
            version: this.version,
            id: this.id ?? null,
            error: RPC_FAILURES.invalidRequest,
        });
    }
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
export type RpcAnswer =
    | {
          readonly version: RpcVersion;
          readonly id: RpcId | undefined;
          readonly result: Node;
      }
    | {
          readonly version: RpcVersion;
          readonly id: RpcId | undefined;
          readonly fault: RpcFault;
      };

/** One envelope, or a batch of them, each read on its own. */
export type RpcBatched<T> = { readonly one: T } | { readonly batch: readonly T[] };

/**
 * The calls a server received in `document`, one or a batch, as the Rust crate's `rpc::requests`
 * reads them. An empty array is one invalid envelope, `empty`, answered with one reply.
 */
export function rpcRequests(document: Document): RpcBatched<RpcRequest | RpcInvalid> {
    return batched(document.root(), request);
}

/** The answers a client received in `document`, one or a batch, as `rpc::answers` reads them. */
export function rpcAnswers(document: Document): RpcBatched<RpcAnswer | RpcInvalid> {
    return batched(document.root(), answer);
}

function batched<T>(root: Node, one: (node: Node) => T | RpcInvalid): RpcBatched<T | RpcInvalid> {
    if (root.kind !== 'array') {
        return { one: one(root) };
    }
    if (root.children.length === 0) {
        return { one: new RpcInvalid('empty', root.span[0], '2.0', undefined) };
    }
    return { batch: root.children.map(one) };
}

/** What every envelope has: its members, its version and its id. */
interface Envelope {
    readonly start: number;
    readonly members: ReadonlyMap<string, Node>;
    readonly version: RpcVersion;
    readonly id: RpcId | undefined;
}

/** `flaw` at `at`, of `envelope`. */
function invalid(envelope: Envelope, flaw: RpcFlaw, at: number): RpcInvalid {
    return new RpcInvalid(flaw, at, envelope.version, envelope.id);
}

/**
 * `node` read as an envelope: an object with each key once, an id that is a string, a number or
 * `null`, read before the version so a reply repeats it, and a `jsonrpc` of `"2.0"` where it has
 * one.
 */
function envelope(node: Node): Envelope | RpcInvalid {
    const start = node.span[0];
    if (node.kind !== 'object') {
        return new RpcInvalid('not_an_object', start, '2.0', undefined);
    }
    const members = new Map<string, Node>();
    for (const member of node.children) {
        // Every member of an object has its key.
        const { key } = member;
        if (key !== undefined && members.has(key.name)) {
            return new RpcInvalid('repeated', key.span[0], '2.0', undefined);
        }
        members.set(member.name(), member);
    }
    const marked = members.get('jsonrpc');
    const version = marked === undefined ? '1.0' : '2.0';
    const given = members.get('id');
    const id = given === undefined ? undefined : idOf(given);
    if (given !== undefined && id === undefined) {
        return new RpcInvalid('id', given.span[0], version, undefined);
    }
    const read = { start, members, version, id } as const;
    if (marked !== undefined && !(marked.kind === 'string' && marked.said === '2.0')) {
        return invalid(read, 'version', marked.span[0]);
    }
    return read;
}

/** `node` as an id, where it is a string, a number or `null`. */
function idOf(node: Node): RpcId | undefined {
    switch (node.kind) {
        case 'string':
            return String(node.said);
        case 'number':
            return new JsonNumber(String(node.said));
        case 'null':
            return null;
        default:
            return undefined;
    }
}

function request(node: Node): RpcRequest | RpcInvalid {
    const read = envelope(node);
    if (read instanceof RpcInvalid) {
        return read;
    }
    const method = read.members.get('method');
    if (method?.kind !== 'string') {
        return invalid(read, 'method', method?.span[0] ?? read.start);
    }
    const params = read.members.get('params');
    if (params === undefined && read.version === '1.0') {
        return invalid(read, 'params', read.start);
    }
    const taken = params?.kind === 'array' || (params?.kind === 'object' && read.version === '2.0');
    if (params !== undefined && !taken) {
        return invalid(read, 'params', params.span[0]);
    }
    if (read.version === '1.0' && read.id === undefined) {
        return invalid(read, 'id', read.start);
    }
    return {
        version: read.version,
        method: String(method.said),
        params,
        id: read.id,
        notification: isNotification(read.version, read.id),
    };
}

function answer(node: Node): RpcAnswer | RpcInvalid {
    const read = envelope(node);
    if (read instanceof RpcInvalid) {
        return read;
    }
    if (read.version === '2.0' && read.id === undefined) {
        return invalid(read, 'id', read.start);
    }
    const result = read.members.get('result');
    const given = read.members.get('error');
    // In 1.0 every answer has an error, and one of `null` says there was none.
    const error = read.version === '1.0' && given?.kind === 'null' ? undefined : given;
    if (error === undefined) {
        return result === undefined
            ? invalid(read, 'outcome', read.start)
            : { version: read.version, id: read.id, result };
    }
    // In 1.0 every answer has a result too, `null` beside an error.
    const quiet = result === undefined || (read.version === '1.0' && result.kind === 'null');
    if (!quiet) {
        return invalid(read, 'outcome', read.start);
    }
    const fault = faultOf(error, read.version);
    return fault === undefined
        ? invalid(read, 'error', error.span[0])
        : { version: read.version, id: read.id, fault };
}

/**
 * `node`, an answer's `error`, read as a fault: in 2.0, nothing where it is not an object with an
 * integer code and a string message, each once.
 */
function faultOf(node: Node, version: RpcVersion): RpcFault | undefined {
    // A member of an object alone has a name, so any other value has none of these.
    const whole = node.children.every((member) => !member.shadowed);
    const member = (name: string): Node | undefined =>
        whole ? node.children.find((one) => one.name() === name) : undefined;
    const code = codeOf(member('code'));
    const message = member('message');
    const said = message?.kind === 'string' ? String(message.said) : undefined;
    if (version === '2.0' && (code === undefined || said === undefined)) {
        return undefined;
    }
    return { code, message: said, data: member('data'), node };
}

/**
 * `node` as a code: an integer written without a fraction or an exponent, within ±(2⁵³ − 1), which
 * every language reads as the same number.
 */
function codeOf(node: Node | undefined): number | undefined {
    if (node?.kind !== 'number' || !/^-?\d+$/.test(String(node.said))) {
        return undefined;
    }
    const code = Number(node.said);
    // `-0` is the integer 0, as the Rust crate reads it.
    return Number.isSafeInteger(code) ? code + 0 : undefined;
}
