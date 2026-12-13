// What this package answers for a vector of `vectors/json/parse/`, `quoted/`, `pointer/`,
// `compact/`, `indented/`, `where/` and `duration/`, here and inside workerd, as the Rust crate's
// `tests/vectors.rs` describes them. A `where/` case reads as a `parse/` one does, so `workerd.ts`
// hands it over with its kind.

import { readTimeUnit } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    type Indent,
    JsonError,
    type LineEnd,
    Limits,
    NewValue,
    type Node,
    Pointer,
    PointerError,
    parse,
    pointed,
    quoted,
} from '../src/index.ts';

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    if (input['kind'] === 'where') {
        fields(input, ['kind', 'text', 'limits']);
        return refusedAt(text(input['text']), limitsOf(input));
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
    if ('quote' in input) {
        fields(input, ['quote']);
        return quoted(text(input['quote']));
    }
    if ('unit' in input) {
        fields(input, ['text', 'unit']);
        const unit = readTimeUnit(text(input['unit']));
        return parse(text(input['text'])).root().nanoseconds(unit)?.toString() ?? null;
    }
    fields(input, ['text', 'limits', 'pointer']);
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
    const document = parse(text(input['text']), limits);
    if ('pointer' in input) {
        return pointed(document, Pointer.parse(text(input['pointer'])))?.span ?? null;
    }
    return { duplicates: document.duplicates, values: document.values.map(shown) };
}

/** The limits `input` sets, or the default ones where it sets none. */
function limitsOf(input: Fields): Limits {
    if (input['limits'] === undefined) {
        return new Limits();
    }
    const { bytes, depth } = fields(input['limits'], ['bytes', 'depth']);
    return new Limits().bytes(number(bytes)).depth(number(depth));
}

/** Where `written` is refused, as its kind, its byte and its line, or `null` where it is read. */
function refusedAt(written: string, limits: Limits): unknown {
    try {
        parse(written, limits);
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
