// A schema read: every keyword of every schema found, each held as what a check asks of it, and
// every reference resolved.

import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { type Document, JsonError, type Node, Pointer, parse } from '@nightworksio/lunarlight-json';
import { append, itemAt, thrownAs } from '@nightworksio/lunarlight-shared';

import { checked, checkedEvery, type Every, type Failure } from './check.ts';
import { type Kind, type Past, SchemaError } from './error.ts';
import { Index, type Place, type Text, textOf, uriOf } from './found.ts';
import { TYPES, taken } from './keyword.ts';
import { Limits } from './limits.ts';
import type { Model, Preset } from './model.ts';
import { modelOf } from './modelled.ts';
import { MOST_DIVISOR_DIGITS, Decimal } from './number.ts';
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
    /** `if`. */
    when: number | undefined;
    /** `then`, which a value that meets `if` is held to. */
    whenMet: number | undefined;
    /** `else`. */
    otherwise: number | undefined;
    definitions: readonly (readonly [string, number])[];
    /** `contentSchema`, what a text holds as it is read, which asserts nothing. */
    content: number | undefined;
    title: string | undefined;
    description: string | undefined;
    format: string | undefined;
    /** What `default` says, as far as a type holds one. */
    preset: Preset | undefined;
    /** Whether the keyword the caller marks a secret by says it is one. */
    secret: boolean;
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

/**
 * @internal Whether `text` is of `format`, a `regex` compiled to at most `pattern` instructions, or
 * `undefined` where the format asserts nothing: what `./formats` gives a schema that asserts them.
 */
export type Formats = (format: string, text: string, pattern: number) => boolean | undefined;

/** The parts of a schema, which one that asserts formats shares with the one it was made of. */
interface Parts {
    readonly compiled: readonly Compiled[];
    readonly places: readonly (readonly [number, Pointer])[];
    readonly documents: readonly string[];
    readonly roots: readonly number[];
    readonly entry: number;
    readonly limits: Limits;
    readonly formats: Formats | undefined;
}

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
        whenMet: undefined,
        otherwise: undefined,
        definitions: [],
        content: undefined,
        title: undefined,
        description: undefined,
        format: undefined,
        preset: undefined,
        secret: false,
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
    /** @internal What reads `format` as an assertion, where the schema asserts it. */
    readonly formats: Formats | undefined;
    readonly #limits: Limits;

    private constructor(parts: Parts) {
        this.compiled = parts.compiled;
        this.places = parts.places;
        this.documents = parts.documents;
        this.roots = parts.roots;
        this.entry = parts.entry;
        this.#limits = parts.limits;
        this.formats = parts.formats;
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
     *
     * `secret` is the keyword the caller marks a secret by, such as `x-secret`: one that is taken
     * beside the others, says `true` or `false` and nothing else, which is `invalid`, and asserts
     * nothing of a value. The {@link Schema.model} of the schema has what is so marked as a `secret`
     * type.
     */
    static readAll(
        entry: string,
        documents: readonly (readonly [string, string])[],
        limits: Limits = new Limits(),
        secret?: string,
    ): Schema {
        const past = documents[limits.mostDocuments()];
        if (past !== undefined) {
            const limit = limits.mostDocuments();
            throw new SchemaError(
                'too_large',
                { document: past[0] },
                { what: 'documents', most: limit },
            );
        }
        const json = limits.json();
        const texts: Text[] = documents.map(([name, text]) => {
            let document: Document;
            try {
                document = parse(text, json);
            } catch (error) {
                // Reading a text throws nothing but why it is no JSON.
                throw SchemaError.json(thrownAs(error, JsonError), name, limits);
            }
            return { name, uri: uriOf(name), document };
        });
        const first = documents.findIndex(([name]) => name === entry);
        if (first < 0) {
            throw new SchemaError('remote', { document: entry });
        }
        const index = new Index(texts, limits, secret);
        const compiled = index.places.map((place) => readSchema(index, place));
        const schema = new Schema({
            compiled,
            places: index.places.map((place) => [place.document, place.pointer] as const),
            documents: index.texts.map((text) => text.name),
            roots: [...index.roots],
            entry: itemAt(index.roots, first),
            limits,
            formats: undefined,
        });
        schema.#acyclic();
        return schema;
    }

    /** The limits it was read within, which a check is held to too. */
    limits(): Limits {
        return this.#limits;
    }

    /**
     * Whether `format` asserts: whether it is a schema `assertingFormats` of
     * `@nightworksio/lunarlight-schema/formats` made.
     */
    assertsFormats(): boolean {
        return this.formats !== undefined;
    }

    /** @internal The same schema, with `format` read as an assertion by `formats`. */
    asserting(formats: Formats): Schema {
        return new Schema({
            compiled: this.compiled,
            places: this.places,
            documents: this.documents,
            roots: this.roots,
            entry: this.entry,
            limits: this.#limits,
            formats,
        });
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
     * `text` read as JSON and held to the schema, within the limits it was read within: every
     * place it is off, at most `most` of them, each with the first keyword it does not meet there.
     *
     * Where {@link Schema.check} answers nothing, this answers no place, and where it answers a
     * failure, this answers one place at least. The check stops at the first place past `most`,
     * and says that it did, so a value written to be off everywhere costs no more than `most`
     * places.
     *
     * @throws {SchemaError} as {@link Schema.check} says
     */
    checkEvery(text: string, most: number): Every {
        return checkedEvery(this, text, most);
    }

    /**
     * Its types: every named one, and the type of the document it checks.
     *
     * @throws {SchemaError} of the kind `unmodelled` at a keyword or a shape that has no type,
     * `duplicate` where two types have one name, `too_deep` where types are written in place
     * deeper than the limits' nesting, and `too_much` where the types written are more work than
     * the limits take
     */
    model(): Model {
        return modelOf(this);
    }

    /**
     * @internal An error of `kind` at the schema `id`, about `keyword`, at the keyword's place
     * where it names one.
     */
    error(kind: Kind, id: number, keyword?: string, past?: Past): SchemaError {
        const [document, at] = this.place(id);
        const named = keyword === undefined ? at : at.child(keyword);
        return new SchemaError(kind, { document, at: named.toString(), keyword }, past);
    }

    /**
     * @internal The name of the document the schema `id` is in, and the JSON Pointer to it there.
     *
     * @throws {RangeError} where it holds no schema `id`
     */
    place(id: number): readonly [string, Pointer] {
        const [document, at] = itemAt(this.places, id);
        return [itemAt(this.documents, document), at];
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
        // A walk from a schema an earlier one reached finds every schema it reaches done, and ends.
        for (const start of this.compiled.keys()) {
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

/** The keywords that hold a number, each read into the field of its name. */
const BOUNDS: ReadonlySet<'maximum' | 'exclusiveMaximum' | 'minimum' | 'exclusiveMinimum'> =
    new Set(['maximum', 'exclusiveMaximum', 'minimum', 'exclusiveMinimum'] as const);

/** The keywords that hold a count, each read into the field of its name. */
const COUNTS: ReadonlySet<
    | 'maxLength'
    | 'minLength'
    | 'maxItems'
    | 'minItems'
    | 'maxContains'
    | 'minContains'
    | 'maxProperties'
    | 'minProperties'
> = new Set([
    'maxLength',
    'minLength',
    'maxItems',
    'minItems',
    'maxContains',
    'minContains',
    'maxProperties',
    'minProperties',
] as const);

/**
 * The keywords that hold one schema, applied to parts of the value, each read into the field of
 * its name.
 */
const PARTS: ReadonlySet<'items' | 'contains' | 'additionalProperties' | 'propertyNames'> = new Set(
    ['items', 'contains', 'additionalProperties', 'propertyNames'] as const,
);

/** The keywords that hold a text, which tells of a value and asks nothing of it. */
const TEXTS: ReadonlySet<'title' | 'description' | 'format'> = new Set([
    'title',
    'description',
    'format',
] as const);

/**
 * The keywords that hold a list of schemas, each applied to the same value, each read into the
 * field of its name.
 */
const ALL_IN_PLACE: ReadonlySet<'allOf' | 'anyOf' | 'oneOf'> = new Set([
    'allOf',
    'anyOf',
    'oneOf',
] as const);

/** The keywords that hold one schema applied to the same value, and the field each is read into. */
const IN_PLACE: ReadonlyMap<string, 'not' | 'when' | 'whenMet' | 'otherwise'> = new Map([
    ['not', 'not'],
    ['if', 'when'],
    ['then', 'whenMet'],
    ['else', 'otherwise'],
] as const);

/** Whether `key` is one of `set`. */
function isOf<Key extends string>(set: ReadonlySet<Key>, key: string): key is Key {
    return (set as ReadonlySet<string>).has(key);
}

/** What the `default` `node` says, as far as a type holds one. */
function presetOf(node: Node): Preset {
    switch (node.kind) {
        case 'null':
            return { kind: 'constant', value: { kind: 'null' } };
        case 'bool':
            return { kind: 'constant', value: { kind: 'bool', value: node.said === true } };
        case 'number':
            return { kind: 'constant', value: { kind: 'number', written: String(node.said) } };
        case 'string':
            return { kind: 'constant', value: { kind: 'string', text: String(node.said) } };
        case 'array':
            return node.children.length === 0 ? { kind: 'empty_list' } : { kind: 'other' };
        case 'object':
            return node.children.length === 0 ? { kind: 'empty_map' } : { kind: 'other' };
    }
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
    #error(kind: Kind, key: string, name?: string, past?: Past): SchemaError {
        const at = this.#pointer.child(key);
        const named = name === undefined ? at : at.child(name);
        return this.#index.error(kind, this.#document, named, key, past);
    }

    /** The schema `node` is, which the index found. */
    #schema(node: Node): number {
        // The index walked every value a keyword holds schemas at, and refused one that is none.
        return this.#index.placedAt(this.#document, node);
    }

    /** Each schema of the list or object `node`, with its name or index. */
    #schemas(node: Node): (readonly [string, number])[] {
        return node.children.map(
            (child, at) => [child.key?.name ?? String(at), this.#schema(child)] as const,
        );
    }

    /** The ids of the schemas of the list `node`. */
    #ids(node: Node): number[] {
        return this.#schemas(node).map(([, id]) => id);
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
        const most = this.#index.limits.mostPattern();
        const regex = Regex.compile(pattern, most);
        if (typeof regex === 'string') {
            const past = regex === 'too_large' ? ({ what: 'pattern', most } as const) : undefined;
            throw this.#error(regex, key, name, past);
        }
        return regex;
    }

    /**
     * The member `member` read into what it asks: a keyword of a kind many share is read into the
     * field of its name, as each of its kind is, and any other as its own.
     */
    member(member: Node): void {
        const key = member.name();
        const keywords = this.keywords;
        if (key === this.#index.marker) {
            if (member.kind !== 'bool') {
                throw this.#error('invalid', key);
            }
            keywords.secret = member.said === true;
            if (!taken(key)) {
                return;
            }
        }
        if (key === 'default') {
            keywords.preset = presetOf(member);
        }
        // The index refused a key that is not taken.
        keywords.present.push(key);
        const inPlace = IN_PLACE.get(key);
        if (isOf(BOUNDS, key)) {
            keywords[key] = this.#number(key, member);
        } else if (isOf(COUNTS, key)) {
            keywords[key] = this.#count(key, member);
        } else if (isOf(PARTS, key)) {
            keywords[key] = this.#schema(member);
        } else if (isOf(TEXTS, key)) {
            keywords[key] = textOf(member);
        } else if (isOf(ALL_IN_PLACE, key)) {
            keywords[key] = this.#ids(member);
            append(keywords.inPlace, keywords[key]);
        } else if (inPlace === undefined) {
            this.#own(key, member);
        } else {
            keywords[inPlace] = this.#inPlace(member);
        }
    }

    /** The keyword `key`, which asks what no other does, read from `member`. */
    #own(key: string, member: Node): void {
        const keywords = this.keywords;
        switch (key) {
            case '$ref':
                keywords.reference = this.#reference(key, member);
                keywords.inPlace.push(keywords.reference);
                return;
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
                keywords.strings = stringsOf(keywords.enumeration);
                return;
            case 'multipleOf':
                keywords.multipleOf = this.#divisor(key, member);
                return;
            case 'pattern':
                keywords.pattern = this.#regex(key, undefined, this.#text(key, member));
                return;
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
                keywords.dependentRequired = this.#needs(key, member);
                return;
            case 'prefixItems':
                keywords.prefixItems = this.#ids(member);
                return;
            case 'properties':
                keywords.properties = this.#schemas(member);
                keywords.named = new Set(keywords.properties.map(([name]) => name));
                return;
            case 'patternProperties':
                keywords.patternProperties = this.#schemas(member).map(
                    ([name, id]) => [this.#regex(key, name, name), id] as const,
                );
                return;
            case 'dependentSchemas':
                keywords.dependentSchemas = this.#schemas(member);
                append(
                    keywords.inPlace,
                    keywords.dependentSchemas.map(([, id]) => id),
                );
                return;
            case '$defs':
                keywords.definitions = this.#schemas(member);
                return;
            case 'contentSchema':
                keywords.content = this.#schema(member);
                return;
        }
    }

    /** The string `node` is. */
    #text(key: string, node: Node): string {
        const text = textOf(node);
        if (text === undefined) {
            throw this.#error('invalid', key);
        }
        return text;
    }

    /** The schema the `$ref` `node` names. */
    #reference(key: string, node: Node): number {
        const id = this.#index.reference(this.#base, this.#text(key, node));
        if (typeof id === 'string') {
            throw this.#error(id, key);
        }
        return id;
    }

    /** The number above zero `node` is, of no more digits than a check divides by. */
    #divisor(key: string, node: Node): Decimal {
        const divisor = this.#number(key, node);
        if (divisor.isZero() || divisor.isNegative()) {
            throw this.#error('invalid', key);
        }
        if (divisor.precision() > MOST_DIVISOR_DIGITS) {
            throw this.#error('too_large', key, undefined, {
                what: 'digits',
                most: MOST_DIVISOR_DIGITS,
            });
        }
        return divisor;
    }

    /** The names each member of the object `node` needs beside it, as `dependentRequired` lists. */
    #needs(key: string, node: Node): (readonly [string, readonly string[]])[] {
        if (node.kind !== 'object') {
            throw this.#error('invalid', key);
        }
        return node.children.map((named) => [named.name(), this.#strings(key, named)] as const);
    }

    /** The schema `node` is, which is applied to the same value. */
    #inPlace(node: Node): number {
        const id = this.#schema(node);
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

/** The strings among `values`. */
function stringsOf(values: readonly Held[]): Set<string> {
    const strings = new Set<string>();
    for (const { said } of values) {
        if (said.kind === 'string') {
            strings.add(said.text);
        }
    }
    return strings;
}
