// A schema read into its types, as the Rust crate reads them.

import { append, byBytes } from '@nightworksio/lunarlight-shared';

import type { Keywords, Schema } from './compile.ts';
import { SchemaError } from './error.ts';
import { held } from './found.ts';
import { TYPES } from './keyword.ts';
import {
    type Constant,
    type Definition,
    type Field,
    Model,
    type Preset,
    type Rest,
    type Shape,
    same,
    type Struct,
    type Type,
    type Variant,
} from './model.ts';
import { characters, type Held } from './value.ts';

/** The keywords that have no place in a type, refused by name. */
const UNMODELLED: ReadonlySet<string> = new Set([
    'not',
    'if',
    'then',
    'else',
    'contains',
    'minContains',
    'maxContains',
    'patternProperties',
    'propertyNames',
    'dependentSchemas',
    'dependentRequired',
]);

/**
 * The keywords that say what a value is, beside which a `$ref` or a lone `allOf` would say it
 * twice.
 */
const SHAPING: ReadonlySet<string> = new Set([
    'type',
    'const',
    'enum',
    'properties',
    'additionalProperties',
    'items',
    'prefixItems',
    'allOf',
    'anyOf',
    'oneOf',
    '$ref',
]);

/**
 * The keywords a document's value may have and still be no type of its own, but a list of
 * `$defs`.
 */
const ONLY_DEFINITIONS: ReadonlySet<string> = new Set([
    '$schema',
    '$id',
    '$anchor',
    '$defs',
    '$comment',
    'title',
    'description',
]);

/** Any value. */
const ANY: Type = { kind: 'any' };

/**
 * `type` as a secret: where it may be null, what it is where it is not, as that it is null is no
 * secret of its own, and `null` alone holds none.
 */
function secret(type: Type): Type {
    switch (type.kind) {
        case 'null':
        case 'secret':
            return type;
        case 'nullable':
            return { kind: 'nullable', inner: secret(type.inner) };
        default:
            return { kind: 'secret', inner: type };
    }
}

/** `fields`, each a secret, which has no default, and every other member one. */
function secretStruct({ fields, rest }: Struct): Struct {
    return {
        fields: fields.map((field) => ({
            ...field,
            type: secret(field.type),
            preset: undefined,
        })),
        rest: secretRest(rest),
    };
}

/** What other members `rest` lets an object have, each a secret: of any value where any is let. */
function secretRest(rest: Rest): Rest {
    switch (rest.kind) {
        case 'closed':
            return rest;
        case 'open':
            return { kind: 'typed', type: secret(ANY) };
        case 'typed':
            return { kind: 'typed', type: secret(rest.type) };
    }
}

/**
 * Each schema `keywords` holds within the value that its type is not read of: beside a union or a
 * closed set, of a type it does not name, or of what a text holds. A mark in one of them is then on
 * the whole value, as it is on no part of its type.
 */
function unread(keywords: Keywords): number[] {
    const { types, properties, prefixItems, items, additionalProperties, content } = keywords;
    const fields = properties.map(([, id]) => id);
    const rest = additionalProperties === undefined ? [] : [additionalProperties];
    const places = items === undefined ? prefixItems : [...prefixItems, items];
    const held = content === undefined ? [] : [content];
    if (keywords.anyOf.length > 0 || keywords.oneOf.length > 0) {
        // Fields beside a union are each option's, and what other members it has with them.
        return [...held, ...places, ...(fields.length > 0 ? [] : rest)];
    }
    if (keywords.enumeration !== undefined || keywords.constant !== undefined) {
        return [...held, ...places, ...fields, ...rest];
    }
    const object = types === undefined ? fields.length + rest.length > 0 : (types & 4) !== 0;
    const array = types === undefined ? !object : (types & 8) !== 0;
    return [...held, ...(object ? [] : [...fields, ...rest]), ...(array ? [] : places)];
}

/** @internal The types of `schema`, as {@link Schema.model} says. */
export function modelOf(schema: Schema): Model {
    const names = new Map<number, string>();
    const taken = new Map<string, number>();
    const name = (id: number, called: string): void => {
        if (taken.has(called)) {
            throw schema.error('duplicate', id);
        }
        taken.set(called, id);
        names.set(id, called);
    };
    for (const id of schema.compiled.keys()) {
        const document = schema.roots.indexOf(id);
        const keywords = schema.keywords(id);
        if (document >= 0) {
            const stem = stemOf(held(schema.documents, document));
            const typed = keywords?.present.some((key) => !ONLY_DEFINITIONS.has(key)) === true;
            if (typed && stem !== '') {
                name(id, stem);
            }
        }
        for (const [called, definition] of keywords?.definitions ?? []) {
            name(definition, called);
        }
    }
    const reader = new Reader(schema, names);
    const definitions = [...taken]
        .sort(([one], [other]) => byBytes(one, other))
        .map(([called, id]): Definition => {
            const body = reader.body(id);
            const shape: Shape =
                body.kind === 'inline' ? body.shape : { kind: 'alias', type: body };
            return { name: called, doc: reader.doc(id), shape };
        });
    return new Model(definitions, reader.refer(schema.entry));
}

/** The last segment of a document's name, without its extension. */
function stemOf(name: string): string {
    const last = name.slice(name.lastIndexOf('/') + 1);
    const dot = last.lastIndexOf('.');
    return dot > 0 ? last.slice(0, dot) : last;
}

/**
 * One of the options of a union, with the fields written beside the union joined to its own, or
 * the fields of the schema it is a `$ref` to.
 */
interface Branch {
    /** The option's `description` or `title`, or else that of the schema it is a `$ref` to. */
    readonly doc: string | undefined;
    readonly properties: readonly Joined[];
    readonly required: readonly string[];
    readonly additional: number | undefined;
    /** Whether `additional` took the place of one that marks a secret. */
    readonly hidden: boolean;
    /**
     * Whether the schema it stands for reads as an object and nothing else, which only a branch
     * that may hold a tag is.
     */
    readonly object: boolean;
    /** Whether the option, or a schema it reaches by references alone, is marked a secret. */
    readonly secret: boolean;
}

/**
 * A property: its name, its schema, and whether that took the place of one that marks a secret,
 * which it then is.
 */
type Joined = readonly [name: string, schema: number, hidden: boolean];

/** A tagged union's tag, and each of its branches with the value it holds under the tag. */
interface Tagging {
    readonly tag: string;
    readonly variants: readonly (readonly [Branch, string])[];
}

/**
 * Whether an option of a union is its null option: `"type": "null"` and nothing else that says
 * what a value is. An option that says more is read as any other, so what it says beside is
 * refused as it is anywhere else.
 */
function isNull(keywords: Keywords): boolean {
    return (
        keywords.types === 1 &&
        keywords.present.every(
            (key) => key === 'type' || !(SHAPING.has(key) || UNMODELLED.has(key)),
        )
    );
}

/**
 * Whether a schema reads as an object alone: one with no `type` but `object`, and nothing beside
 * that reads it as another shape.
 */
function isObject(keywords: Keywords): boolean {
    return (
        keywords.reference === undefined &&
        keywords.allOf.length === 0 &&
        keywords.anyOf.length === 0 &&
        keywords.oneOf.length === 0 &&
        keywords.enumeration === undefined &&
        keywords.constant === undefined &&
        (keywords.types === undefined || keywords.types === 4)
    );
}

/** Whether `keywords` has a keyword other than `besides` that says what a value is. */
function shapesBesides(keywords: Keywords, besides: string): boolean {
    return keywords.present.some((key) => key !== besides && SHAPING.has(key));
}

/** Each schema `keywords` holds within the value it is of, or refers to. */
function withinOf(keywords: Keywords): number[] {
    const { reference, items, additionalProperties, content } = keywords;
    return [
        ...[reference, items, additionalProperties, content].filter((id) => id !== undefined),
        ...keywords.prefixItems,
        ...keywords.properties.map(([, id]) => id),
        ...keywords.allOf,
        ...keywords.anyOf,
        ...keywords.oneOf,
    ];
}

/** `type`, or `type` or `null` where `nullable`. */
function nullableIf(nullable: boolean, type: Type): Type {
    return nullable ? { kind: 'nullable', inner: type } : type;
}

/**
 * The options of an untagged union, where each is a closed set one closed set of all their
 * values, each once.
 */
function mergedEnums(types: readonly Type[]): readonly Type[] {
    if (!types.every((one) => one.kind === 'enum')) {
        return types;
    }
    const values: Constant[] = [];
    for (const value of types.flatMap((one) => one.values)) {
        if (!values.some((known) => same(known, value))) {
            values.push(value);
        }
    }
    return [{ kind: 'enum', values }];
}

/** The characters of `text`, and none where there is none. */
function textWeight(text: string | undefined): number {
    return text === undefined ? 0 : characters(text);
}

/**
 * @internal What a type costs to write: one for it and for each type in it, each field, each variant and each
 * constant, and the characters of each name, doc, tag, format and constant it holds. A type is as
 * large as this, so work spent by it bounds what a model holds.
 */
export function weight(type: Type): number {
    switch (type.kind) {
        case 'any':
        case 'null':
        case 'boolean':
            return 1;
        case 'integer':
        case 'number':
        case 'string':
            return 1 + textWeight(type.format);
        case 'enum':
            return type.values.reduce((sum, value) => sum + constantWeight(value), 1);
        case 'list':
            return 1 + weight(type.item);
        case 'map':
            return 1 + weight(type.value);
        case 'nullable':
        case 'secret':
            return 1 + weight(type.inner);
        case 'tuple':
            return 1 + weights(type.items);
        case 'named':
            return 1 + characters(type.name);
        case 'inline':
            return 1 + shapeWeight(type.shape);
    }
}

/** The weight of a constant: one, and the characters of a number or a string. */
function constantWeight(value: Constant): number {
    switch (value.kind) {
        case 'null':
        case 'bool':
            return 1;
        case 'number':
            return 1 + characters(value.written);
        case 'string':
            return 1 + characters(value.text);
    }
}

/** The weight of a default: that of the value it is, or one. */
function presetWeight(preset: Preset | undefined): number {
    if (preset === undefined) {
        return 0;
    }
    return preset.kind === 'constant' ? constantWeight(preset.value) : 1;
}

/** The weight of what a type written in place is made of. */
function shapeWeight(shape: Shape): number {
    switch (shape.kind) {
        case 'struct':
            return structWeight(shape);
        case 'tagged':
            return shape.variants.reduce(
                (sum, variant) =>
                    sum +
                    1 +
                    characters(variant.value) +
                    textWeight(variant.doc) +
                    structWeight(variant.fields),
                characters(shape.tag),
            );
        case 'untagged':
            return weights(shape.options);
        case 'alias':
            return weight(shape.type);
    }
}

/** The weight of each of `types`, together. */
function weights(types: readonly Type[]): number {
    return types.reduce((sum, one) => sum + weight(one), 0);
}

/**
 * The weight of the fields and the rest of a struct: one for each field, with its name's and its
 * doc's characters and its type's weight.
 */
function structWeight({ fields, rest }: Struct): number {
    return fields.reduce(
        (sum, field) =>
            sum +
            1 +
            characters(field.name) +
            textWeight(field.doc) +
            presetWeight(field.preset) +
            weight(field.type),
        rest.kind === 'typed' ? weight(rest.type) : 0,
    );
}

/** A schema read in place, kept to be written again wherever else it is reached. */
interface Read {
    readonly type: Type;
    /** What writing it again costs: its weight. */
    readonly weight: number;
    /** How many schemas deeper than itself reading it reached in place. */
    readonly height: number;
}

/**
 * What reads the types of one schema.
 *
 * A schema is read in place where it is referred to and has no name, and one reached in many places
 * is the same type in each: it is read once, kept, and written again wherever else it is reached.
 * What is written is spent as work, by its weight, so schemas that refer each to the next twice,
 * which would write a type for each of the ways down, are refused as too much rather than written
 * past what the limits take.
 */
class Reader {
    readonly #schema: Schema;
    readonly #names: ReadonlyMap<number, string>;
    /**
     * The schemas being read in place, which a reference back to is a type that holds itself with
     * no name to hold it by.
     */
    readonly #visiting: number[] = [];
    /** Each schema read in place, by its id. */
    readonly #read = new Map<number, Read>();
    /**
     * How many schemas within each other the reading has reached, at most, since the schema being
     * read was begun.
     */
    #deepest = 0;
    #work = 0;
    /** Whether any schema is marked a secret, as most documents have none to look for. */
    readonly #marks: boolean;

    constructor(schema: Schema, names: ReadonlyMap<number, string>) {
        this.#schema = schema;
        this.#names = names;
        this.#marks = schema.compiled.some((one) => typeof one !== 'boolean' && one.secret);
    }

    /**
     * Whether any of `ids`, or a schema within one of them or that one refers to, is marked a secret.
     * One work is spent for each it looks at, as it may look at them all for each that asks.
     */
    #hides(ids: readonly number[]): boolean {
        if (!this.#marks) {
            return false;
        }
        const next = [...ids];
        const seen = new Set<number>();
        for (let id = next.pop(); id !== undefined; id = next.pop()) {
            const keywords = this.#schema.keywords(id);
            if (keywords === undefined || seen.has(id)) {
                continue;
            }
            this.#spend(1);
            if (keywords.secret) {
                return true;
            }
            seen.add(id);
            append(next, withinOf(keywords));
        }
        return false;
    }

    /** The properties of `joined` with those of `own` after them, one of `own` in a name's place. */
    #merged(
        joined: readonly (readonly [string, number])[],
        own: readonly (readonly [string, number])[],
    ): Joined[] {
        const kept = joined.map(([name, schema]): Joined => {
            const other = own.find(([known]) => known === name)?.[1];
            return other === undefined
                ? [name, schema, false]
                : [name, other, this.#hides([schema])];
        });
        const known = new Set(joined.map(([name]) => name));
        const added = own.filter(([name]) => !known.has(name));
        return [...kept, ...added.map(([name, schema]): Joined => [name, schema, false])];
    }

    #refused(id: number, keyword: string): SchemaError {
        return this.#schema.error('unmodelled', id, keyword);
    }

    /** The `description` of the schema `id`, or its `title`. */
    doc(id: number): string | undefined {
        const keywords = this.#schema.keywords(id);
        return keywords?.description ?? keywords?.title;
    }

    /** `cost` more work done, refused past the limit. */
    #spend(cost: number): void {
        this.#work += cost;
        const limit = this.#schema.limits().mostWork();
        if (this.#work > limit) {
            throw new SchemaError('too_much', {}, { limit });
        }
    }

    /**
     * The type of the schema `id` where something refers to it: its name where it has one, and
     * otherwise its type read in place, or written again where it was read before.
     */
    refer(id: number): Type {
        const name = this.#names.get(id);
        if (name !== undefined) {
            return { kind: 'named', name };
        }
        // A type that holds itself is written by its name, and this one has none: it is refused at
        // the schema reached again, as a cycle is.
        if (this.#visiting.includes(id)) {
            throw this.#schema.error('unmodelled', id);
        }
        const start = this.#visiting.length;
        const limit = this.#schema.limits().mostNesting();
        if (start >= limit) {
            throw this.#schema.error('too_deep', id, undefined, { what: 'nesting', limit });
        }
        // What reads in place without a fault reads the same wherever it is reached, but for how
        // deep it reaches: one reached where it would reach past the nesting is read again, and
        // refused where reading it is.
        const read = this.#read.get(id);
        if (read !== undefined && start + read.height < limit) {
            this.#spend(read.weight);
            this.#deepest = Math.max(this.#deepest, start + read.height);
            return read.type;
        }
        const outer = this.#deepest;
        this.#deepest = start;
        this.#visiting.push(id);
        const type = this.body(id);
        this.#visiting.pop();
        const height = this.#deepest - start;
        this.#deepest = Math.max(this.#deepest, outer);
        const cost = weight(type);
        this.#spend(cost);
        this.#read.set(id, { type, weight: cost, height });
        return type;
    }

    /**
     * The type the schema `id` itself says, one work spent for reading it, a secret where the schema
     * is marked as one.
     */
    body(id: number): Type {
        const type = this.#said(id);
        const keywords = this.#schema.keywords(id);
        const marked =
            keywords !== undefined && (keywords.secret || this.#hides(unread(keywords)));
        return marked ? secret(type) : type;
    }

    /** The type the schema `id` itself says, whoever may see it. */
    #said(id: number): Type {
        this.#spend(1);
        const keywords = this.#schema.compiled[id];
        if (keywords === false) {
            throw this.#schema.error('unmodelled', id);
        }
        if (keywords === undefined || keywords === true) {
            return ANY;
        }
        const unmodelled = keywords.present.find((key) => UNMODELLED.has(key));
        if (unmodelled !== undefined) {
            throw this.#refused(id, unmodelled);
        }
        return (
            this.#referred(id, keywords) ??
            this.#unioned(id, keywords) ??
            this.#fixed(id, keywords) ??
            this.#typed(id, keywords)
        );
    }

    /**
     * The type a `$ref` names, or the one schema of a lone `allOf`, where nothing beside says what
     * a value is.
     */
    #referred(id: number, keywords: Keywords): Type | undefined {
        if (keywords.reference !== undefined) {
            if (shapesBesides(keywords, '$ref')) {
                throw this.#refused(id, '$ref');
            }
            return this.refer(keywords.reference);
        }
        if (keywords.allOf.length === 0) {
            return undefined;
        }
        const [only] = keywords.allOf;
        if (
            keywords.allOf.length === 1 &&
            only !== undefined &&
            !shapesBesides(keywords, 'allOf')
        ) {
            return this.refer(only);
        }
        throw this.#refused(id, 'allOf');
    }

    /** The union of `oneOf` or of `anyOf`, of which a schema may have one. */
    #unioned(id: number, keywords: Keywords): Type | undefined {
        const { oneOf, anyOf } = keywords;
        if (oneOf.length > 0 && anyOf.length > 0) {
            throw this.#refused(id, 'anyOf');
        }
        if (oneOf.length > 0) {
            return this.#union(id, keywords, oneOf, 'oneOf');
        }
        return anyOf.length > 0 ? this.#union(id, keywords, anyOf, 'anyOf') : undefined;
    }

    /** The closed set of `enum`, or of `const`. */
    #fixed(id: number, keywords: Keywords): Type | undefined {
        if (keywords.enumeration !== undefined) {
            return this.#constants(id, 'enum', keywords.enumeration);
        }
        if (keywords.constant !== undefined) {
            return this.#constants(id, 'const', [keywords.constant]);
        }
        return undefined;
    }

    /**
     * The type of the types `type` names, each read with what the schema says of it: one, a union
     * of them, either of them or `null`. Without a `type`, what its keywords read as.
     */
    #typed(id: number, keywords: Keywords): Type {
        const set = keywords.types;
        if (set === undefined) {
            return this.#untyped(id, keywords);
        }
        const types: Type[] = [];
        for (const [name, bit] of TYPES) {
            // A number holds every integer, so `["number", "integer"]` is a number.
            const held = name === 'integer' && (set & 16) !== 0;
            if (name !== 'null' && (set & bit) !== 0 && !held) {
                types.push(this.#typeOf(id, keywords, name));
            }
        }
        const [only] = types;
        if (only === undefined) {
            return { kind: 'null' };
        }
        const one: Type =
            types.length === 1
                ? only
                : { kind: 'inline', shape: { kind: 'untagged', options: types } };
        return nullableIf((set & 1) !== 0, one);
    }

    /** What a schema with no `type` reads as: an object, an array, or any value. */
    #untyped(id: number, keywords: Keywords): Type {
        if (keywords.properties.length > 0 || keywords.additionalProperties !== undefined) {
            return this.#object(keywords);
        }
        if (keywords.prefixItems.length > 0 || keywords.items !== undefined) {
            return this.#array(id, keywords);
        }
        return ANY;
    }

    /** The type `type` names `name`, but `null`, as the schema `keywords` says it. */
    #typeOf(id: number, keywords: Keywords, name: string): Type {
        const { format } = keywords;
        switch (name) {
            case 'boolean':
                return { kind: 'boolean' };
            case 'object':
                return this.#object(keywords);
            case 'array':
                return this.#array(id, keywords);
            case 'number':
                return { kind: 'number', format };
            case 'string':
                return { kind: 'string', format };
            default:
                return { kind: 'integer', format };
        }
    }

    /**
     * The closed set of `values`, which are each null, a boolean, a number or a string. An empty
     * set holds no value, as `false` does, so it has no type.
     */
    #constants(id: number, keyword: string, values: readonly Held[]): Type {
        if (values.length === 0) {
            throw this.#refused(id, keyword);
        }
        return {
            kind: 'enum',
            values: values.map((value): Constant => {
                const said = value.said;
                switch (said.kind) {
                    case 'null':
                        return { kind: 'null' };
                    case 'boolean':
                        return { kind: 'bool', value: said.value };
                    case 'number':
                        return { kind: 'number', written: said.written };
                    case 'string':
                        return { kind: 'string', text: said.text };
                    case 'array':
                    case 'object':
                        throw this.#refused(id, keyword);
                }
            }),
        };
    }

    /**
     * An array: a tuple where it has `prefixItems`, closed by `items: false` or left open, and
     * otherwise a list.
     */
    #array(id: number, keywords: Keywords): Type {
        const { prefixItems, items } = keywords;
        if (prefixItems.length === 0) {
            return { kind: 'list', item: items === undefined ? ANY : this.refer(items) };
        }
        if (items !== undefined && this.#schema.compiled[items] !== false) {
            throw this.#refused(id, 'items');
        }
        return { kind: 'tuple', items: prefixItems.map((item) => this.refer(item)) };
    }

    /** An object: a struct where it has `properties`, and otherwise a map. */
    #object(keywords: Keywords): Type {
        const rest = keywords.additionalProperties;
        if (keywords.properties.length > 0) {
            const own = keywords.properties.map(([name, id]): Joined => [name, id, false]);
            const fields = this.#fields(own, keywords.required, undefined);
            return { kind: 'inline', shape: { kind: 'struct', fields, rest: this.#rest(rest) } };
        }
        if (rest === undefined) {
            return { kind: 'map', value: ANY };
        }
        const compiled = this.#schema.compiled[rest];
        if (compiled === false) {
            return {
                kind: 'inline',
                shape: { kind: 'struct', fields: [], rest: { kind: 'closed' } },
            };
        }
        return { kind: 'map', value: compiled === true ? ANY : this.refer(rest) };
    }

    /**
     * The fields of `properties`, but the one named `leaving`, a tagged union's tag. Each is spent
     * before it is written, one and its name's and doc's characters, as the fields beside a union
     * are written for each of its options.
     */
    #fields(
        properties: readonly Joined[],
        required: readonly string[],
        leaving: string | undefined,
    ): Field[] {
        return properties
            .filter(([name]) => name !== leaving)
            .map(([name, id, hidden]) => {
                const doc = this.doc(id);
                const own = this.#schema.keywords(id)?.preset;
                // What a secret is where it is left out is as much of one.
                const preset =
                    own === undefined || hidden || this.#hides([id]) ? undefined : own;
                this.#spend(1 + characters(name) + textWeight(doc) + presetWeight(preset));
                const said = this.refer(id);
                const type = hidden ? secret(said) : said;
                return { name, type, required: required.includes(name), doc, preset };
            });
    }

    /** What members beside its fields `additionalProperties` lets an object have. */
    #rest(additional: number | undefined): Rest {
        if (additional === undefined) {
            return { kind: 'open' };
        }
        const compiled = this.#schema.compiled[additional];
        if (compiled === false) {
            return { kind: 'closed' };
        }
        return compiled === true
            ? { kind: 'open' }
            : { kind: 'typed', type: this.refer(additional) };
    }

    /** What members beside its fields `branch` may have. */
    #restOf({ additional, hidden }: Branch): Rest {
        const rest = this.#rest(additional);
        return hidden ? secretRest(rest) : rest;
    }

    /** The union of `options`, the fields of `keywords` joined to each. */
    #union(id: number, keywords: Keywords, options: readonly number[], keyword: string): Type {
        const joined = keywords.properties.length > 0;
        const nullOption = (option: number): boolean => {
            const own = this.#schema.keywords(option);
            return own !== undefined && isNull(own);
        };
        const nullable = options.some(nullOption);
        // That a value is null is then the secret, and what it is otherwise with it.
        const hidden = options.some(
            (option) => nullOption(option) && this.#schema.keywords(option)?.secret === true,
        );
        const present = options.filter((option) => !nullOption(option));
        if (present.length === 0) {
            return { kind: 'null' };
        }
        // Each option is read as it is alone first, so whatever it or a schema it reaches in place
        // says that has no type is refused the same whether or not the options turn out to tag.
        const alone = present.map((option) => this.refer(option));
        const branches = present.map((option) =>
            this.#branch(id, keywords, option, joined, keyword),
        );
        const tagging = this.#tagOf(branches);
        const one: Type =
            tagging === undefined
                ? this.#untagged(alone, branches, joined)
                : { kind: 'inline', shape: this.#tagged(tagging) };
        // Which variant a value is, its tag says, so a tag that is a secret makes the union one.
        const marked = hidden || (tagging !== undefined && this.#hidesTag(tagging));
        return nullableIf(nullable, marked ? secret(one) : one);
    }

    /** Whether the tag of a variant of `tagging` is marked a secret, or took the place of one. */
    #hidesTag({ tag, variants }: Tagging): boolean {
        return variants.some(([branch]) => {
            const [, schema, hidden] = held(
                branch.properties,
                branch.properties.findIndex(([name]) => name === tag),
            );
            return hidden || this.#hides([schema]);
        });
    }

    /**
     * The option `option` of the union `keyword` of the schema `id` as a branch, with the fields
     * of `keywords` where they are `joined` to each; nothing where it is no object to read fields
     * of.
     */
    #branch(
        id: number,
        keywords: Keywords,
        option: number,
        joined: boolean,
        keyword: string,
    ): Branch | undefined {
        const alone = this.#schema.keywords(option);
        // Fields joined to each option have no keywords to join, where an option has none, nor
        // one type, where it is a `$ref`.
        if (joined && (alone === undefined || alone.reference !== undefined)) {
            throw this.#refused(id, keyword);
        }
        // An option with no keywords stands for itself, and reaches none.
        const { target, marked } = this.#through(option);
        const reached = this.#schema.keywords(target);
        if (reached === undefined) {
            return undefined;
        }
        const beside = joined ? keywords.additionalProperties : undefined;
        const own = reached.additionalProperties;
        return {
            doc: this.doc(option) ?? this.doc(target),
            properties: this.#merged(joined ? keywords.properties : [], reached.properties),
            required: joined ? [...keywords.required, ...reached.required] : reached.required,
            additional: own ?? beside,
            hidden: own !== undefined && beside !== undefined && this.#hides([beside]),
            object: isObject(reached),
            secret: marked,
        };
    }

    /**
     * An untagged union of the options read `alone`: each a struct of its branch's fields where
     * fields are `joined` to it, and the options one closed set where each is one.
     */
    #untagged(
        alone: readonly Type[],
        branches: readonly (Branch | undefined)[],
        joined: boolean,
    ): Type {
        const types = alone.map((one, at): Type => {
            const branch = branches[at];
            if (branch === undefined || !joined) {
                return one;
            }
            const fields = this.#fields(branch.properties, branch.required, undefined);
            const rest = this.#restOf(branch);
            const own: Type = { kind: 'inline', shape: { kind: 'struct', fields, rest } };
            return branch.secret ? secret(own) : own;
        });
        const merged = mergedEnums(types);
        const [only] = merged;
        if (merged.length === 1 && only !== undefined) {
            return only;
        }
        return { kind: 'inline', shape: { kind: 'untagged', options: merged } };
    }

    /** A tagged union, each variant's fields but the tag. */
    #tagged({ tag, variants }: Tagging): Shape {
        return {
            kind: 'tagged',
            tag,
            variants: variants.map(([branch, value]): Variant => {
                const fields = this.#fields(branch.properties, branch.required, tag);
                const own = { fields, rest: this.#restOf(branch) };
                const said = branch.secret ? secretStruct(own) : own;
                return { value, doc: branch.doc, fields: said };
            }),
        };
    }

    /**
     * The schema the option `id` of a union stands for: itself, or where it is only a `$ref`, the
     * schema the reference reaches, followed for as long as each is only a `$ref`. A tagged union
     * is often written as a `oneOf` of references to its variants, each of which holds the tag, and
     * the tag is read in what they reach. It stops at a schema that says more beside its `$ref`,
     * which reads as no object and so tags nothing; that schema is refused where it is read, in
     * place by the option's own reading or, where it has a name, in its turn.
     *
     * A schema that reaches itself through references alone is refused as a cycle when it is read,
     * so every chain ends. With it is said whether one of them is `marked` a secret, which each
     * before it then is.
     */
    #through(id: number): { readonly target: number; readonly marked: boolean } {
        let target = id;
        let marked = false;
        for (;;) {
            const keywords = this.#schema.keywords(target);
            marked ||= keywords?.secret === true;
            if (keywords?.reference === undefined || shapesBesides(keywords, '$ref')) {
                return { target, marked };
            }
            target = keywords.reference;
        }
    }

    /** The string constant the schema `id` is, as `const` or a one-value `enum` writes it. */
    #constant(id: number | undefined): string | undefined {
        const keywords = id === undefined ? undefined : this.#schema.keywords(id);
        if (keywords === undefined) {
            return undefined;
        }
        const values = keywords.enumeration;
        const value = keywords.constant ?? (values?.length === 1 ? values[0] : undefined);
        if (value === undefined) {
            return undefined;
        }
        const said = value.said;
        return said.kind === 'string' ? said.text : undefined;
    }

    /**
     * The name every branch holds a string constant of its own under and requires, the first of
     * the first branch's names that is, with each branch's constant: what tells the variants of a
     * tagged union apart, which a constant two branches hold would not. Every branch reads as an
     * object, since a variant is one.
     */
    #tagOf(branches: readonly (Branch | undefined)[]): Tagging | undefined {
        const [first] = branches;
        if (first === undefined) {
            return undefined;
        }
        for (const [tag] of first.properties) {
            const variants = this.#taggedBy(tag, branches);
            if (variants !== undefined) {
                return { tag, variants };
            }
        }
        return undefined;
    }

    /** Each of `branches` with the string constant of its own it holds under `name`, if each does. */
    #taggedBy(
        name: string,
        branches: readonly (Branch | undefined)[],
    ): [Branch, string][] | undefined {
        const variants: [Branch, string][] = [];
        for (const branch of branches) {
            if (branch === undefined || !branch.object || !branch.required.includes(name)) {
                return undefined;
            }
            const held = branch.properties.find(([known]) => known === name)?.[1];
            const value = this.#constant(held);
            if (value === undefined || variants.some(([, known]) => known === value)) {
                return undefined;
            }
            variants.push([branch, value]);
        }
        return variants;
    }
}
