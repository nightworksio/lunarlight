// A schema read: every keyword of every schema found, each held as what a check asks of it, and
// every reference resolved.

import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { type Document, JsonError, type Node, Pointer, parse } from '@nightworksio/lunarlight-json';

import { checked, type Failure } from './check.ts';
import { type Kind, SchemaError } from './error.ts';
import { held, Index, type Place, type Text, textOf, uriOf } from './found.ts';
import { TYPES } from './keyword.ts';
import { Limits } from './limits.ts';
import type { Model } from './model.ts';
import { modelOf } from './modelled.ts';
import { DIVISOR_DIGITS, Decimal } from './number.ts';
import { Regex } from './regex.ts';
import { type Held, heldOf } from './value.ts';

/**
 * What each keyword of a schema asks, read once. A schema it names is named by its place among
 * them all.
 */
export interface Keywords {
    reference: number | undefined;
    types: number | undefined;
    constant: Held | undefined;
    enumeration: readonly Held[] | undefined;
    /** The strings of `enum`, which a string is looked up among at once. */
    strings: ReadonlySet<string>;
    multipleOf: Decimal | undefined;
    maximum: Decimal | undefined;
    exclusiveMaximum: Decimal | undefined;
    minimum: Decimal | undefined;
    exclusiveMinimum: Decimal | undefined;
    maxLength: number | undefined;
    minLength: number | undefined;
    pattern: Regex | undefined;
    maxItems: number | undefined;
    minItems: number | undefined;
    uniqueItems: boolean;
    prefixItems: readonly number[];
    items: number | undefined;
    contains: number | undefined;
    minContains: number | undefined;
    maxContains: number | undefined;
    maxProperties: number | undefined;
    minProperties: number | undefined;
    required: readonly string[];
    dependentRequired: (readonly [string, readonly string[]])[];
    properties: readonly (readonly [string, number])[];
    /** The names of `properties`, which a member's key is looked up among at once. */
    named: ReadonlySet<string>;
    patternProperties: (readonly [Regex, number])[];
    additionalProperties: number | undefined;
    propertyNames: number | undefined;
    dependentSchemas: readonly (readonly [string, number])[];
    allOf: readonly number[];
    anyOf: readonly number[];
    oneOf: readonly number[];
    not: number | undefined;
    when: number | undefined;
    then: number | undefined;
    otherwise: number | undefined;
    definitions: readonly (readonly [string, number])[];
    title: string | undefined;
    description: string | undefined;
    format: string | undefined;
    /** Every keyword it has, in the order they are written. */
    readonly present: string[];
    /**
     * The schemas it applies to the same value, which a cycle runs through, in the order they are
     * written.
     */
    readonly inPlace: number[];
}

/** One schema, read: `true`, which every value meets, `false`, which none does, or its keywords. */
export type Compiled = boolean | Keywords;

/** Keywords that ask nothing. */
function blank(): Keywords {
    return {
        reference: undefined,
        types: undefined,
        constant: undefined,
        enumeration: undefined,
        strings: new Set(),
        multipleOf: undefined,
        maximum: undefined,
        exclusiveMaximum: undefined,
        minimum: undefined,
        exclusiveMinimum: undefined,
        maxLength: undefined,
        minLength: undefined,
        pattern: undefined,
        maxItems: undefined,
        minItems: undefined,
        uniqueItems: false,
        prefixItems: [],
        items: undefined,
        contains: undefined,
        minContains: undefined,
        maxContains: undefined,
        maxProperties: undefined,
        minProperties: undefined,
        required: [],
        dependentRequired: [],
        properties: [],
        named: new Set(),
        patternProperties: [],
        additionalProperties: undefined,
        propertyNames: undefined,
        dependentSchemas: [],
        allOf: [],
        anyOf: [],
        oneOf: [],
        not: undefined,
        when: undefined,
        then: undefined,
        otherwise: undefined,
        definitions: [],
        title: undefined,
        description: undefined,
        format: undefined,
        present: [],
        inPlace: [],
    };
}

/**
 * A schema, read from one document or several, every keyword of it taken and every reference within
 * the documents it was read from.
 *
 * It holds nothing of the texts it was read from, so it is read once and checks any number of
 * values. Its JSON and inspection say how many documents and schemas it holds, and not what they
 * say.
 */
export class Schema {
    /** @internal Each schema, read. */
    readonly compiled: readonly Compiled[];
    /** @internal Where each schema is: its document and the JSON Pointer to it. */
    readonly places: readonly (readonly [number, Pointer])[];
    /** @internal The name of each document, as the caller gave it. */
    readonly documents: readonly string[];
    /** @internal The schema that is each document's own value. */
    readonly roots: readonly number[];
    /** @internal The schema checked against. */
    readonly entry: number;
    readonly #limits: Limits;

    private constructor(index: Index, compiled: readonly Compiled[], entry: number) {
        this.compiled = compiled;
        this.places = index.places.map((place) => [place.document, place.pointer] as const);
        this.documents = index.texts.map((text) => text.name);
        this.roots = [...index.roots];
        this.entry = entry;
        this.#limits = index.limits;
    }

    /**
     * The schema `text` is, read within the default {@link Limits}. Its document is named `""`, so
     * a `$ref` can name only a place within it.
     *
     * @throws {SchemaError} as {@link Schema.readAll} says
     */
    static read(text: string): Schema {
        return Schema.readAll('', [['', text]]);
    }

    /**
     * The schema the document named `entry` is, read with every document of `documents`, each a
     * name and its text, within `limits`.
     *
     * A name is a URI, or a path resolved against one of a scheme no other URI has, so
     * `defs/Panel.json` names `../Code.json` as `Code.json`. A `$ref` resolves against the URI of
     * its document, or of the nearest `$id` around it, to a document or a schema with an `$id`, and
     * then by its fragment, a JSON Pointer or an `$anchor`.
     *
     * @throws {SchemaError} of the kind `json` where a document is not JSON within the limits;
     * `untaken` where a schema anywhere in them uses a keyword not taken; `dialect`, `invalid` and
     * `pattern` where one holds what it does not take; `remote` where a `$ref` names a document not
     * handed over, or `entry` is none of them; `unresolved` where it names no schema within one;
     * `duplicate` where two documents or `$id`s name one URI, or an object has a key twice; `cycle`
     * where a schema reaches itself without reading into the value; and `too_large` where there are
     * more documents, schemas or instructions of a pattern than the limits take. Each is the first
     * found, in the order the documents are given and their text is written.
     */
    static readAll(
        entry: string,
        documents: readonly (readonly [string, string])[],
        limits: Limits = new Limits(),
    ): Schema {
        const past = documents[limits.mostDocuments()];
        if (past !== undefined) {
            throw new SchemaError('too_large', { document: past[0] });
        }
        const json = limits.json();
        const texts: Text[] = documents.map(([name, text]) => {
            let document: Document;
            try {
                document = parse(text, json);
            } catch (error) {
                // Reading a text throws nothing but why it is no JSON.
                throw new SchemaError('json', { document: name, offset: (error as JsonError).at });
            }
            return { name, uri: uriOf(name), document };
        });
        const first = documents.findIndex(([name]) => name === entry);
        if (first < 0) {
            throw new SchemaError('remote', { document: entry });
        }
        const index = new Index(texts, limits);
        const compiled = index.places.map((place) => readSchema(index, place));
        const schema = new Schema(index, compiled, held(index.roots, first));
        schema.#acyclic();
        return schema;
    }

    /** The limits it was read within, which a check is held to too. */
    limits(): Limits {
        return this.#limits;
    }

    /**
     * `text` read as JSON and held to the schema, within the limits it was read within. Nothing
     * where it meets it, and otherwise the first place it does not.
     *
     * @throws {SchemaError} of the kind `json` where `text` is not JSON within the limits,
     * `too_deep` where the check applies more schemas within each other than they take, and
     * `too_much` where it does more work
     */
    check(text: string): Failure | undefined {
        return checked(this, text);
    }

    /**
     * Its types: every named one, and the type of the document it checks.
     *
     * @throws {SchemaError} of the kind `unmodelled` at a keyword or a shape that has no type,
     * `duplicate` where two types have one name, and `too_deep` where types are written in place
     * deeper than the limits' nesting
     */
    model(): Model {
        return modelOf(this);
    }

    /**
     * @internal An error of `kind` at the schema `id`, about `keyword`, at the keyword's place
     * where it names one.
     */
    error(kind: Kind, id: number, keyword?: string): SchemaError {
        const [document, at] = this.place(id);
        return new SchemaError(kind, {
            document,
            at: (keyword === undefined ? at : at.child(keyword)).toString(),
            keyword,
        });
    }

    /**
     * @internal The name of the document the schema `id` is in, and the JSON Pointer to it there.
     *
     * @throws {RangeError} where it holds no schema `id`
     */
    place(id: number): readonly [string, Pointer] {
        const [document, at] = held(this.places, id);
        return [held(this.documents, document), at];
    }

    /** @internal The keywords of the schema `id`, where it is an object. */
    keywords(id: number): Keywords | undefined {
        const one = this.compiled[id];
        return typeof one === 'object' ? one : undefined;
    }

    /**
     * Refuses a schema that reaches itself through the schemas each applies to the same value, at
     * the first that is reached again, in the order a walk from each schema in turn reaches them.
     */
    #acyclic(): void {
        const UNSEEN = 0;
        const OPEN = 1;
        const DONE = 2;
        const state = new Uint8Array(this.compiled.length);
        for (let start = 0; start < this.compiled.length; start += 1) {
            if (state[start] !== UNSEEN) {
                continue;
            }
            const stack: [number, number][] = [[start, 0]];
            state[start] = OPEN;
            for (let top = stack.at(-1); top !== undefined; top = stack.at(-1)) {
                const [id, next] = top;
                const to = this.keywords(id)?.inPlace[next];
                if (to === undefined) {
                    state[id] = DONE;
                    stack.pop();
                    continue;
                }
                top[1] = next + 1;
                if (state[to] === OPEN) {
                    throw this.error('cycle', to);
                }
                if (state[to] === UNSEEN) {
                    state[to] = OPEN;
                    stack.push([to, 0]);
                }
            }
        }
    }

    /** How many documents it was read from and how many schemas it holds, and not what they say. */
    toJSON(): { readonly documents: number; readonly schemas: number } {
        return { documents: this.documents.length, schemas: this.compiled.length };
    }
}

inspectedAs(Schema, 'Schema', (one) => one.toJSON());

/** The schema at `place` of `index`, read. */
function readSchema(index: Index, place: Place): Compiled {
    // The index places a schema only where it is a boolean or an object.
    if (place.node.kind !== 'object') {
        return place.node.said === true;
    }
    const reader = new Reader(index, place.document, place.base, place.pointer);
    for (const member of place.node.children) {
        reader.member(member);
    }
    return reader.keywords;
}

/** What reads the keywords of one schema. */
class Reader {
    readonly keywords: Keywords = blank();
    readonly #index: Index;
    readonly #document: number;
    readonly #base: string;
    readonly #pointer: Pointer;

    constructor(index: Index, document: number, base: string, pointer: Pointer) {
        this.#index = index;
        this.#document = document;
        this.#base = base;
        this.#pointer = pointer;
    }

    /** An error of `kind` at the keyword `key`, or at what is named `name` within it. */
    #error(kind: Kind, key: string, name?: string): SchemaError {
        const at = this.#pointer.child(key);
        const named = name === undefined ? at : at.child(name);
        return this.#index.error(kind, this.#document, named, key);
    }

    /** The schema `node` is, which the index found. */
    #schema(key: string, node: Node): number {
        const id = this.#index.schemaAt(this.#document, node);
        if (id === undefined) {
            throw this.#error('invalid', key);
        }
        return id;
    }

    /** Each schema of the list or object `node`, with its name or index. */
    #schemas(key: string, node: Node): (readonly [string, number])[] {
        return node.children.map(
            (child, at) => [child.key?.name ?? String(at), this.#schema(key, child)] as const,
        );
    }

    /** The ids of the schemas of the list `node`. */
    #ids(key: string, node: Node): number[] {
        return this.#schemas(key, node).map(([, id]) => id);
    }

    /** The number `node` is. */
    #number(key: string, node: Node): Decimal {
        const number =
            node.kind === 'number' && typeof node.said === 'string'
                ? Decimal.read(node.said)
                : undefined;
        if (number === undefined) {
            throw this.#error('invalid', key);
        }
        return number;
    }

    /** The whole number not below zero `node` is. */
    #count(key: string, node: Node): number {
        const count = this.#number(key, node).count();
        if (count === undefined) {
            throw this.#error('invalid', key);
        }
        return count;
    }

    /** The strings the array `node` holds. */
    #strings(key: string, node: Node): string[] {
        if (node.kind !== 'array') {
            throw this.#error('invalid', key);
        }
        return node.children.map((item) => {
            const text = textOf(item);
            if (text === undefined) {
                throw this.#error('invalid', key);
            }
            return text;
        });
    }

    /** `pattern`, compiled. */
    #regex(key: string, name: string | undefined, pattern: string): Regex {
        const regex = Regex.compile(pattern, this.#index.limits.mostPattern());
        if (typeof regex === 'string') {
            throw this.#error(regex, key, name);
        }
        return regex;
    }

    /** The member `member` read into what it asks. */
    member(member: Node): void {
        const key = member.name();
        const keywords = this.keywords;
        // The index refused a key that is not taken.
        keywords.present.push(key);
        switch (key) {
            case '$ref': {
                const reference = textOf(member);
                if (reference === undefined) {
                    throw this.#error('invalid', key);
                }
                const id = this.#index.reference(this.#base, reference);
                if (typeof id === 'string') {
                    throw this.#error(id, key);
                }
                keywords.reference = id;
                keywords.inPlace.push(id);
                return;
            }
            case 'type':
                keywords.types = this.#types(member);
                return;
            case 'const':
                keywords.constant = heldOf(member);
                return;
            case 'enum':
                if (member.kind !== 'array') {
                    throw this.#error('invalid', key);
                }
                keywords.enumeration = member.children.map(heldOf);
                keywords.strings = new Set(
                    keywords.enumeration.flatMap(({ said }) =>
                        said.kind === 'string' ? [said.text] : [],
                    ),
                );
                return;
            case 'multipleOf': {
                const divisor = this.#number(key, member);
                if (divisor.isZero() || divisor.isNegative()) {
                    throw this.#error('invalid', key);
                }
                if (divisor.precision() > DIVISOR_DIGITS) {
                    throw this.#error('too_large', key);
                }
                keywords.multipleOf = divisor;
                return;
            }
            case 'maximum':
                keywords.maximum = this.#number(key, member);
                return;
            case 'exclusiveMaximum':
                keywords.exclusiveMaximum = this.#number(key, member);
                return;
            case 'minimum':
                keywords.minimum = this.#number(key, member);
                return;
            case 'exclusiveMinimum':
                keywords.exclusiveMinimum = this.#number(key, member);
                return;
            case 'maxLength':
                keywords.maxLength = this.#count(key, member);
                return;
            case 'minLength':
                keywords.minLength = this.#count(key, member);
                return;
            case 'maxItems':
                keywords.maxItems = this.#count(key, member);
                return;
            case 'minItems':
                keywords.minItems = this.#count(key, member);
                return;
            case 'maxContains':
                keywords.maxContains = this.#count(key, member);
                return;
            case 'minContains':
                keywords.minContains = this.#count(key, member);
                return;
            case 'maxProperties':
                keywords.maxProperties = this.#count(key, member);
                return;
            case 'minProperties':
                keywords.minProperties = this.#count(key, member);
                return;
            case 'pattern': {
                const pattern = textOf(member);
                if (pattern === undefined) {
                    throw this.#error('invalid', key);
                }
                keywords.pattern = this.#regex(key, undefined, pattern);
                return;
            }
            case 'uniqueItems':
                if (member.kind !== 'bool') {
                    throw this.#error('invalid', key);
                }
                keywords.uniqueItems = member.said === true;
                return;
            case 'required':
                keywords.required = this.#strings(key, member);
                return;
            case 'dependentRequired':
                if (member.kind !== 'object') {
                    throw this.#error('invalid', key);
                }
                for (const named of member.children) {
                    keywords.dependentRequired.push([named.name(), this.#strings(key, named)]);
                }
                return;
            case 'prefixItems':
                keywords.prefixItems = this.#ids(key, member);
                return;
            case 'items':
                keywords.items = this.#schema(key, member);
                return;
            case 'contains':
                keywords.contains = this.#schema(key, member);
                return;
            case 'properties':
                keywords.properties = this.#schemas(key, member);
                keywords.named = new Set(keywords.properties.map(([name]) => name));
                return;
            case 'patternProperties':
                for (const [name, id] of this.#schemas(key, member)) {
                    keywords.patternProperties.push([this.#regex(key, name, name), id]);
                }
                return;
            case 'additionalProperties':
                keywords.additionalProperties = this.#schema(key, member);
                return;
            case 'propertyNames':
                keywords.propertyNames = this.#schema(key, member);
                return;
            case 'dependentSchemas':
                keywords.dependentSchemas = this.#schemas(key, member);
                keywords.inPlace.push(...keywords.dependentSchemas.map(([, id]) => id));
                return;
            case 'allOf':
                keywords.allOf = this.#ids(key, member);
                keywords.inPlace.push(...keywords.allOf);
                return;
            case 'anyOf':
                keywords.anyOf = this.#ids(key, member);
                keywords.inPlace.push(...keywords.anyOf);
                return;
            case 'oneOf':
                keywords.oneOf = this.#ids(key, member);
                keywords.inPlace.push(...keywords.oneOf);
                return;
            case 'not':
                keywords.not = this.#inPlace(key, member);
                return;
            case 'if':
                keywords.when = this.#inPlace(key, member);
                return;
            case 'then':
                keywords.then = this.#inPlace(key, member);
                return;
            case 'else':
                keywords.otherwise = this.#inPlace(key, member);
                return;
            case '$defs':
                keywords.definitions = this.#schemas(key, member);
                return;
            case 'title':
                keywords.title = textOf(member);
                return;
            case 'description':
                keywords.description = textOf(member);
                return;
            case 'format':
                keywords.format = textOf(member);
                return;
            default:
                return;
        }
    }

    /** The schema `node` is, which is applied to the same value. */
    #inPlace(key: string, node: Node): number {
        const id = this.#schema(key, node);
        this.keywords.inPlace.push(id);
        return id;
    }

    /** The set of types `type` names, as one name or a list of them. */
    #types(member: Node): number {
        const bit = (name: string | undefined): number | undefined =>
            TYPES.find(([known]) => known === name)?.[1];
        if (member.kind === 'string') {
            const one = bit(textOf(member));
            if (one !== undefined) {
                return one;
            }
        } else if (member.kind === 'array' && member.children.length > 0) {
            let set = 0;
            for (const item of member.children) {
                const one = bit(textOf(item));
                if (one === undefined) {
                    throw this.#error('invalid', 'type');
                }
                set |= one;
            }
            return set;
        }
        throw this.#error('invalid', 'type');
    }
}
