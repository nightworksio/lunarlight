// What reading a text comes to, as one value a test compares whole: the documents' values, or the
// refusal and the byte it is at.

import { Mapping, type Node, Options, readAll, Sequence, YamlError } from '../src/index.ts';

/** What `text` reads as: each document's value as JSON holds it, or its refusal. */
export function outcome(text: string, options: Options = new Options()): unknown {
    try {
        return readAll(text, options).map((document) => plain(document.root()));
    } catch (error) {
        if (error instanceof YamlError) {
            return { error: error.kind, at: error.at };
        }
        throw error;
    }
}

/** A node's value with each sequence an array and each mapping an object. */
function plain(node: Node): unknown {
    const value = node.value();
    if (value instanceof Sequence) {
        return value.items().map(plain);
    }
    if (value instanceof Mapping) {
        return Object.fromEntries(value.members().map(([key, item]) => [key.name(), plain(item)]));
    }
    return value;
}
