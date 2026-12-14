// A model's types, each named for one language, before any is written, as the Rust crate plans
// them.
//
// Every type that is written gets a name of its own here, which the files of each language then
// refer to it by: every named type of the model, under its name; the type of the document, under
// the root's name, where the model gives it none; and every type written in place, under a name
// made from where it is. A struct a field holds in place is named by its type and the field (`Pet`
// and `owner` make `PetOwner`), an item of a list by `Item`, a value of a map by `Value`, an
// element of a tuple by `Item` and its place from one, an option of a union by `Option` and its
// place from one, and a variant of a tagged union by its tag's value (`ShapeCircle`). A closed set
// of strings is a type of its own too, and so is each variant of a tagged union, as a struct of its
// fields.
//
// A name is unique among the types, in any case, and so is the file each is written to: one that is
// taken takes the first number from 2 that makes it free, so the names of the model's own types,
// taken first, never yield to a name the generator makes. Each language keeps the names of its own
// files, `mod.rs` in Rust and `index.ts` in TypeScript, from the types; every other name the
// generator uses for itself starts with `_` before a letter, which no name made from words does. A
// field is named the same way among its struct's, and in Python it is kept clear of the built-in
// types the generator writes, which a field of the same name would hide in its class.

import type { Constant, Model, Shape, Struct, Type } from '@nightworksio/lunarlight-schema';

import { type Casing, cased } from '../casing.ts';
import type { Language } from '../escape.ts';
import { identifier, type Place } from '../reserved.ts';

/** The built-in names a Python dataclass the generator writes refers to. */
const PYTHON_BUILT_INS = ['bool', 'dict', 'float', 'int', 'list', 'str', 'tuple'];

/** A type to write: its name, the stem of the file it is written to, its doc and what it is. */
export interface Item {
    readonly name: string;
    readonly stem: string;
    readonly doc: string | undefined;
    readonly body: Body;
}

/** What a type to write is. */
export type Body =
    | { readonly kind: 'struct'; readonly fields: Fields }
    | {
          readonly kind: 'variant';
          readonly union: number;
          readonly tag: string;
          readonly member: string;
          readonly value: string;
          readonly fields: Fields;
      }
    | { readonly kind: 'tagged'; readonly tag: string; readonly variants: readonly Choice[] }
    | { readonly kind: 'untagged'; readonly options: readonly Planned[] }
    | { readonly kind: 'words'; readonly words: readonly Word[] }
    | { readonly kind: 'alias'; readonly type: Planned };

/** A variant of a tagged union: its tag's value, its name, and the item of its fields. */
export interface Choice {
    readonly value: string;
    readonly name: string;
    readonly item: number;
}

/** A string of a closed set, and the name it is written by. */
export interface Word {
    readonly value: string;
    readonly name: string;
}

/** The fields of a struct, and what other members it may have. */
export interface Fields {
    readonly fields: readonly Member[];
    readonly rest: Remaining;
}

/** A field: its name as the JSON writes it and as the language names it, and the rest. */
export interface Member {
    readonly json: string;
    readonly name: string;
    readonly type: Planned;
    readonly required: boolean;
    readonly doc: string | undefined;
}

/** What members a struct may have beside its fields. */
export type Remaining =
    | { readonly kind: 'closed' }
    | { readonly kind: 'open' }
    | { readonly kind: 'typed'; readonly name: string; readonly type: Planned };

/** A type, with every type that is written by its name a reference to its item. */
export type Planned =
    | { readonly kind: 'any' }
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean' }
    | { readonly kind: 'integer' }
    | { readonly kind: 'number' }
    | { readonly kind: 'string' }
    | { readonly kind: 'constants'; readonly values: readonly Constant[] }
    | { readonly kind: 'list'; readonly item: Planned }
    | { readonly kind: 'tuple'; readonly items: readonly Planned[] }
    | { readonly kind: 'map'; readonly value: Planned }
    | { readonly kind: 'nullable'; readonly inner: Planned }
    | { readonly kind: 'item'; readonly id: number };

/** Every type to write, each by its place. */
export class Plan {
    readonly items: readonly Item[];

    /** The types `items` are, each by its place: as a planner makes them, or as a test builds them. */
    constructor(items: readonly Item[]) {
        this.items = items;
    }

    /** The types of `model` to write in `language`, the document's type named `root`. */
    static of(model: Model, language: Language, root: string): Plan {
        const planner = new Planner(language);
        for (const definition of model.definitions()) {
            const id = planner.take(definition.name, definition.doc);
            planner.named.set(definition.name, id);
        }
        // A document of `$defs` alone says nothing of its own value, and is its named types.
        const entry = model.entry();
        const rooted =
            entry.kind === 'named' || (entry.kind === 'any' && model.definitions().length > 0)
                ? undefined
                : planner.take(root, undefined);
        model.definitions().forEach((definition, at) => {
            planner.set(at, planner.shape(definition.shape, at));
        });
        if (rooted !== undefined) {
            const shape: Shape =
                entry.kind === 'inline' ? entry.shape : { kind: 'alias', type: entry };
            planner.set(rooted, planner.shape(shape, rooted));
        }
        return new Plan(
            planner.items.map((item, at) => ({
                ...item,
                body: planner.bodies[at] ?? { kind: 'alias', type: { kind: 'any' } },
            })),
        );
    }

    /** The name of the item at `id`. */
    name(id: number): string {
        return this.items[id]?.name ?? '';
    }

    /** The stem of the file of the item at `id`. */
    stem(id: number): string {
        return this.items[id]?.stem ?? '';
    }
}

/** Adds every item `body` refers to by name to `into`. */
export function refers(body: Body, into: number[]): void {
    switch (body.kind) {
        case 'struct':
        case 'variant':
            for (const field of body.fields.fields) {
                names(field.type, into);
            }
            if (body.fields.rest.kind === 'typed') {
                names(body.fields.rest.type, into);
            }
            break;
        case 'tagged':
            into.push(...body.variants.map((choice) => choice.item));
            break;
        case 'untagged':
            for (const option of body.options) {
                names(option, into);
            }
            break;
        case 'alias':
            names(body.type, into);
            break;
        case 'words':
            break;
    }
}

/** Adds every item `planned` names to `into`. */
export function names(planned: Planned, into: number[]): void {
    switch (planned.kind) {
        case 'item':
            into.push(planned.id);
            break;
        case 'nullable':
            names(planned.inner, into);
            break;
        case 'list':
            names(planned.item, into);
            break;
        case 'map':
            names(planned.value, into);
            break;
        case 'tuple':
            for (const item of planned.items) {
                names(item, into);
            }
            break;
        default:
            break;
    }
}

/** The stems of the files each language writes for itself, which no type's file may have. */
function reservedStems(language: Language): readonly string[] {
    switch (language) {
        case 'rust':
            return ['mod'];
        case 'typescript':
            return ['index'];
        default:
            return [];
    }
}

/** What makes a plan: the items so far, each name and stem taken, and each model name's item. */
class Planner {
    readonly language: Language;
    readonly items: { name: string; stem: string; doc: string | undefined }[] = [];
    readonly bodies: (Body | undefined)[] = [];
    readonly names: string[] = [];
    readonly stems: string[];
    readonly named = new Map<string, number>();

    constructor(language: Language) {
        this.language = language;
        this.stems = [...reservedStems(language)];
    }

    nameOf(id: number): string {
        return this.items[id]?.name ?? '';
    }

    set(id: number, body: Body): void {
        this.bodies[id] = body;
    }

    /** A new item named after `text`, with `doc`, and its place. */
    take(text: string, doc: string | undefined): number {
        const [name, stem] = this.free(text);
        this.names.push(name.toLowerCase());
        this.stems.push(stem.toLowerCase());
        this.items.push({ name, stem, doc });
        this.bodies.push(undefined);
        return this.items.length - 1;
    }

    /**
     * The name of a type `text` gives, and the stem of its file, each free: as it is, or with the
     * first number from 2 that frees both. A text with no letter, or one whose first word starts
     * with a digit, is named as a type, so that no name starts with the `_` a digit is given: that
     * name would be its file's stem too, and a Rust module or a Python field of the same name would
     * hide it.
     */
    free(text: string): [string, string] {
        const lettered = /^[^A-Za-z0-9]*[A-Za-z]/u.test(text) ? text : `type ${text}`;
        const named = (said: string): [string, string] => {
            const name = identifier(this.language, said, 'pascal', 'type') ?? '';
            return [name, stemOf(this.language, name)];
        };
        const taken = ([name, stem]: [string, string]): boolean =>
            this.names.includes(name.toLowerCase()) || this.stems.includes(stem.toLowerCase());
        const first = named(lettered);
        if (!taken(first)) {
            return first;
        }
        for (let number = 2; ; number++) {
            const next = named(`${lettered} ${String(number)}`);
            if (!taken(next)) {
                return next;
            }
        }
    }

    /** What `shape`, the type of the item at `id`, is. */
    shape(shape: Shape, id: number): Body {
        const name = this.nameOf(id);
        switch (shape.kind) {
            case 'struct':
                return { kind: 'struct', fields: this.fields(shape, name, undefined)[0] };
            case 'tagged': {
                const called = new Members(this.language, []);
                const variants: Choice[] = [];
                for (const variant of shape.variants) {
                    const item = this.take(`${name} ${variant.value}`, variant.doc);
                    const base = this.nameOf(item);
                    const [fields, member] = this.fields(variant.fields, base, shape.tag);
                    this.set(item, {
                        kind: 'variant',
                        union: id,
                        tag: shape.tag,
                        member: member ?? '',
                        value: variant.value,
                        fields,
                    });
                    variants.push({
                        value: variant.value,
                        name: called.takeCased(variant.value, 'variant', 'pascal', 'type'),
                        item,
                    });
                }
                return { kind: 'tagged', tag: shape.tag, variants };
            }
            case 'untagged':
                return {
                    kind: 'untagged',
                    options: shape.options.map((option, at) =>
                        this.planned(option, `${name} option ${String(at + 1)}`),
                    ),
                };
            case 'alias': {
                const texts = shape.type.kind === 'enum' ? strings(shape.type.values) : undefined;
                if (texts !== undefined) {
                    return { kind: 'words', words: this.words(texts) };
                }
                return { kind: 'alias', type: this.planned(shape.type, name) };
            }
        }
    }

    /**
     * The fields of `fields`, the types in place in them named after `base`; where they are a
     * variant's, the field its tag is is named first, and its name is given too.
     */
    fields(fields: Struct, base: string, tag: string | undefined): [Fields, string | undefined] {
        const reserved = this.language === 'python' ? PYTHON_BUILT_INS : [];
        const members = new Members(this.language, reserved);
        const member = tag === undefined ? undefined : members.take(tag, 'tag', 'member');
        const written: Member[] = fields.fields.map((field) => {
            const name = members.take(field.name, 'field', 'member');
            return {
                json: field.name,
                name,
                type: this.planned(field.type, `${base} ${field.name}`),
                required: field.required,
                doc: field.doc,
            };
        });
        const rest = this.remaining(fields, members, base);
        return [{ fields: written, rest }, member];
    }

    /** What members a struct of `fields` may have beside them, its typed ones named among them. */
    remaining(fields: Struct, members: Members, base: string): Remaining {
        switch (fields.rest.kind) {
            case 'closed':
                return { kind: 'closed' };
            case 'open':
                return { kind: 'open' };
            case 'typed': {
                const name = members.take('rest', 'rest', 'member');
                const type = this.planned(fields.rest.type, `${base} value`);
                return { kind: 'typed', name, type };
            }
        }
    }

    /** The words of a closed set of `values`, each once, each named. */
    words(values: readonly string[]): Word[] {
        const place: Place = this.language === 'php' ? 'member' : 'type';
        const called = new Members(this.language, []);
        const words: Word[] = [];
        for (const value of values) {
            if (words.some((word) => word.value === value)) {
                continue;
            }
            words.push({ value, name: called.takeCased(value, 'value', 'pascal', place) });
        }
        return words;
    }

    /** `type`, each type written in place in it an item named after `base` and where it is. */
    planned(type: Type, base: string): Planned {
        switch (type.kind) {
            case 'any':
                return { kind: 'any' };
            case 'null':
                return { kind: 'null' };
            case 'boolean':
                return { kind: 'boolean' };
            // A format is a check of a value, and the type is the same.
            case 'integer':
                return { kind: 'integer' };
            case 'number':
                return { kind: 'number' };
            case 'string':
                return { kind: 'string' };
            case 'enum':
                return this.constants(type.values, base);
            case 'list':
                return { kind: 'list', item: this.planned(type.item, `${base} item`) };
            case 'tuple':
                return {
                    kind: 'tuple',
                    items: type.items.map((item, at) =>
                        this.planned(item, `${base} item ${String(at + 1)}`),
                    ),
                };
            case 'map':
                return { kind: 'map', value: this.planned(type.value, `${base} value`) };
            case 'nullable':
                return { kind: 'nullable', inner: this.planned(type.inner, base) };
            case 'named': {
                const id = this.named.get(type.name);
                return id === undefined ? { kind: 'any' } : { kind: 'item', id };
            }
            case 'inline': {
                const id = this.take(base, undefined);
                this.set(id, this.shape(type.shape, id));
                return { kind: 'item', id };
            }
        }
    }

    /**
     * A closed set of `values`: a type of its own where they are strings, that type or null where
     * `null` is among them too, and otherwise the values themselves.
     */
    constants(values: readonly Constant[], base: string): Planned {
        const texts = strings(values);
        if (texts !== undefined) {
            return this.wordItem(texts, base);
        }
        const present = values.filter((value) => value.kind !== 'null');
        const others = strings(present);
        if (present.length < values.length && others !== undefined) {
            return { kind: 'nullable', inner: this.wordItem(others, base) };
        }
        return { kind: 'constants', values };
    }

    /** An item of the strings `texts`, named after `base`. */
    wordItem(texts: readonly string[], base: string): Planned {
        const id = this.take(base, undefined);
        this.set(id, { kind: 'words', words: this.words(texts) });
        return { kind: 'item', id };
    }
}

/** The strings of `values`, where there is at least one and they are all strings. */
function strings(values: readonly Constant[]): string[] | undefined {
    const texts: string[] = [];
    for (const value of values) {
        if (value.kind !== 'string') {
            return undefined;
        }
        texts.push(value.text);
    }
    return texts.length === 0 ? undefined : texts;
}

/**
 * Whether a number is written as a whole one: digits alone, after a sign or none, which each
 * language reads as an integer rather than a float.
 */
export function whole(written: string): boolean {
    return /^-?[0-9]+$/u.test(written);
}

/**
 * The stem of the file the type `name` is written to in `language`: the module in Rust and Python,
 * the file in TypeScript, the class in PHP.
 */
function stemOf(language: Language, name: string): string {
    switch (language) {
        case 'rust': {
            const module = identifier(language, name, 'snake', 'variable') ?? '';
            return module.startsWith('r#') ? module.slice(2) : module;
        }
        case 'typescript':
            return cased(name, 'kebab');
        case 'python':
            return identifier(language, name, 'snake', 'variable') ?? '';
        case 'php':
            return name;
    }
}

/** The names of the members of one struct, or the variants of one enum, as they are taken. */
export class Members {
    readonly #language: Language;
    readonly #taken: string[];

    constructor(language: Language, reserved: readonly string[]) {
        this.#language = language;
        this.#taken = [...reserved];
    }

    /** The name of a field `text` names: the JSON's own in TypeScript, which any text can be. */
    take(text: string, fallback: string, place: Place): string {
        switch (this.#language) {
            case 'typescript':
                return text;
            case 'rust':
            case 'python':
                return this.takeCased(text, fallback, 'snake', place);
            case 'php':
                return this.takeCased(text, fallback, 'camel', 'variable');
        }
    }

    /**
     * The name `text` gives in `casing` in `place`, or `fallback` gives where it holds no word,
     * free among those taken: as it is, or with the first number from 2 that frees it.
     */
    takeCased(text: string, fallback: string, casing: Casing, place: Place): string {
        const named = (said: string): string | undefined =>
            identifier(this.#language, said, casing, place);
        const first = named(text);
        const base = first === undefined ? fallback : text;
        let name = first ?? named(fallback) ?? '';
        for (let number = 2; this.#taken.includes(name); number++) {
            name = named(`${base} ${String(number)}`) ?? '';
        }
        this.#taken.push(name);
        return name;
    }
}
