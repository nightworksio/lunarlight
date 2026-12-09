// What this package answers for a vector of `vectors/json/parse/`, `quoted/` and `pointer/`, here
// and inside workerd, as the Rust crate's `tests/vectors.rs` describes them.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { type Node, Pointer, PointerError, parse, pointed, quoted } from '../src/index.ts';

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    if ('quote' in input) {
        fields(input, ['quote']);
        return quoted(text(input['quote']));
    }
    fields(input, ['text', 'limits', 'pointer']);
    const limits =
        input['limits'] === undefined
            ? {}
            : (fields(input['limits'], ['bytes', 'depth']) as { bytes: number; depth: number });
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
