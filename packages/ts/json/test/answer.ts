// What this package answers for a vector of `vectors/json/parse/`, `edit/`, `session/`, `quoted/`,
// `pointer/`, `compact/`, `indented/`, `where/` and `duration/`, here and inside workerd, as the
// Rust crate's `tests/vectors.rs` describes them. A `where/` case reads as a `parse/` one does, so
// `workerd.ts` hands it over with its kind.

import { readTimeUnit } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    type Edits,
    type Indent,
    JsonError,
    type Layout,
    type LineEnd,
    Limits,
    NewValue,
    type Node,
    Pointer,
    PointerError,
    parse,
    pointed,
    quoted,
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
        fields(input, ['kind', 'text', 'limits']);
        return refusedAt(text(input['text']), limitsOf(input));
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
