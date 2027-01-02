// What this package answers for a vector of `vectors/json/parse/`, `edit/`, `session/`,
// `canonical/`, `number/`, `quoted/`, `pointer/`, `compact/`, `indented/`, `where/`, `duration/`,
// `itemised/` and `rpc/`, here and inside workerd, as the Rust crate's `tests/vectors.rs` describes them. A
// `canonical/` case is read as a `parse/` one is and written canonically. A `where/` case reads as
// a `parse/` one does, or its bytes as one object where it asks so, and an `rpc/requests/` or
// `rpc/answers/` case holds a text alone, so `workerd.ts` hands each over with its kind.

import { textOf, utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { readTimeUnit } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    type Edits,
    type Indent,
    itemised,
    JsonError,
    JsonNumber,
    type Layout,
    type LineEnd,
    Limits,
    NewValue,
    type Node,
    number as doubleWritten,
    Pointer,
    PointerError,
    parse,
    parseObject,
    parseUnique,
    pointed,
    quoted,
    type RpcAnswer,
    type RpcBatched,
    rpcAnswers,
    rpcCall,
    type RpcId,
    RpcInvalid,
    type RpcParams,
    rpcReply,
    type RpcRequest,
    rpcRequests,
    type RpcVersion,
    Session,
    type Step,
} from '../src/index.ts';

/** The fields an edit of `edit/` or of a session's `edits` names. */
const ASKED = ['op', 'path', 'key', 'index', 'value'];

/** The fields of the text an edit or a session is on. */
const ON = ['text', 'limits', 'indent', 'line_end'];

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    if (input['kind'] === 'where') {
        fields(input, ['kind', 'text', 'base64', 'limits', 'unique', 'object']);
        const limits = limitsOf(input);
        if (flagOf(input, 'object')) {
            return refusedAt(() => parseObject(bytesOf(input), limits));
        }
        const once = flagOf(input, 'unique');
        return refusedAt(() => (once ? parseUnique : parse)(text(input['text']), limits));
    }
    if (input['kind'] === 'canonical') {
        fields(input, ['kind', 'text', 'limits', 'integers']);
        const integers = optional(input['integers']) ?? 'exact';
        if (integers !== 'exact' && integers !== 'rounded') {
            throw new TypeError(`no such integers as ${integers}`);
        }
        return parse(text(input['text']), limitsOf(input)).canonical(integers);
    }
    if (input['kind'] === 'requests' || input['kind'] === 'answers') {
        fields(input, ['kind', 'text']);
        const document = parse(text(input['text']));
        return input['kind'] === 'requests'
            ? batched(rpcRequests(document), shownRequest)
            : batched(rpcAnswers(document), shownAnswer);
    }
    if ('call' in input) {
        fields(input, ['call']);
        const call = fields(input['call'], ['version', 'method', 'params', 'id']);
        return rpcCall({
            version: versionOf(call['version']),
            method: text(call['method']),
            ...(call['params'] === undefined ? {} : { params: paramsOf(call['params']) }),
            ...('id' in call ? { id: idOf(call['id']) } : {}),
        });
    }
    if ('reply' in input) {
        fields(input, ['reply']);
        const reply = fields(input['reply'], ['version', 'id', 'result', 'error']);
        const version = versionOf(reply['version']);
        const id = idOf(reply['id']);
        if ('result' in reply) {
            return rpcReply({ version, id, result: written(reply['result']) });
        }
        const error = fields(reply['error'], ['code', 'message', 'data']);
        return rpcReply({
            version,
            id,
            error: {
                code: number(error['code']),
                message: text(error['message']),
                ...(error['data'] === undefined ? {} : { data: written(error['data']) }),
            },
        });
    }
    if ('op' in input) {
        fields(input, [...ON, ...ASKED]);
        const document = parse(text(input['text']), limitsOf(input), layoutOf(input));
        const edits = asked(input, document);
        return { edits: replacements(edits), text: edits.apply(text(input['text'])) };
    }
    if ('edits' in input) {
        fields(input, [...ON, 'edits']);
        return session(input);
    }
    if ('indent' in input) {
        fields(input, ['value', 'indent', 'line_end']);
        const indent: Indent = input['indent'] === 'tab' ? 'tab' : number(input['indent']);
        const lineEnd = (optional(input['line_end']) ?? 'lf') as LineEnd;
        return written(input['value']).indented(indent, lineEnd);
    }
    if ('value' in input) {
        fields(input, ['value']);
        return written(input['value']).compact();
    }
    if ('bits' in input) {
        fields(input, ['bits']);
        const double = new DataView(new ArrayBuffer(8));
        double.setBigUint64(0, BigInt(`0x${text(input['bits'])}`));
        return doubleWritten(double.getFloat64(0)) ?? null;
    }
    if ('quote' in input) {
        fields(input, ['quote']);
        return quoted(text(input['quote']));
    }
    if ('unit' in input) {
        fields(input, ['text', 'unit']);
        const unit = readTimeUnit(text(input['unit']));
        return parse(text(input['text'])).root().nanoseconds(unit)?.toString() ?? null;
    }
    if ('way' in input) {
        fields(input, ['text', 'base64', 'limits', 'way', 'beside']);
        return byItem(input);
    }
    fields(input, ['text', 'limits', 'pointer', 'unique']);
    const limits = limitsOf(input);
    if ('pointer' in input && !('text' in input)) {
        try {
            const pointer = Pointer.parse(text(input['pointer']), limits);
            return { tokens: pointer.tokens(), written: pointer.toString() };
        } catch (refused) {
            if (refused instanceof PointerError) {
                return { kind: refused.kind, at: refused.at };
            }
            throw refused;
        }
    }
    const document = (flagOf(input, 'unique') ? parseUnique : parse)(text(input['text']), limits);
    if ('pointer' in input) {
        return pointed(document, Pointer.parse(text(input['pointer'])))?.span ?? null;
    }
    return { duplicates: document.duplicates, values: document.values.map(shown) };
}

/** The outer part of a text and each of its items, as `itemised` reads it. */
function byItem(input: Fields): unknown {
    const way = list(input['way']).map((step) => (step === null ? undefined : text(step)));
    const beside = list(input['beside'] ?? []).map(text);
    const read = itemised(bytesOf(input), limitsOf(input), way, beside);
    const items = read.items().map((item) => {
        try {
            return textOf(item.read().source.bytes);
        } catch (refused) {
            if (refused instanceof JsonError) {
                return { error: refused.kind, at: refused.at };
            }
            throw refused;
        }
    });
    return { outer: textOf(read.outer().source.bytes), items };
}

/** What edits a text: a document, which plans each edit, or a session, which makes it. */
interface Editor<R> {
    set(path: readonly Step[], value: NewValue): R;
    put(path: readonly Step[], value: NewValue): R;
    insert(path: readonly Step[], key: string, value: NewValue): R;
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): R;
    remove(path: readonly Step[]): R;
    rename(path: readonly Step[], key: string): R;
}

/** The edit `edit` asks for, of `editor`. */
function asked<R>(edit: Fields, editor: Editor<R>): R {
    const path = list(edit['path']).map((step): Step =>
        typeof step === 'number' ? step : text(step),
    );
    const value = edit['value'] === undefined ? NewValue.null() : written(edit['value']);
    switch (edit['op']) {
        case 'set':
            return editor.set(path, value);
        case 'put':
            return editor.put(path, value);
        case 'insert':
            return editor.insert(path, text(edit['key']), value);
        case 'insert_at':
            return editor.insertAt(path, number(edit['index']), text(edit['key']), value);
        case 'remove':
            return editor.remove(path);
        case 'rename':
            return editor.rename(path, text(edit['key']));
        default:
            throw new Error(`${String(edit['op'])} is no op`);
    }
}

/**
 * What a session of the edits `input` asks for leaves: its text, its changes to the text it was
 * given, and each refusal, with the place of the edit refused.
 */
function session(input: Fields): unknown {
    const given = text(input['text']);
    const made = new Session(given, limitsOf(input), layoutOf(input));
    const refused: unknown[] = [];
    for (const [place, edit] of list(input['edits']).entries()) {
        try {
            asked(fields(edit, ASKED), made);
        } catch (wrong) {
            if (!(wrong instanceof JsonError)) {
                throw wrong;
            }
            refused.push({ edit: place, error: wrong.kind, at: wrong.at, line: wrong.line });
        }
    }
    const edits = made.edits();
    if (edits.apply(given) !== made.text()) {
        throw new Error('the changes do not give the text');
    }
    return { text: made.text(), edits: replacements(edits), refused };
}

/** Each replacement of `edits` as `[start, end, "text"]`. */
function replacements(edits: Edits): unknown[] {
    return edits.replacements().map(({ range, text: put }) => [range[0], range[1], put]);
}

/** The layout `input` asks for of what is added where the text shows none. */
function layoutOf(input: Fields): Layout {
    const indent = input['indent'];
    const lineEnd = optional(input['line_end']);
    return {
        ...(indent === undefined ? {} : { indent: indent === 'tab' ? 'tab' : number(indent) }),
        ...(lineEnd === undefined ? {} : { lineEnd: lineEnd as LineEnd }),
    };
}

/** The limits `input` sets, or the default ones where it sets none. */
function limitsOf(input: Fields): Limits {
    if (input['limits'] === undefined) {
        return new Limits();
    }
    const { bytes, depth } = fields(input['limits'], ['bytes', 'depth']);
    return new Limits().bytes(number(bytes)).depth(number(depth));
}

/**
 * Whether `input` asks what the flag `name` says, `unique` for each key once and `object` for bytes
 * read as one object: `false` where it is left out, and a vector that gives it as anything but
 * `true` or `false` is refused.
 */
function flagOf(input: Fields, name: string): boolean {
    const asked = input[name] ?? false;
    if (typeof asked !== 'boolean') {
        throw new TypeError(`${JSON.stringify(asked)} is no flag`);
    }
    return asked;
}

/** The bytes `input` gives: its `base64`, for bytes that are no UTF-8, or its `text`. */
function bytesOf(input: Fields): Uint8Array {
    const written = input['base64'];
    if (written === undefined) {
        return utf8(text(input['text']));
    }
    const bytes = fromBase64(text(written));
    if (bytes === undefined) {
        throw new TypeError(`${JSON.stringify(written)} is no base64`);
    }
    return bytes;
}

/**
 * Where what `read` reads is refused, as its kind, its byte and its line, or `null` where it is
 * read.
 */
function refusedAt(read: () => unknown): unknown {
    try {
        read();
        return null;
    } catch (refused) {
        if (refused instanceof JsonError) {
            return { error: refused.kind, at: refused.at, line: refused.line };
        }
        throw refused;
    }
}

/**
 * A new value, as a vector writes one: JSON, but for a number, `{ "number" }`, an object,
 * `{ "object": [[key, value], …] }`, and a raw value, `{ "raw" }`.
 */
function written(value: unknown): NewValue {
    if (value === null) {
        return NewValue.null();
    }
    if (typeof value === 'boolean') {
        return NewValue.bool(value);
    }
    if (typeof value === 'string') {
        return NewValue.string(value);
    }
    if (Array.isArray(value)) {
        return NewValue.array(value.map(written));
    }
    const tagged = fields(value, ['number', 'object', 'raw']);
    if ('number' in tagged) {
        return NewValue.number(text(tagged['number']));
    }
    if ('raw' in tagged) {
        return NewValue.raw(text(tagged['raw']));
    }
    return NewValue.object(
        list(tagged['object']).map((member) => {
            const [key, held] = list(member);
            return [text(key), written(held)] as const;
        }),
    );
}

function shown(node: Node): unknown {
    return {
        kind: node.kind,
        path: node.path,
        span: node.span,
        ...(node.key === undefined ? {} : { key: { name: node.key.name, span: node.key.span } }),
        ...(node.said === undefined ? {} : { value: node.said }),
        ...(node.shadowed ? { shadowed: true } : {}),
    };
}

/** The version a vector names. */
function versionOf(given: unknown): RpcVersion {
    if (given !== '1.0' && given !== '2.0') {
        throw new TypeError(`${JSON.stringify(given)} is no version`);
    }
    return given;
}

/** An id, as a vector writes one: a string, `{ "number" }` or `null`. */
function idOf(given: unknown): RpcId {
    if (given === null || typeof given === 'string') {
        return given;
    }
    return new JsonNumber(text(fields(given, ['number'])['number']));
}

/** An id, as a vector expects one. */
function idShown(id: RpcId | undefined): unknown {
    return id instanceof JsonNumber ? { number: id.written } : id;
}

/** The parameters of a call, as a vector writes them. */
function paramsOf(given: unknown): RpcParams {
    const params = fields(given, ['positional', 'named']);
    if ('positional' in params) {
        return { positional: list(params['positional']).map(written) };
    }
    return {
        named: list(params['named']).map((member) => {
            const [key, held] = list(member);
            return [text(key), written(held)] as const;
        }),
    };
}

/** What `read` holds, each envelope as `shown` writes it or as invalid. */
function batched<T>(read: RpcBatched<T | RpcInvalid>, shown: (one: T) => unknown): unknown {
    const item = (one: T | RpcInvalid): unknown =>
        one instanceof RpcInvalid
            ? {
                  invalid: {
                      flaw: one.reason,
                      at: one.at,
                      version: one.version,
                      id: idShown(one.id),
                  },
              }
            : shown(one);
    return 'one' in read ? { one: item(read.one) } : { batch: read.batch.map(item) };
}

function shownRequest(request: RpcRequest): unknown {
    return {
        request: {
            version: request.version,
            method: request.method,
            params: request.params?.span,
            id: idShown(request.id),
            notification: request.notification,
        },
    };
}

function shownAnswer(answer: RpcAnswer): unknown {
    const said =
        'result' in answer
            ? { result: answer.result.span }
            : {
                  fault: {
                      code: answer.fault.code,
                      message: answer.fault.message,
                      data: answer.fault.data?.span,
                      span: answer.fault.node.span,
                  },
              };
    return { answer: { version: answer.version, id: idShown(answer.id), ...said } };
}
