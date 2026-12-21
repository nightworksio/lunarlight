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

import { lower } from '@nightworksio/lunarlight-bytes';
import type { Constant, Model, Shape, Struct, Type } from '@nightworksio/lunarlight-schema';

import { type Casing, cased } from '../casing.ts';
import type { Language } from '../escape.ts';
import { type Place, spelled } from '../reserved.ts';
import { type Width, widthOf } from './width.ts';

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
          readonly union: Item;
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
    readonly item: Item;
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

/** A type, with every type that is written by its name the item it is written as. */
export type Planned =
    | { readonly kind: 'any' }
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean' }
    | { readonly kind: 'integer'; readonly width: Width }
    | { readonly kind: 'number' }
    | { readonly kind: 'string' }
    | { readonly kind: 'constants'; readonly values: readonly Constant[] }
    | { readonly kind: 'list'; readonly item: Planned }
    | { readonly kind: 'tuple'; readonly items: readonly Planned[] }
    | { readonly kind: 'map'; readonly value: Planned }
    | { readonly kind: 'nullable'; readonly inner: Planned }
    | { readonly kind: 'item'; readonly item: Item };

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
        const defined = model
            .definitions()
            .map(
                (definition) =>
                    [definition, planner.named(definition.name, definition.doc)] as const,
            );
        // A document of `$defs` alone says nothing of its own value, and is its named types.
        const entry = model.entry();
        const rooted =
            entry.kind === 'named' || (entry.kind === 'any' && defined.length > 0)
                ? undefined
                : planner.take(root, undefined);
        for (const [definition, item] of defined) {
            item.body = planner.shape(definition.shape, item);
        }
        if (rooted !== undefined) {
            const shape: Shape =
                entry.kind === 'inline' ? entry.shape : { kind: 'alias', type: entry };
            rooted.body = planner.shape(shape, rooted);
        }
        return new Plan(planner.items);
    }
}

/** Adds every item `body` refers to by name to `into`. */
export function refers(body: Body, into: Item[]): void {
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
        // Words name no other type.
    }
}

/** Adds every item `planned` names to `into`. */
export function names(planned: Planned, into: Item[]): void {
    switch (planned.kind) {
        case 'item':
            into.push(planned.item);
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
        // Every other type is one no item is written for.
    }
}

/**
 * The stem of the file a language writes for itself, which no type's file may have. Python and PHP
 * write none of their own that a type's could be.
 */
const RESERVED_STEMS: Readonly<Partial<Record<Language, string>>> = {
    rust: 'mod',
    typescript: 'index',
};

/**
 * An item as a planner makes it: named first, so that what refers to it can before it is read, and
 * what it is set once it is read.
 */
interface Taken {
    readonly name: string;
    readonly stem: string;
    readonly doc: string | undefined;
    body: Body;
}

/**
 * What makes a plan: the items so far, each name taken, in lower case, and each model name's item.
 *
 * A stem is the words of its name joined, and a name is free in any case only where its words are,
 * so a stem is free wherever its name is; the one stem left to keep clear is the language's own.
 */
class Planner {
    readonly language: Language;
    readonly items: Taken[] = [];
    readonly #names = new Set<string>();
    readonly #named = new Map<string, Taken>();

    constructor(language: Language) {
        this.language = language;
    }

    /**
     * The item of the model's type `name`: the one taken for it, or a new one with `doc`. Every
     * name is taken before anything refers to one, so a reference finds the item of its name.
     */
    named(name: string, doc: string | undefined): Taken {
        const known = this.#named.get(name);
        if (known !== undefined) {
            return known;
        }
        const item = this.take(name, doc);
        this.#named.set(name, item);
        return item;
    }

    /** A new item named after `text`, with `doc`, which is any value until it is read. */
    take(text: string, doc: string | undefined): Taken {
        const [name, stem] = this.free(text);
        this.#names.add(lower(name));
        const item: Taken = { name, stem, doc, body: { kind: 'alias', type: { kind: 'any' } } };
        this.items.push(item);
        return item;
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
            const name = spelled(this.language, cased(said, 'pascal'), 'type');
            return [name, stemOf(this.language, name)];
        };
        const taken = ([name, stem]: [string, string]): boolean =>
            this.#names.has(lower(name)) || stem === RESERVED_STEMS[this.language];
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

    /** What `shape`, the type of `item`, is. */
    shape(shape: Shape, item: Item): Body {
        const name = item.name;
        switch (shape.kind) {
            case 'struct':
                return { kind: 'struct', fields: this.fields(shape, name, this.members()) };
            case 'tagged': {
                const called = new Members(this.language);
                const variants: Choice[] = [];
                for (const variant of shape.variants) {
                    const taken = this.take(`${name} ${variant.value}`, variant.doc);
                    // The field the tag is is named first, so that a field is named alike in
                    // every language, Rust's enum holding the tag all the same.
                    const members = this.members();
                    const member = members.take(shape.tag, 'member', 'tag');
                    taken.body = {
                        kind: 'variant',
                        union: item,
                        tag: shape.tag,
                        member,
                        value: variant.value,
                        fields: this.fields(variant.fields, taken.name, members),
                    };
                    variants.push({
                        value: variant.value,
                        name: called.takeCased(variant.value, 'pascal', 'type', 'variant'),
                        item: taken,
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

    /** The names of one struct's members, in Python kept clear of the built-ins it refers to. */
    members(): Members {
        return this.language === 'python'
            ? new Members(this.language, ...PYTHON_BUILT_INS)
            : new Members(this.language);
    }

    /** The fields of `fields`, named among `members`, the types in place in them after `base`. */
    fields(fields: Struct, base: string, members: Members): Fields {
        const written: Member[] = fields.fields.map((field) => {
            const name = members.take(field.name, 'member', 'field');
            return {
                json: field.name,
                name,
                type: this.planned(field.type, `${base} ${field.name}`),
                required: field.required,
                doc: field.doc,
            };
        });
        return { fields: written, rest: this.remaining(fields, members, base) };
    }

    /** What members a struct of `fields` may have beside them, its typed ones named among them. */
    remaining(fields: Struct, members: Members, base: string): Remaining {
        switch (fields.rest.kind) {
            case 'closed':
                return { kind: 'closed' };
            case 'open':
                return { kind: 'open' };
            case 'typed': {
                const name = members.take('rest', 'member');
                const type = this.planned(fields.rest.type, `${base} value`);
                return { kind: 'typed', name, type };
            }
        }
    }

    /**
     * The words of a closed set of `values`, each once, each named as a case of an enum, a member:
     * in Pascal case no word another language keeps from a type is one it keeps from a member, so
     * only PHP's names, kept from a type in any case, are named apart.
     */
    words(values: readonly string[]): Word[] {
        const called = new Members(this.language);
        const words: Word[] = [];
        for (const value of values) {
            if (words.some((word) => word.value === value)) {
                continue;
            }
            words.push({ value, name: called.takeCased(value, 'pascal', 'member', 'value') });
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
            case 'integer':
                return { kind: 'integer', width: widthOf(type.format) };
            // Any other format is a check of a value, and the type is the same.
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
            case 'named':
                return { kind: 'item', item: this.named(type.name, undefined) };
            case 'inline': {
                const item = this.take(base, undefined);
                item.body = this.shape(type.shape, item);
                return { kind: 'item', item };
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
        // Values that are not all strings are strings and null where they are strings without it.
        const others = strings(values.filter((value) => value.kind !== 'null'));
        if (others !== undefined) {
            return { kind: 'nullable', inner: this.wordItem(others, base) };
        }
        return { kind: 'constants', values };
    }

    /** An item of the strings `texts`, named after `base`. */
    wordItem(texts: readonly string[], base: string): Planned {
        const item = this.take(base, undefined);
        item.body = { kind: 'words', words: this.words(texts) };
        return { kind: 'item', item };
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
    return /^-?\d+$/u.test(written);
}

/**
 * The stem of the file the type `name` is written to in `language`: the module in Rust and Python,
 * the file in TypeScript, the class in PHP.
 */
function stemOf(language: Language, name: string): string {
    switch (language) {
        case 'rust': {
            const module = spelled(language, cased(name, 'snake'), 'variable');
            return module.startsWith('r#') ? module.slice(2) : module;
        }
        case 'typescript':
            return cased(name, 'kebab');
        case 'python':
            return spelled(language, cased(name, 'snake'), 'variable');
        case 'php':
            return name;
    }
}

/** The names of the members of one struct, or the variants of one enum, as they are taken. */
export class Members {
    readonly #language: Language;
    readonly #taken: Set<string>;

    /** The names of a struct or an enum in `language`, none of which may be `reserved`. */
    constructor(language: Language, ...reserved: string[]) {
        this.#language = language;
        this.#taken = new Set(reserved);
    }

    /**
     * The name of a field `text` names, or `fallback` names where `text` holds no word. TypeScript
     * writes a field by its JSON name, which any text can be, so the name it is given is never
     * written there.
     */
    take(text: string, place: Place, fallback: string = text): string {
        return this.#language === 'php'
            ? this.takeCased(text, 'camel', 'variable', fallback)
            : this.takeCased(text, 'snake', place, fallback);
    }

    /**
     * The name `text` gives in `casing` in `place`, or `fallback`, a word, gives where it holds no
     * word, free among those taken: as it is, or with the first number from 2 that frees it. A text
     * that is known to hold a word needs no fallback.
     */
    takeCased(
        text: string,
        casing: Exclude<Casing, 'kebab'>,
        place: Place,
        fallback: string = text,
    ): string {
        const named = (said: string): string => spelled(this.#language, cased(said, casing), place);
        const base = cased(text, casing) === '' ? fallback : text;
        let name = named(base);
        let number = 2;
        while (this.#taken.has(name)) {
            name = named(`${base} ${String(number)}`);
            number++;
        }
        this.#taken.add(name);
        return name;
    }
}
