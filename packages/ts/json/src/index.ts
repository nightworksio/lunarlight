/**
 * JSON as RFC 8259 defines it, read as the Rust crate `lunarlight-json` reads it: every value
 * with the bytes it stands at, a key written twice noticed and never dropped, and the same
 * refusals by the same names.
 *
 * `JSON.parse` keeps the last of two keys without a word, reads a number as a double that loses
 * what was written, and says little of why it refuses, so a text is read here.
 *
 * - {@link parse} reads a text into a {@link Document}: each value a {@link Node}, with its span
 *   in bytes of UTF-8, its path and its key, and each key an object has twice.
 *   {@link parseUnique} reads the same and refuses a text with a key twice as `repeated`, for a
 *   reader of a stranger's JSON, which two readers could read as saying two things.
 *   {@link parseObject} reads a stranger's bytes so in one call, as UTF-8 and as one object, which
 *   is what an answer, a delivery or a record is. {@link parseFrame} reads a text so within its
 *   reader's own limits and refuses it in the reader's own words, which is how a message of a
 *   connection is read, and {@link asString} is what a node says where it is a string.
 * - {@link itemised} reads a stranger's list item by item, each as an {@link Item} of its own, so
 *   that one nested too deep, or that is no JSON inside, costs no other.
 * - {@link read} and {@link Document.value} give what a text says, as a {@link Json}, and refuse
 *   one with a key twice as `repeated`.
 * - {@link Document.canonical} writes a document's value as RFC 8785 writes it, as the Rust
 *   crate's `Document::canonical` does, for a hash or a signature over it, and refuses one with
 *   no canonical form, an integer no double holds among them unless {@link Integers} says so.
 * - {@link JsonError} names its reason by the word every language uses, with the byte and the
 *   line it is at, and never quotes the text.
 * - {@link NewValue} is a value a caller writes, and {@link NewValue.compact} writes it as compact
 *   JSON, the same bytes the Rust crate's `New::compact` writes.
 * - {@link Document.set}, {@link Document.put}, {@link Document.insert}, {@link Document.insertAt},
 *   {@link Document.remove} and {@link Document.rename} plan an edit by path as the {@link Edits}
 *   it makes, each the bytes it replaces: every other byte is kept, and what is added is written
 *   in the document's own style, read from it, or as the {@link Layout} given to {@link parse}
 *   says where it shows none. An edit that would pass the limits is refused.
 * - {@link Session} makes several edits on one text, each planned on the text as the ones before
 *   it left it, and answers them as changes to the text it was given.
 * - {@link number} writes a double as ECMAScript writes it, and nothing for one JSON has no number
 *   for, as the Rust crate's `number` does, for a format beside JSON that every language must
 *   write the same digits in.
 * - {@link Pointer} reads a JSON Pointer (RFC 6901) within the same limits and writes it back
 *   escaped; {@link pointed} resolves one and {@link pointerOf} names any value.
 * - {@link Node.nanoseconds} reads a number as a span of time in a {@link TimeUnit}, the unit of
 *   time of `units`, as a service names a wait in a body, in decimal as it is written and not
 *   through a double, so that `2500.5` milliseconds is the same wait in every language.
 * - {@link Limits} bound the bytes and the depth read.
 * - {@link rpcCall} and {@link rpcReply} write a JSON-RPC call and a server's reply, 2.0 or
 *   1.0, and {@link rpcBatch} several as one batch; {@link rpcRequests} and {@link rpcAnswers}
 *   read what a server received and what a client was answered from a {@link Document}, one
 *   envelope or a batch, each a request, an answer with its fault, or {@link RpcInvalid} with its
 *   flaw, as the Rust crate's `rpc` module does.
 */

// The unit {@link Node.nanoseconds} takes is `units`' own, as the Rust crate's is.
export type { TimeUnit } from '@nightworksio/lunarlight-units';
export {
    Document,
    type Json,
    JsonNumber,
    JsonObject,
    type Key,
    type Kind,
    type Node,
    asString,
} from './document.ts';
export type { Integers } from './canonical.ts';
export type { Step } from './edit.ts';
export { Edits, Replacement } from './edits.ts';
export { JsonError, type Reason } from './error.ts';
export { Item, Itemised, type Toward, itemised } from './itemised.ts';
export { type Indent, type LineEnd, MOST_INDENT, NewValue } from './new.ts';
export {
    BYTES,
    DEPTH,
    type FrameRefusal,
    Limits,
    parse,
    parseFrame,
    parseObject,
    parseUnique,
    read,
} from './parse.ts';
export { Pointer, PointerError, type PointerKind, pointed, pointerOf } from './pointer.ts';
export {
    isNotification,
    RPC_FAILURES,
    RPC_INTERNAL_ERROR,
    RPC_INVALID_PARAMS,
    RPC_INVALID_REQUEST,
    RPC_METHOD_NOT_FOUND,
    RPC_PARSE_ERROR,
    type RpcAnswer,
    type RpcBatched,
    rpcAnswers,
    rpcBatch,
    rpcCall,
    type RpcCall,
    type RpcFailure,
    type RpcFault,
    type RpcFlaw,
    type RpcId,
    RpcInvalid,
    type RpcParams,
    type RpcReply,
    rpcReply,
    type RpcRequest,
    rpcRequests,
    type RpcVersion,
} from './rpc.ts';
export { COMPACTS_PAST, Session } from './session.ts';
export type { Layout } from './style.ts';
export { number, quoted } from './write.ts';
