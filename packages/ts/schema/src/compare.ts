// Two models of one contract compared: what was added, removed or changed, and whether each change
// breaks a client, as the Rust crate compares them.
//
// A contract changes under clients that were written against it, and which changes those clients
// absorb depends on which way the values go. A client that reads a value parses what arrives:
// something new arriving is its to ignore, and something it reads failing to arrive, or arriving as
// another type, is not. A client that writes a value sends what it was written to send: a field it
// never sent becoming required, or a value it sends no longer being taken, is refused. So each
// change says both, and the caller asks the one that holds for how a type is used, or either for a
// type that goes both ways.
//
// Only what a client codes against is compared: names, types, whether a field is required or may be
// null, the values of a closed set and the variants of a union. A description reworded moves
// nothing. A reference is compared by the name it names, since the named type is compared on its
// own, with one exception: a string that comes to name a closed set of strings still delivers a
// string, so it is narrowed rather than retyped.
//
// A value added to a closed set, or a variant added to a tagged union, breaks neither: a client
// reads a value it does not know as one it was not written with, as a generated client does, rather
// than failing on it. A value taken out breaks both, since a client may be matching on it or sending
// it. An untagged union is compared option by option, and one with an option more or fewer is
// retyped, breaking both: nothing names its options, so an option added can change which one a
// value it held is read as.

import { quoted } from '@nightworksio/lunarlight-json';

import {
    type Constant,
    isStrings,
    type Model,
    same,
    type Shape,
    type Struct,
    type Type,
} from './model.ts';
import { held } from './found.ts';
import { Decimal } from './number.ts';

/**
 * How a part of a contract changed: it is new or gone (a type, a field or a variant); it holds
 * another type; it holds fewer values of the same kind (a string that became a closed set of
 * strings, a number that became a whole one, an object whose other members became typed) or more;
 * a field that was always there may be left out, or the other way round; it may be null, or may no
 * longer be; a closed set holds a value more, or no longer holds one; an object may hold members
 * beside its fields, or may no longer.
 */
export type What =
    | 'added'
    | 'removed'
    | 'retyped'
    | 'narrowed'
    | 'widened'
    | 'now_optional'
    | 'now_required'
    | 'now_nullable'
    | 'no_longer_nullable'
    | 'value_added'
    | 'value_removed'
    | 'opened'
    | 'closed';

/** One change, where it is, and whom it breaks. */
export interface Change {
    /**
     * Where it is, as a client addresses it: a type's name, `.` and a field's, `[]` for a list's
     * items, `{}` for a map's values, `[n]` for a tuple's place, `|n` for an untagged union's
     * option, `(value)` for a tagged union's variant, and ` = value` for a value of a closed set.
     * `#` is the type of the document the schema checks.
     */
    readonly at: string;
    /** How it changed. */
    readonly what: What;
    /** Whether a client that reads values of this type is broken by it. */
    readonly breaksReader: boolean;
    /** Whether a client that writes values of this type is broken by it. */
    readonly breaksWriter: boolean;
}

/**
 * Every change from `before` to `after`: each named type of `before` in the order of their names,
 * then each that is new, then the type of the document the schema checks, at `#`. Within a type, a
 * struct's fields in the order `before` writes them, then each that is new.
 */
export function compare(before: Model, after: Model): Change[] {
    const comparer = new Comparer(before, after);
    for (const definition of before.definitions()) {
        const now = after.definition(definition.name);
        if (now === undefined) {
            comparer.push(definition.name, 'removed', true, true);
        } else {
            comparer.shape(definition.name, definition.shape, now.shape);
        }
    }
    for (const definition of after.definitions()) {
        if (before.definition(definition.name) === undefined) {
            comparer.push(definition.name, 'added', false, false);
        }
    }
    comparer.type('#', before.entry(), after.entry());
    return comparer.changes;
}

/** Whether two values of a closed set are one: numbers as numbers. */
function sameValue(one: Constant, other: Constant): boolean {
    // A number of a closed set is one a schema's JSON wrote.
    if (one.kind === 'number' && other.kind === 'number') {
        return Decimal.written(one.written).compare(Decimal.written(other.written)) === 0;
    }
    return same(one, other);
}

/** A value of a closed set as JSON writes it. */
function written(value: Constant): string {
    switch (value.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return String(value.value);
        case 'number':
            return value.written;
        case 'string':
            return quoted(value.text);
    }
}

/** What compares two models. */
class Comparer {
    readonly changes: Change[] = [];
    readonly #before: Model;
    readonly #after: Model;

    constructor(before: Model, after: Model) {
        this.#before = before;
        this.#after = after;
    }

    push(at: string, what: What, breaksReader: boolean, breaksWriter: boolean): void {
        this.changes.push({ at, what, breaksReader, breaksWriter });
    }

    shape(at: string, before: Shape, after: Shape): void {
        if (before.kind === 'struct' && after.kind === 'struct') {
            this.#fields(at, before, after);
        } else if (
            before.kind === 'tagged' &&
            after.kind === 'tagged' &&
            before.tag === after.tag
        ) {
            for (const variant of before.variants) {
                const place = `${at}(${variant.value})`;
                const kept = after.variants.find((one) => one.value === variant.value);
                if (kept === undefined) {
                    this.push(place, 'removed', true, true);
                } else {
                    this.#fields(place, variant.fields, kept.fields);
                }
            }
            for (const variant of after.variants) {
                if (!before.variants.some((one) => one.value === variant.value)) {
                    this.push(`${at}(${variant.value})`, 'added', false, false);
                }
            }
        } else if (
            before.kind === 'untagged' &&
            after.kind === 'untagged' &&
            before.options.length === after.options.length
        ) {
            // Both have as many options, so each has its other.
            for (const [place, one] of before.options.entries()) {
                this.type(`${at}|${place}`, one, held(after.options, place));
            }
        } else if (before.kind === 'alias' && after.kind === 'alias') {
            this.type(at, before.type, after.type);
        } else {
            this.push(at, 'retyped', true, true);
        }
    }

    #fields(at: string, before: Struct, after: Struct): void {
        for (const field of before.fields) {
            const place = `${at}.${field.name}`;
            const now = after.fields.find((one) => one.name === field.name);
            if (now === undefined) {
                // A writer that still sends it has it held to what the other members may be: refused
                // where they are closed, and held to their type where they are typed.
                const { rest } = after;
                const held =
                    rest.kind === 'closed' || (rest.kind === 'typed' && rest.type.kind !== 'any');
                this.push(place, 'removed', true, held);
                continue;
            }
            if (field.required && !now.required) {
                this.push(place, 'now_optional', true, false);
            }
            if (!field.required && now.required) {
                this.push(place, 'now_required', false, true);
            }
            this.type(place, field.type, now.type);
        }
        for (const field of after.fields) {
            if (!before.fields.some((one) => one.name === field.name)) {
                this.push(`${at}.${field.name}`, 'added', false, field.required);
            }
        }
        const [was, now] = [before.rest, after.rest];
        if (was.kind === 'typed' && now.kind === 'typed') {
            this.type(`${at}{}`, was.type, now.type);
        } else if (was.kind !== 'closed' && now.kind === 'closed') {
            this.push(at, 'closed', false, true);
        } else if (was.kind === 'closed' && now.kind !== 'closed') {
            this.push(at, 'opened', false, false);
        } else if (now.kind === 'typed') {
            // Neither is closed nor both typed, so it was open.
            this.push(at, 'narrowed', false, true);
        } else if (was.kind === 'typed') {
            // Neither is closed nor both typed, so it is open.
            this.push(at, 'widened', true, false);
        }
    }

    type(at: string, before: Type, after: Type): void {
        if (same(before, after)) {
            return;
        }
        if (before.kind === 'nullable') {
            if (after.kind === 'nullable') {
                this.type(at, before.inner, after.inner);
            } else {
                this.push(at, 'no_longer_nullable', false, true);
                this.type(at, before.inner, after);
            }
            return;
        }
        if (after.kind === 'nullable') {
            this.push(at, 'now_nullable', true, false);
            this.type(at, before, after.inner);
            return;
        }
        if (before.kind === 'list' && after.kind === 'list') {
            this.type(`${at}[]`, before.item, after.item);
        } else if (before.kind === 'map' && after.kind === 'map') {
            this.type(`${at}{}`, before.value, after.value);
        } else if (
            before.kind === 'tuple' &&
            after.kind === 'tuple' &&
            before.items.length === after.items.length
        ) {
            // Both have as many items, so each has its other.
            for (const [place, one] of before.items.entries()) {
                this.type(`${at}[${place}]`, one, held(after.items, place));
            }
        } else if (before.kind === 'inline' && after.kind === 'inline') {
            this.shape(at, before.shape, after.shape);
        } else if (before.kind === 'enum' && after.kind === 'enum') {
            for (const value of before.values) {
                if (!after.values.some((one) => sameValue(one, value))) {
                    this.push(`${at} = ${written(value)}`, 'value_removed', true, true);
                }
            }
            for (const value of after.values) {
                if (!before.values.some((one) => sameValue(one, value))) {
                    this.push(`${at} = ${written(value)}`, 'value_added', false, false);
                }
            }
        } else if (before.kind === 'number' && after.kind === 'integer') {
            this.push(at, 'narrowed', false, true);
        } else if (before.kind === 'integer' && after.kind === 'number') {
            this.push(at, 'widened', true, false);
        } else if (before.kind === 'string' && this.#strings(this.#after, after)) {
            this.push(at, 'narrowed', false, true);
        } else if (after.kind === 'string' && this.#strings(this.#before, before)) {
            this.push(at, 'widened', true, false);
        } else {
            this.push(at, 'retyped', true, true);
        }
    }

    /**
     * Whether `type` is a closed set of strings, in place or by the name of an alias of one in
     * `model`.
     */
    #strings(model: Model, type: Type): boolean {
        if (type.kind !== 'named') {
            return isStrings(type);
        }
        const shape = model.definition(type.name)?.shape;
        return shape?.kind === 'alias' && isStrings(shape.type);
    }
}
