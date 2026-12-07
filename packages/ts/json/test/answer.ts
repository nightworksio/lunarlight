// What this package answers for a vector of `vectors/json/parse/` and `quoted/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes them.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { type Node, parse, quoted } from '../src/index.ts';

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    if ('quote' in input) {
        fields(input, ['quote']);
        return quoted(text(input['quote']));
    }
    fields(input, ['text', 'limits']);
    const limits =
        input['limits'] === undefined
            ? {}
            : (fields(input['limits'], ['bytes', 'depth']) as { bytes: number; depth: number });
    const document = parse(text(input['text']), limits);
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
