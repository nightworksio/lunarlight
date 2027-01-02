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
// it.
//
// An untagged union whose every option has a key of its own is compared by those keys: each string of
// a closed set, and the one member of an object that is always there, as serde writes an enum that no
// attribute tags. Its key says which option a value is, so an option added breaks neither and one
// taken out breaks both, wherever each is written. Any other is compared option by option, and one
// with an option more or fewer is retyped, breaking both: nothing names its options, so an option
// added can change which one a value it held is read as.

import { itemAt } from '@nightworksio/lunarlight-shared';
import { quoted } from '@nightworksio/lunarlight-json';

import {
    type Constant,
    type Field,
    isStrings,
    type Model,
    plain,
    type Rest,
    same,
    type Shape,
    type Struct,
    type Type,
    type Variant,
} from './model.ts';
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
     * items, `{}` for a map's values, `[n]` for a tuple's place, `|key` for the option of an untagged
     * union that is an object known by its one member, and `|n` for one known by its place,
     * `(value)` for a tagged union's variant, and ` = value` for a value of a closed set, and for a
     * string an untagged union's option is. `#` is the type of the document the schema checks.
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

/** `shape`, or the shape a named type marked a secret has in place. */
function bare(shape: Shape): Shape {
    if (shape.kind !== 'alias') {
        return shape;
    }
    const type = plain(shape.type);
    return type.kind === 'inline' ? type.shape : shape;
}

/** Whether `rest` lets an object have members of any value, each a secret. */
function isSecretAny(rest: Rest): boolean {
    return rest.kind === 'typed' && rest.type.kind === 'secret' && plain(rest.type).kind === 'any';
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

    shape(at: string, was: Shape, now: Shape): void {
        const before = bare(was);
        const after = bare(now);
        const union = before.kind === 'untagged' || after.kind === 'untagged';
        if (union && this.#keyed(at, choices(before), choices(after))) {
            return;
        }
        if (before.kind === 'struct' && after.kind === 'struct') {
            this.#fields(at, before, after);
        } else if (
            before.kind === 'tagged' &&
            after.kind === 'tagged' &&
            before.tag === after.tag
        ) {
            this.#variants(at, before.variants, after.variants);
        } else if (
            before.kind === 'untagged' &&
            after.kind === 'untagged' &&
            before.options.length === after.options.length
        ) {
            // Both have as many options, so each has its other.
            for (const [place, one] of before.options.entries()) {
                this.type(`${at}|${place}`, one, itemAt(after.options, place));
            }
        } else if (before.kind === 'alias' && after.kind === 'alias') {
            this.type(at, before.type, after.type);
        } else {
            this.push(at, 'retyped', true, true);
        }
    }

    /** The variants of two unions of one tag: each kept one's fields, each gone, then each new. */
    #variants(at: string, before: readonly Variant[], after: readonly Variant[]): void {
        for (const variant of before) {
            const place = `${at}(${variant.value})`;
            const kept = after.find((one) => one.value === variant.value);
            if (kept === undefined) {
                this.push(place, 'removed', true, true);
            } else {
                this.#fields(place, variant.fields, kept.fields);
            }
        }
        for (const variant of after) {
            if (!before.some((one) => one.value === variant.value)) {
                this.push(`${at}(${variant.value})`, 'added', false, false);
            }
        }
    }

    /**
     * Compares two unions of `before` and `after` by the keys of their options, and says whether it
     * did: where an option of either has none, nothing is compared.
     */
    #keyed(at: string, before: readonly Choice[], after: readonly Choice[]): boolean {
        const was = keysOf(this.#before, before);
        const now = keysOf(this.#after, after);
        if (was === undefined || now === undefined) {
            return false;
        }
        for (const [key, option] of was.members) {
            this.#option(`${at}|${key}`, option, now.members.get(key));
        }
        for (const word of beside(was, now)) {
            this.push(`${at} = ${quoted(word)}`, 'value_removed', true, true);
        }
        for (const key of now.members.keys()) {
            if (!was.members.has(key)) {
                this.push(`${at}|${key}`, 'added', false, false);
            }
        }
        for (const word of beside(now, was)) {
            this.push(`${at} = ${quoted(word)}`, 'value_added', false, false);
        }
        return true;
    }

    /** The option `was` at `place`, and the one of its key, `now`, where there is one. */
    #option(place: string, was: Keyed, now: Keyed | undefined): void {
        if (now === undefined) {
            this.push(place, 'removed', true, true);
        } else if (was.type !== undefined && now.type !== undefined) {
            this.type(place, was.type, now.type);
        } else {
            this.#fields(place, was.fields, now.fields);
        }
    }

    #fields(at: string, before: Struct, after: Struct): void {
        for (const field of before.fields) {
            const now = after.fields.find((one) => one.name === field.name);
            this.#field(`${at}.${field.name}`, field, now, after.rest);
        }
        for (const field of after.fields) {
            if (!before.fields.some((one) => one.name === field.name)) {
                this.push(`${at}.${field.name}`, 'added', false, field.required);
            }
        }
        this.#rest(at, before.rest, after.rest);
    }

    /**
     * The field `field` at `place`, and what it is `now`: nothing where it is gone from a struct
     * whose other members are `rest`.
     */
    #field(place: string, field: Field, now: Field | undefined, rest: Rest): void {
        if (now === undefined) {
            // A writer that still sends it has it held to what the other members may be: refused
            // where they are closed, and held to their type where they are typed.
            const held =
                rest.kind === 'closed' ||
                (rest.kind === 'typed' && plain(rest.type).kind !== 'any');
            this.push(place, 'removed', true, held);
            return;
        }
        if (field.required && !now.required) {
            this.push(place, 'now_optional', true, false);
        }
        if (!field.required && now.required) {
            this.push(place, 'now_required', false, true);
        }
        this.type(place, field.type, now.type);
    }

    /** What members beside its fields a struct may have, `was` and `now`. */
    #rest(at: string, was: Rest, now: Rest): void {
        // Members a secret keeps are any, as those an open object has are.
        if (
            (was.kind === 'open' && isSecretAny(now)) ||
            (now.kind === 'open' && isSecretAny(was))
        ) {
            return;
        }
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

    /** Who may see a value is no part of what it is, so a secret is compared as what it marks. */
    type(at: string, was: Type, now: Type): void {
        const before = plain(was);
        const after = plain(now);
        if (same(before, after)) {
            return;
        }
        if (before.kind === 'nullable') {
            this.#unnulled(at, before.inner, after);
        } else if (after.kind === 'nullable') {
            this.push(at, 'now_nullable', true, false);
            this.type(at, before, after.inner);
        } else if (!this.#within(at, before, after)) {
            const what = this.#held(before, after);
            // Fewer values break a writer, more a reader, and other ones both.
            this.push(at, what, what !== 'narrowed', what !== 'widened');
        }
    }

    /** A type that may be null, holding `inner`, which became `after`. */
    #unnulled(at: string, inner: Type, after: Type): void {
        if (after.kind === 'nullable') {
            this.type(at, inner, after.inner);
        } else {
            this.push(at, 'no_longer_nullable', false, true);
            this.type(at, inner, after);
        }
    }

    /**
     * Whether `before` and `after` are of one kind that holds other types, or a closed set, and
     * so are compared within.
     */
    #within(at: string, before: Type, after: Type): boolean {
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
                this.type(`${at}[${place}]`, one, itemAt(after.items, place));
            }
        } else if (before.kind === 'inline' && after.kind === 'inline') {
            this.shape(at, before.shape, after.shape);
        } else if (before.kind === 'enum' && after.kind === 'enum') {
            this.#values(at, before.values, after.values);
        } else {
            return this.#amongChoices(at, before, after);
        }
        return true;
    }

    /**
     * Whether one of `before` and `after` is a closed set and the other a choice in place, and so
     * are compared as the choices of one set.
     */
    #amongChoices(at: string, before: Type, after: Type): boolean {
        if (before.kind === 'inline' && after.kind === 'enum') {
            return (
                before.shape.kind === 'untagged' && this.#keyed(at, choices(before.shape), [after])
            );
        }
        if (before.kind === 'enum' && after.kind === 'inline') {
            return (
                after.shape.kind === 'untagged' && this.#keyed(at, [before], choices(after.shape))
            );
        }
        return false;
    }

    /** The values of two closed sets: each gone, then each new. */
    #values(at: string, before: readonly Constant[], after: readonly Constant[]): void {
        for (const value of before) {
            if (!after.some((one) => sameValue(one, value))) {
                this.push(`${at} = ${written(value)}`, 'value_removed', true, true);
            }
        }
        for (const value of after) {
            if (!before.some((one) => sameValue(one, value))) {
                this.push(`${at} = ${written(value)}`, 'value_added', false, false);
            }
        }
    }

    /**
     * How a type that is not compared within holds values: fewer of the same kind, more, or
     * others.
     */
    #held(before: Type, after: Type): 'narrowed' | 'widened' | 'retyped' {
        if (before.kind === 'number' && after.kind === 'integer') {
            return 'narrowed';
        }
        if (before.kind === 'integer' && after.kind === 'number') {
            return 'widened';
        }
        if (before.kind === 'string' && this.#strings(this.#after, after)) {
            return 'narrowed';
        }
        if (after.kind === 'string' && this.#strings(this.#before, before)) {
            return 'widened';
        }
        return 'retyped';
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
        return shape?.kind === 'alias' && isStrings(plain(shape.type));
    }
}

/** One option of an untagged union, or what stands in the place of a union of one. */
type Choice = Type | (Shape & { readonly kind: 'struct' });

/**
 * The options of `shape`, one where it is no union. A tagged union has none: its tag is no key of an
 * option.
 */
function choices(shape: Shape): readonly Choice[] {
    switch (shape.kind) {
        case 'struct':
            return [shape];
        case 'tagged':
            return [];
        case 'untagged':
            return shape.options;
        case 'alias':
            return [shape.type];
    }
}

/** An option that is an object of one member: its type, where it has one, and its fields. */
interface Keyed {
    readonly type: Type | undefined;
    readonly fields: Struct;
}

/**
 * What tells the options of an untagged union apart, where each has a key of its own. It is what a
 * client generated to hold an option it does not know tells them apart by, too.
 */
interface Keys {
    /** The options that are objects, by their one member, in their order. */
    readonly members: Map<string, Keyed>;
    /** The strings the others hold, each with the name of the type that holds it, where it has one. */
    readonly words: Map<string, string | undefined>;
}

/** Keeps `key` in `keys`, as the one of an option of `type` that `reached` says the shape of. */
function keep(keys: Keys, key: string, type: Type | undefined, reached: Reached | undefined): void {
    if (reached?.kind === 'struct') {
        keys.members.set(key, { type, fields: reached });
    } else {
        keys.words.set(key, type?.kind === 'named' ? type.name : undefined);
    }
}

/**
 * The keys of `options`, whose named types are those of `model`; nothing where there is no option,
 * one has no key, or two have one.
 */
function keysOf(model: Model, options: readonly Choice[]): Keys | undefined {
    const keys: Keys = { members: new Map(), words: new Map() };
    for (const option of options) {
        const type = option.kind === 'struct' ? undefined : plain(option);
        const reached = option.kind === 'struct' ? option : reach(model, option);
        const own = reached === undefined ? [] : ownKeys(reached);
        if (own.length === 0) {
            return undefined;
        }
        for (const key of own) {
            if (keys.members.has(key) || keys.words.has(key)) {
                return undefined;
            }
            keep(keys, key, type, reached);
        }
    }
    return options.length === 0 ? undefined : keys;
}

/**
 * The strings of `keys` that `other` has not, in their order, but for those of a named type that is
 * an option of both, which is compared by its name.
 */
function beside(keys: Keys, other: Keys): string[] {
    const named = new Set(other.words.values());
    return [...keys.words]
        .filter(
            ([word, name]) => !other.words.has(word) && (name === undefined || !named.has(name)),
        )
        .map(([word]) => word);
}

/** What an option that may have a key is: an object, or a closed set. */
type Reached = (Shape & { readonly kind: 'struct' }) | (Type & { readonly kind: 'enum' });

/**
 * What `type` is, itself or by the name of a type of `model`, where that is an object or a closed
 * set. A model holds no alias that names itself through aliases alone, so every chain of them ends.
 */
function reach(model: Model, marked: Type): Reached | undefined {
    // A secret is what it marks, as it is compared.
    const type = plain(marked);
    if (type.kind === 'enum') {
        return type;
    }
    let shape: Shape | undefined;
    if (type.kind === 'named') {
        shape = model.definition(type.name)?.shape;
    } else if (type.kind === 'inline') {
        shape = type.shape;
    }
    if (shape?.kind === 'alias') {
        return reach(model, shape.type);
    }
    return shape?.kind === 'struct' ? shape : undefined;
}

/**
 * The keys of an option: the strings of a closed set of them, or the one member an object always has,
 * where it names no other and none it does not name has a type, as any of those could be a member of
 * another option.
 */
function ownKeys(reached: Reached): string[] {
    if (reached.kind === 'enum') {
        const words = reached.values.flatMap((value) =>
            value.kind === 'string' ? [value.text] : [],
        );
        return words.length === reached.values.length ? words : [];
    }
    const [field, ...others] = reached.fields;
    const one = field?.required === true && others.length === 0 && reached.rest.kind !== 'typed';
    return one ? [field.name] : [];
}
