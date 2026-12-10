// What this package answers for a vector of `vectors/cbor/`, whose shapes are written at the head of
// `crates/lunarlight-cbor/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { hex } from '@nightworksio/lunarlight-bytes';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { CborError, Document, type Item, Limits } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    const given = fields(rest, ['hex', 'limits']);
    const bytes = Uint8Array.from(text(given['hex']).match(/../g) ?? [], (pair) =>
        Number.parseInt(pair, 16),
    );
    let limits = new Limits();
    if (given['limits'] !== undefined) {
        const { bytes: most, depth, items } = fields(given['limits'], ['bytes', 'depth', 'items']);
        limits = most === undefined ? limits : limits.bytes(Number(most));
        limits = depth === undefined ? limits : limits.depth(Number(depth));
        limits = items === undefined ? limits : limits.items(Number(items));
    }
    switch (text(kind)) {
        case 'read':
            return read(Document.read(bytes, limits));
        case 'prefix':
            return read(Document.readPrefix(bytes, limits));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The places a refusal names beside its kind: the byte, where it names one. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof CborError && error.at !== undefined ? { at: error.at } : {};
}

/** A document, as a vector writes it. */
function read(document: Document): unknown {
    return { value: value(document.root()), length: document.length() };
}

/** An item, as a vector writes it. */
function value(item: Item): unknown {
    switch (item.shape()) {
        case 'integer':
            return { integer: String(item.integer()) };
        case 'bytes':
            return { bytes: hex(item.bytes() ?? new Uint8Array()) };
        case 'text':
            return { text: item.text() };
        case 'array':
            return { array: (item.array() ?? []).map(value) };
        case 'map':
            return {
                map: (item.map()?.pairs() ?? []).map(([key, entry]) => [value(key), value(entry)]),
            };
        case 'bool':
            return { bool: item.boolean() };
        case 'null':
            return { null: true };
    }
}
