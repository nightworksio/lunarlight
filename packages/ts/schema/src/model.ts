// A schema's types, as a generator of code or a comparison of two contracts reads them, as the Rust
// crate reads them.
//
// JSON Schema says what a value may be, and a type says what a value is: the two meet in a part of
// the language, which every generator of a client reads the same way. An object with `properties`
// is a struct, and a property not in `required` a field that may be left out, which is not the same
// as one that may be null: a client that writes `null` where a server reads a missing field, or the
// other way round, is told so. A `oneOf` or `anyOf` whose options are objects, or `$ref`s to
// objects, that each hold a string constant of their own under one required name is a tagged
// union, its variants holding the fields of what they reach; any other is an untagged one, whose
// `$ref` options are the types they name. A `null` among its options, or beside another type in
// `type`, makes the rest nullable. Fields written beside a `oneOf` are fields of each of its
// options. An object with only `additionalProperties` is a map, and an array with `prefixItems` a
// tuple. An `enum`, a `const`, and a `oneOf` or `anyOf` of them, is a closed set of values, however
// it is spelled.
//
// What has no type, `not`, a condition, `contains`, `patternProperties`, `propertyNames` and the
// dependent keywords, is refused by its name and its place, as is a schema that holds itself
// without a name, at the schema reached again. The keywords that only narrow a value, a bound or a
// pattern, are read past: the type is the same.
//
// Each `$defs` member is a named type, by its name, and so is the value of each document that has a
// name, by the last segment of the name without its extension, where it says more than its `$defs`:
// a contract kept as a file for each type reads as the types it holds. A reference to a named type
// is a `named` type, and the comparison of two models compares each named type once.
//
// A schema read with a keyword of its caller's that marks a secret has the value of each schema so
// marked as a `secret` type, where the mark is and wherever the schema is reached. A mark on a schema
// that may be `null` is on what it is where it is not, and one on a variant of a tagged union on each
// of its fields but the tag, and on any other member it may have.
//
// A mark is never lost where one type is made of several schemas. Where two of them say what one value
// is and either marks it, or anything it reaches, the value is a secret: a field joined to a union's
// options that an option says anew, and what other members an object may have. A mark the type has no
// place for is on the whole value: on the tag of a union, on its `null`, or on what a text holds. What
// a secret is where it is left out is as much of one, so a field that reaches a mark has no `preset`.

import { isList } from '@nightworksio/lunarlight-shared';

/** A value of a closed set: `null`, a boolean, a number as the schema writes it, or a string. */
export type Constant =
    | { readonly kind: 'null' }
    | { readonly kind: 'bool'; readonly value: boolean }
    | { readonly kind: 'number'; readonly written: string }
    | { readonly kind: 'string'; readonly text: string };

/**
 * A type: any value, `null` alone, a boolean, a whole number, a number or a string with its
 * `format`, one of a closed set of values, items of one type, items each of its own type by their
 * place, members of one type by any name, a type or `null`, a type whose value is a secret, the named type of a name, or a struct
 * or a union written in place, with no name of its own.
 */
export type Type =
    | { readonly kind: 'any' }
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean' }
    | { readonly kind: 'integer'; readonly format: string | undefined }
    | { readonly kind: 'number'; readonly format: string | undefined }
    | { readonly kind: 'string'; readonly format: string | undefined }
    | { readonly kind: 'enum'; readonly values: readonly Constant[] }
    | { readonly kind: 'list'; readonly item: Type }
    | { readonly kind: 'tuple'; readonly items: readonly Type[] }
    | { readonly kind: 'map'; readonly value: Type }
    | { readonly kind: 'nullable'; readonly inner: Type }
    | { readonly kind: 'secret'; readonly inner: Type }
    | { readonly kind: 'named'; readonly name: string }
    | { readonly kind: 'inline'; readonly shape: Shape };

/**
 * What members an object may have beside its fields: none, as `additionalProperties: false` says;
 * any, as it says left out or `true`; or any, each of a type.
 */
export type Rest =
    | { readonly kind: 'closed' }
    | { readonly kind: 'open' }
    | { readonly kind: 'typed'; readonly type: Type };

/** A field of a struct. */
export interface Field {
    /** Its name, as the JSON writes it. */
    readonly name: string;
    /** Its type. A field that may be null is `nullable`. */
    readonly type: Type;
    /** Whether it is always there: a field that is not may be left out. */
    readonly required: boolean;
    /** Its `description`, or its `title` where it has none. */
    readonly doc: string | undefined;
    /** What its schema's `default` says it is where it is left out, where it says so. */
    readonly preset?: Preset | undefined;
}

/**
 * What a `default` says: one value, a list or an object of nothing, or `other`, a list or an object
 * that holds something, which is not kept.
 */
export type Preset =
    | { readonly kind: 'constant'; readonly value: Constant }
    | { readonly kind: 'empty_list' }
    | { readonly kind: 'empty_map' }
    | { readonly kind: 'other' };

/** Fields by name, in the order they are written, and what other members an object may have. */
export interface Struct {
    readonly fields: readonly Field[];
    readonly rest: Rest;
}

/** One variant of a tagged union. */
export interface Variant {
    /** The constant its tag holds. */
    readonly value: string;
    /** Its `description`, or its `title` where it has none. */
    readonly doc: string | undefined;
    /** Its fields, but the tag. */
    readonly fields: Struct;
}

/**
 * What a type is made of: fields by name; one of several sets of fields, told apart by the constant
 * under one name; one of several types, told apart by which one a value is; or another type under
 * this name, which a named type alone is.
 */
export type Shape =
    | ({ readonly kind: 'struct' } & Struct)
    | { readonly kind: 'tagged'; readonly tag: string; readonly variants: readonly Variant[] }
    | { readonly kind: 'untagged'; readonly options: readonly Type[] }
    | { readonly kind: 'alias'; readonly type: Type };

/** A named type. */
export interface Definition {
    /** Its name: its key in `$defs`, or its document's. */
    readonly name: string;
    /** Its `description`, or its `title` where it has none. */
    readonly doc: string | undefined;
    /** What it is. */
    readonly shape: Shape;
}

/** The types of a schema: every named one, and the type of the document checked against. */
export class Model {
    readonly #definitions: readonly Definition[];
    readonly #entry: Type;

    /** @internal */
    constructor(definitions: readonly Definition[], entry: Type) {
        this.#definitions = definitions;
        this.#entry = entry;
    }

    /** Every named type, in the order of their names' code points, as UTF-8's bytes order them. */
    definitions(): readonly Definition[] {
        return this.#definitions;
    }

    /** The type named `name`. */
    definition(name: string): Definition | undefined {
        return this.#definitions.find((definition) => definition.name === name);
    }

    /**
     * The type of the document the schema checks: a `named` type where that document's value is
     * one.
     */
    entry(): Type {
        return this.#entry;
    }
}

/** `type`, or what it marks as a secret: what a value of it is, whoever may see it. */
export function plain(type: Type): Type {
    return type.kind === 'secret' ? plain(type.inner) : type;
}

/** Whether `type` is a closed set of strings and nothing else. */
export function isStrings(type: Type): boolean {
    return (
        type.kind === 'enum' &&
        type.values.length > 0 &&
        type.values.every((value) => value.kind === 'string')
    );
}

/**
 * Whether `one` and `other` are the same, part for part: a type, a shape, a constant. A part left
 * out and one that is nothing are the same.
 */
export function same(one: unknown, other: unknown): boolean {
    if (one === other) {
        return true;
    }
    if (typeof one !== 'object' || typeof other !== 'object' || one === null || other === null) {
        return false;
    }
    if (isList(one) || isList(other)) {
        if (!isList(one) || !isList(other) || one.length !== other.length) {
            return false;
        }
        const theirs = other;
        return one.every((item, at) => same(item, theirs[at]));
    }
    const left = one as Readonly<Record<string, unknown>>;
    const right = other as Readonly<Record<string, unknown>>;
    const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
    return [...keys].every((key) => same(left[key], right[key]));
}
