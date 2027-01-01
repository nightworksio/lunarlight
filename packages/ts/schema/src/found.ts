// Every schema of every document found, and every name one is reached by: a document's own, an
// `$id` and an `$anchor`.
//
// A `$ref` may name a schema that is written later than itself, or in another document, so every
// schema is found before any is read: each is given its place in the order they are written, a
// document's after the one before it, and the URI its own references resolve against. This is also
// where a schema that uses a keyword not taken is refused, wherever it is, whether a reference
// reaches it or not: a schema is taken whole or not at all.

import { percentDecodeText, resolve } from '@nightworksio/lunarlight-http';
import { type Document, type Node, Pointer, pointed } from '@nightworksio/lunarlight-json';

import { type Kind, type Past, SchemaError } from './error.ts';
import { DIALECT, holds, taken } from './keyword.ts';
import type { Limits } from './limits.ts';

/**
 * The base a document's name is resolved against where it is a path and not a URI: one of a scheme
 * nothing else uses, so a reference resolved against it is one of the documents handed over or
 * none.
 */
export const BASE = 'lunarlight:/';

/**
 * A document handed over: the name the caller gave it, the URI that name resolves to, and what it
 * was read as.
 */
export interface Text {
    readonly name: string;
    readonly uri: string;
    readonly document: Document;
}

/**
 * Where a schema is: its document, its value, the JSON Pointer to it, and the URI its references
 * resolve against.
 */
export interface Place {
    readonly document: number;
    readonly node: Node;
    readonly pointer: Pointer;
    readonly base: string;
}

/**
 * The item of `list` at `index`, an index this package handed out for it: a schema's id, or a
 * document's place among those handed over.
 *
 * @throws {RangeError} where `list` holds none there, which is a fault of this package
 */
export function held<T>(list: readonly T[], index: number): T {
    const item = list[index];
    if (item === undefined) {
        throw new RangeError(`there is no item ${String(index)} of ${String(list.length)}`);
    }
    return item;
}

/**
 * `reference` resolved against `base`, a URI with a scheme: {@link BASE}, a document's URI, or an
 * `$id` resolved against one of those, so that every reference resolves.
 *
 * @throws {RangeError} where `base` has no scheme, which is a fault of this package
 */
export function resolved(base: string, reference: string): string {
    const uri = resolve(base, reference);
    if (uri === undefined) {
        throw new RangeError(`${JSON.stringify(base)} is no URI a reference resolves against`);
    }
    return uri;
}

/** `text` before the first `mark`, and what follows it, which is empty where there is none. */
function cut(text: string, mark: string): readonly [string, string] {
    const at = text.indexOf(mark);
    return at === -1 ? [text, ''] : [text.slice(0, at), text.slice(at + 1)];
}

/** The value of the member `key` of the object `node`. */
function memberOf(node: Node, key: string): Node | undefined {
    return node.children.find((member) => member.name() === key);
}

/** What the string `node` says, where it is one. */
export function textOf(node: Node): string | undefined {
    return node.kind === 'string' && typeof node.said === 'string' ? node.said : undefined;
}

/** Every schema found, in the order they are written, and the names each is reached by. */
export class Index {
    readonly texts: readonly Text[];
    readonly places: Place[] = [];
    /** The schema that is each document's own value, by its document. */
    readonly roots: number[] = [];
    readonly limits: Limits;
    /** The keyword the caller marks a secret by, where it names one. */
    readonly marker: string | undefined;
    /**
     * Each schema's place among them, by its document and its first byte, which no other value of
     * the document starts at.
     */
    readonly #found = new Map<string, number>();
    /** Each schema an absolute URI without a fragment names. */
    readonly #resources = new Map<string, number>();
    /** Each schema an `$anchor` names, by the URI it is resolved against and the anchor. */
    readonly #anchors = new Map<string, number>();

    /** Every schema of `texts`, found; a {@link SchemaError} where one is not taken. */
    constructor(texts: readonly Text[], limits: Limits, marker: string | undefined) {
        this.texts = texts;
        this.limits = limits;
        this.marker = marker;
        for (const [document, text] of texts.entries()) {
            if (this.#resources.has(text.uri)) {
                throw new SchemaError('duplicate', { document: text.name });
            }
            const first = this.places.length;
            this.#resources.set(text.uri, first);
            this.roots.push(first);
            this.#walk(document, text.document.root(), Pointer.root(), text.uri, undefined);
        }
    }

    /** The name of the document `document`. */
    name(document: number): string {
        return held(this.texts, document).name;
    }

    /** An error of `kind` at `pointer` in the document `document`, `past` the limit it passed. */
    error(
        kind: Kind,
        document: number,
        pointer: Pointer,
        keyword: string | undefined,
        past?: Past,
    ): SchemaError {
        const place = { document: this.name(document), at: pointer.toString(), keyword };
        return new SchemaError(kind, place, past);
    }

    /** The schema at `node` and every schema within it, found. */
    #walk(
        document: number,
        node: Node,
        pointer: Pointer,
        base: string,
        keyword: string | undefined,
    ): void {
        if (node.kind === 'bool') {
            this.#place(document, node, pointer, base);
            return;
        }
        if (node.kind !== 'object') {
            throw this.error('invalid', document, pointer, keyword);
        }
        this.#distinct(document, node, pointer, undefined);
        const own = this.#identified(document, node, pointer, base);
        const placed = this.#place(document, node, pointer, own);
        for (const member of node.children) {
            const key = member.name();
            const at = pointer.child(key);
            if (!taken(key) && key !== this.marker) {
                throw this.error('untaken', document, at, key);
            }
            if (key === '$schema') {
                this.#dialect(document, member, at, key);
            } else if (key === '$anchor') {
                this.#anchor(document, member, at, key, own, placed);
            } else {
                this.#within(document, member, at, own, key);
            }
        }
    }

    /**
     * The URI the references of the schema `node`, about to be placed, resolve against: its `$id`
     * resolved against `base`, and recorded as the schema's, or `base` where it has none.
     */
    #identified(document: number, node: Node, pointer: Pointer, base: string): string {
        const id = memberOf(node, '$id');
        if (id === undefined) {
            return base;
        }
        const at = pointer.child('$id');
        const written = textOf(id);
        if (written === undefined) {
            throw this.error('invalid', document, at, '$id');
        }
        const [uri, fragment] = cut(resolved(base, written), '#');
        if (fragment !== '') {
            throw this.error('invalid', document, at, '$id');
        }
        // A document handed over under its own `$id` names one schema by one URI twice, which is
        // no second name; only a URI recorded for another schema is.
        const known = this.#resources.get(uri);
        if (known === undefined) {
            this.#resources.set(uri, this.places.length);
        } else if (known !== this.places.length) {
            throw this.error('duplicate', document, at, '$id');
        }
        return uri;
    }

    /** Refuses a `$schema`, the member `key` at `member`, that names a dialect other than the one taken. */
    #dialect(document: number, member: Node, at: Pointer, key: string): void {
        const dialect = textOf(member);
        if (dialect === undefined) {
            throw this.error('invalid', document, at, key);
        }
        if ((dialect.endsWith('#') ? dialect.slice(0, -1) : dialect) !== DIALECT) {
            throw this.error('dialect', document, at, key);
        }
    }

    /** The `$anchor`, the member `key` at `member`, recorded as a name of the schema `placed` within `base`. */
    #anchor(
        document: number,
        member: Node,
        at: Pointer,
        key: string,
        base: string,
        placed: number,
    ): void {
        const name = textOf(member);
        if (name === undefined || !/^[A-Za-z_][A-Za-z0-9._-]*$/.test(name)) {
            throw this.error('invalid', document, at, key);
        }
        const named = JSON.stringify([base, name]);
        if (this.#anchors.has(named)) {
            throw this.error('duplicate', document, at, key);
        }
        this.#anchors.set(named, placed);
    }

    /** The schemas the member `key` holds, at `member`, found. */
    #within(document: number, member: Node, at: Pointer, base: string, key: string): void {
        switch (holds(key)) {
            case 'nothing':
                return;
            case 'one':
                this.#walk(document, member, at, base, key);
                return;
            case 'list':
                if (member.kind === 'array' && member.children.length > 0) {
                    for (const [index, item] of member.children.entries()) {
                        this.#walk(document, item, at.child(String(index)), base, key);
                    }
                    return;
                }
                break;
            case 'named':
                if (member.kind === 'object') {
                    this.#distinct(document, member, at, key);
                    for (const named of member.children) {
                        this.#walk(document, named, at.child(named.name()), base, key);
                    }
                    return;
                }
                break;
        }
        throw this.error('invalid', document, at, key);
    }

    /**
     * Refuses an object of `node` with a key twice, at the later of the two, about `keyword`, or
     * the key itself where that is nothing.
     */
    #distinct(document: number, node: Node, pointer: Pointer, keyword: string | undefined): void {
        const hidden = node.children.find((member) => member.shadowed);
        if (hidden === undefined) {
            return;
        }
        const key = hidden.name();
        throw this.error('duplicate', document, pointer.child(key), keyword ?? key);
    }

    /** The schema at `node`, given its place among them. */
    #place(document: number, node: Node, pointer: Pointer, base: string): number {
        if (this.places.length >= this.limits.mostSchemas()) {
            const limit = this.limits.mostSchemas();
            throw this.error('too_large', document, pointer, undefined, { what: 'schemas', limit });
        }
        const id = this.places.length;
        this.#found.set(`${document}:${node.span[0]}`, id);
        this.places.push({ document, node, pointer, base });
        return id;
    }

    /** The schema the value `node` of the document `document` is, if it is one. */
    schemaAt(document: number, node: Node): number | undefined {
        return this.#found.get(`${document}:${node.span[0]}`);
    }

    /**
     * The schema at `node` of `document`, a value the index walked as a schema.
     *
     * @throws {RangeError} where it placed none there, which is a fault of this package
     */
    placedAt(document: number, node: Node): number {
        const id = this.schemaAt(document, node);
        if (id === undefined) {
            throw new RangeError(`no schema was placed at byte ${String(node.span[0])}`);
        }
        return id;
    }

    /**
     * The schema `reference` names, resolved against `base`: by a URI, and then by a JSON Pointer
     * within it or an anchor. `remote` where the URI is of no document or schema handed over, and
     * `unresolved` where what follows it names no schema.
     */
    reference(base: string, reference: string): number | 'remote' | 'unresolved' {
        const [uri, fragment] = cut(resolved(base, reference), '#');
        const resource = this.#resources.get(uri);
        if (resource === undefined) {
            return 'remote';
        }
        if (fragment === '') {
            return resource;
        }
        let pointer: Pointer;
        try {
            const decoded = percentDecodeText(fragment);
            if (!decoded.startsWith('/')) {
                return this.#anchors.get(JSON.stringify([uri, decoded])) ?? 'unresolved';
            }
            pointer = Pointer.parse(decoded, this.limits.json());
        } catch {
            return 'unresolved';
        }
        const place = held(this.places, resource);
        const text = held(this.texts, place.document);
        const whole = pointer
            .tokens()
            .reduce((joined, token) => joined.child(token), place.pointer);
        const node = pointed(text.document, whole);
        const found = node === undefined ? undefined : this.schemaAt(place.document, node);
        return found ?? 'unresolved';
    }
}

/**
 * The URI the document named `name` is reached by: `name` resolved against {@link BASE}, without a
 * fragment.
 */
export function uriOf(name: string): string {
    return cut(resolved(BASE, name), '#')[0];
}
