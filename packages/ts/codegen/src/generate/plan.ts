// A model's types, each named for one language, before any is written, as the Rust crate plans
// them.
//
// Every type that is written gets a name of its own here, which the files of each language then
// refer to it by: every named type of the model, under its name, as it is where every language
// writes a type by it, a capital and then letters, digits and `_` (`PanelArray_of_Downloader`),
// and otherwise made of its words (`body-setup-answer` makes `BodySetupAnswer`); the type of the
// document, under the root's name, where the model gives it none; and every type written in
// place, under a name
// made from where it is. A struct a field holds in place is named by its type and the field (`Pet`
// and `owner` make `PetOwner`), an item of a list by `Item`, a value of a map by `Value`, an
// element of a tuple by `Item` and its place from one, an option of a union by `Option` and its
// place from one, a variant of a tagged union by its tag's value (`ShapeCircle`), and what a named
// type is where it is not null by `Value`. A union whose options written in place are each an
// object of one member that is always there, no two of one member, as serde writes an enum tagged
// by its variants' names, names each of those by its member instead (`Answer` and
// `indexer-protocol` make `AnswerIndexerProtocol`). A closed set of strings is a type of its own
// too, and so is each variant of a tagged union, as a struct of its fields.
//
// A name is unique among the types, in any case, and so is the file each is written to: one that is
// taken is a `Collision`, and takes the first number from 2 that makes it free, so the names of the
// model's own types, taken first, never yield to a name the generator makes. Each language keeps
// the names of its own files, `mod.rs` in Rust and `index.ts` in TypeScript, from the types; every
// other name the generator uses for itself starts with `_` before a letter, which no name made from
// words does. A field is named the same way among its struct's, and in Python it is kept clear of
// the built-in types the generator writes, which a field of the same name would hide in its class,
// by the `_` a keyword is.
//
// What names nothing of the schema's is no collision: a variant of a Rust enum, named after its
// type, the field of the generator's own that holds a struct's other members, and the type of a
// value a union was not generated with, which yields to every type.

import { append, lower } from '@nightworksio/lunarlight-shared';
import { type Casing, cased } from '@nightworksio/lunarlight-named';
import {
    type Constant,
    type Model,
    plain,
    type Preset,
    type Shape,
    type Struct,
    type Type,
} from '@nightworksio/lunarlight-schema';

import { blockless, inert } from '../doc.ts';
import type { Language } from '../escape.ts';
import { type Place, spelled } from '../reserved.ts';
import { Roll } from '../scope.ts';
import type { Collision } from './collision.ts';
import { keys, opened } from './open.ts';
import { unreserved } from './shapes.ts';
import { type Width, widthOf } from './width.ts';

/** The built-in names a Python dataclass the generator writes refers to. */
export const PYTHON_BUILT_INS: readonly string[] = [
    'bool',
    'dict',
    'float',
    'int',
    'list',
    'str',
    'tuple',
];

/** How the types are asked to be written. */
export interface Asked {
    /** Each open where a value the schema does not say can be told apart. */
    readonly open?: boolean;
    /** As what a JSON reader gives: phpstan's types of arrays, or Python's of dicts. */
    readonly shapes?: boolean;
    /** Each description as the Markdown its schema has, and not as plain text. */
    readonly live?: boolean;
    /** A field that may be left out as what its schema's `default` says. */
    readonly defaults?: boolean;
}

/** A type to write: its name, the stem of the file it is written to, its doc and what it is. */
export interface Item {
    readonly name: string;
    readonly stem: string;
    readonly doc: string | undefined;
    readonly body: Body;
    /** Whether it holds a value the schema does not say, as a generator is asked for open types. */
    readonly open?: boolean;
    /**
     * Whether all it holds is a secret: where it is written in place in one, and where it is a value a
     * union was not generated with and any type holds one, as nothing marks what that value holds.
     */
    readonly secret?: boolean;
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
    | {
          readonly kind: 'tagged';
          readonly tag: string;
          readonly variants: readonly Choice[];
          /** The item of a value none of them is, where one is written. */
          readonly other?: Item;
      }
    | { readonly kind: 'untagged'; readonly options: readonly Planned[] }
    | { readonly kind: 'words'; readonly words: readonly Word[] }
    | { readonly kind: 'alias'; readonly type: Planned }
    /**
     * A value `union` was not generated with: one whose `tag`, where the union is a tagged one, or
     * whose own key, holds none of `known`.
     */
    | {
          readonly kind: 'unrecognised';
          readonly union: Item;
          readonly tag: string | undefined;
          readonly known: readonly string[];
      };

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
    /** What its schema's `default` says, where the types are asked for with their defaults. */
    readonly preset?: Preset | undefined;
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
    /** A value nothing prints. */
    | { readonly kind: 'secret'; readonly inner: Planned }
    | { readonly kind: 'item'; readonly item: Item };

/**
 * Where a plan's closed sets of strings and its shapes are in the model, each beside its item: the
 * part of the model itself, which is told apart from an equal one by what it is.
 */
export interface Sources {
    readonly words: readonly (readonly [Item, Type])[];
    readonly shapes: readonly (readonly [Item, Shape])[];
}

/** The sources of a plan that was made of none. */
const NO_SOURCES: Sources = { words: [], shapes: [] };

/** Every type to write, each by its place. */
export class Plan {
    readonly items: readonly Item[];
    /** Each name that was taken when another wanted it, which has a number. */
    readonly collisions: readonly Collision[];
    /** The item of each of the model's names. */
    readonly named: ReadonlyMap<string, Item>;
    /** Where each closed set of strings and each union of the items is in the model. */
    readonly sources: Sources;
    /** Whether any of the items holds a secret. */
    readonly secret: boolean;

    /** The types `items` are, each by its place: as a planner makes them, or as a test builds them. */
    constructor(
        items: readonly Item[],
        collisions: readonly Collision[] = [],
        named: ReadonlyMap<string, Item> = new Map(),
        sources: Sources = NO_SOURCES,
        secret?: boolean,
    ) {
        this.items = items;
        this.collisions = collisions;
        this.named = named;
        this.sources = sources;
        this.secret = secret === true;
    }

    /**
     * The types of `model` to write in `language`, the document's type named `root` and left out
     * where that is nothing, as they are `asked`.
     */
    static of(model: Model, language: Language, root: string | undefined, asked: Asked = {}): Plan {
        const planner = new Planner(language, asked);
        const defined = model
            .definitions()
            .map(
                (definition) =>
                    [
                        definition,
                        planner.named(definition.name, planner.said(definition.doc)),
                    ] as const,
            );
        // A document of `$defs` alone says nothing of its own value, and is its named types.
        const entry = model.entry();
        const rooted =
            root === undefined ||
            entry.kind === 'named' ||
            (entry.kind === 'any' && defined.length > 0)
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
        if (asked.open === true) {
            planner.open();
        }
        // A shape writes a field and a word as the JSON does, by no name.
        const { collisions } = planner;
        const named =
            asked.shapes === true
                ? collisions.filter(({ within }) => within === undefined)
                : collisions;
        return new Plan(planner.items, named, planner.byName, planner.sources, planner.secret);
    }
}

/** What a union tells its values apart by, the values of its tag or its options' keys. */
export function toldApart(
    body: Body,
): { readonly tag: string | undefined; readonly known: readonly string[] } | undefined {
    switch (body.kind) {
        case 'tagged':
            return { tag: body.tag, known: body.variants.map(({ value }) => value) };
        case 'untagged': {
            const known = keys(body.options)?.flat();
            return known === undefined ? undefined : { tag: undefined, known };
        }
        default:
            return undefined;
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
            append(
                into,
                body.variants.map((choice) => choice.item),
            );
            if (body.other !== undefined) {
                into.push(body.other);
            }
            break;
        case 'untagged':
            for (const option of body.options) {
                names(option, into);
            }
            break;
        case 'alias':
            names(body.type, into);
            break;
        // Words name no other type, and a value no type was generated with is of none.
    }
}

/** Adds every item `planned` names to `into`. */
export function names(planned: Planned, into: Item[]): void {
    switch (planned.kind) {
        case 'item':
            into.push(planned.item);
            break;
        case 'nullable':
        case 'secret':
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

/** Whether the alias `item` of `type` names itself through aliases alone. */
export function namesItself(item: Item, type: Planned): boolean {
    const seen = new Set<Item>();
    const next: Item[] = [];
    names(type, next);
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at === item) {
            return true;
        }
        if (seen.has(at)) {
            continue;
        }
        seen.add(at);
        if (at.body.kind === 'alias') {
            names(at.body.type, next);
        }
    }
    return false;
}

/**
 * Whether `name`, a type's name in the model, is one every language writes a type by as it is: a
 * capital, then letters, digits and `_`. A word a language keeps for itself is spelled as any
 * type's name is (`List_` in PHP), and is the same word made of its words.
 */
function kept(name: string): boolean {
    return /^[A-Z]\w*$/u.test(name);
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
    open: boolean;
    secret: boolean;
}

/**
 * What makes a plan: the items so far, each name that collided, each name taken, in lower case, with
 * the text that took it, and each model name's item.
 *
 * A stem is the words of its name joined, and a name is free in any case only where its words are,
 * so a stem is free wherever its name is; the one stem left to keep clear is the language's own.
 */
class Planner {
    readonly language: Language;
    readonly items: Taken[] = [];
    readonly collisions: Collision[] = [];
    /** Whether a name is one of phpstan's types and not a class. */
    readonly #shapes: boolean;
    /** Whether a description is the Markdown its schema has. */
    readonly #live: boolean | undefined;
    /** Whether a field holds what its schema's `default` says. */
    readonly #defaults: boolean;
    /** Whether a secret was planned. */
    secret = false;
    /** How many secrets what is being planned is written in place in. */
    #within = 0;
    readonly #names = new Map<string, string>();
    /** The item of each of the model's names. */
    readonly byName = new Map<string, Taken>();
    /** Where each closed set of strings and each shape is in the model. */
    readonly sources: { words: [Item, Type][]; shapes: [Item, Shape][] } = {
        words: [],
        shapes: [],
    };

    constructor(language: Language, { shapes, live, defaults }: Asked) {
        this.language = language;
        this.#shapes = shapes === true && language === 'php';
        this.#live = live;
        // A shape, whose field that is left out is not there, writes none of them.
        this.#defaults = defaults === true;
    }

    /**
     * A description as it is handed to the writer of a doc comment, which keeps the comment whole
     * whatever this hands it: plain text to whatever reads one, or the Markdown its schema has, in
     * Rust with no block of code, since rustdoc runs one as a test, whoever wrote it.
     */
    said(doc: string | undefined): string | undefined {
        if (doc === undefined) {
            return undefined;
        }
        if (this.#live !== true) {
            return inert(doc);
        }
        return this.language === 'rust' ? blockless(doc) : doc;
    }

    /**
     * The item of the model's type `name`: the one taken for it, or a new one with `doc`. Every
     * name is taken before anything refers to one, so a reference finds the item of its name.
     */
    named(name: string, doc: string | undefined): Taken {
        const known = this.byName.get(name);
        if (known !== undefined) {
            return known;
        }
        const item = this.take(name, doc, kept(name));
        this.byName.set(name, item);
        return item;
    }

    /**
     * A new item named after `text`, as it is where `kept`, with `doc`, which is any value until it
     * is read.
     */
    take(text: string, doc: string | undefined, kept = false): Taken {
        const [name, stem] = this.free(text, kept);
        this.#names.set(lower(name), text);
        const body: Body = { kind: 'alias', type: { kind: 'any' } };
        const item: Taken = { name, stem, doc, body, open: false, secret: this.#within > 0 };
        this.items.push(item);
        return item;
    }

    /**
     * Opens every item that can be, each union of them with a type of its own for a value it does
     * not say, but in Rust, whose enum has a variant for one.
     */
    open(): void {
        const open = opened(this.items);
        const unions = this.items.flatMap((item) => {
            item.open = open.has(item);
            const told = toldApart(item.body);
            return told === undefined || !item.open || this.language === 'rust'
                ? []
                : [{ item, told }];
        });
        for (const { item, told } of unions) {
            const { body } = item;
            // The generator names it, so a type of the schema's that has the name is no collision
            // with it.
            const found = this.collisions.length;
            const other = this.take(
                `${item.name} unrecognised`,
                `A \`${item.name}\` this type was not generated with, as it came.`,
            );
            this.collisions.length = found;
            other.secret = this.secret;
            if (body.kind === 'tagged') {
                item.body = { ...body, other };
            }
            if (body.kind === 'untagged') {
                item.body = { ...body, options: [...body.options, { kind: 'item', item: other }] };
            }
            other.body = { kind: 'unrecognised', union: item, ...told };
        }
    }

    /**
     * The name of a type `text` gives, and the stem of its file, each free: as it is, or with the
     * first number from 2 that frees both. A text with no letter, or one whose first word starts
     * with a digit, is named as a type, so that no name starts with the `_` a digit is given: that
     * name would be its file's stem too, and a Rust module or a Python field of the same name would
     * hide it. A text `kept` is the name itself, and its number is written after it.
     */
    free(text: string, kept: boolean): [string, string] {
        const lettered = /^[^A-Za-z0-9]*[A-Za-z]/u.test(text) ? text : `type ${text}`;
        const named = (number: number | undefined): [string, string] => {
            const after = number === undefined ? '' : ` ${String(number)}`;
            const said = kept ? text + after.trimStart() : cased(lettered + after, 'pascal');
            const written = spelled(this.language, said, 'type');
            const name = this.#shapes ? unreserved(written) : written;
            return [name, stemOf(this.language, name)];
        };
        const taken = ([name, stem]: [string, string]): boolean =>
            this.#names.has(lower(name)) || stem === RESERVED_STEMS[this.language];
        const first = named(undefined);
        if (!taken(first)) {
            return first;
        }
        const [name] = first;
        const before = this.#names.get(lower(name));
        this.collisions.push({ name, within: undefined, first: before, second: text });
        for (let number = 2; ; number++) {
            const next = named(number);
            if (!taken(next)) {
                return next;
            }
        }
    }

    /** The name `taken` for the field or the value `text` of the type `within`. */
    member(within: string, text: string, taken: Name): string {
        if (taken.wanted !== undefined) {
            const [name, first] = taken.wanted;
            this.collisions.push({ name, within, first, second: text });
        }
        return taken.name;
    }

    /** What `shape`, the type of `item`, is. */
    shape(shape: Shape, item: Item): Body {
        const name = item.name;
        this.sources.shapes.push([item, shape]);
        switch (shape.kind) {
            case 'struct':
                return { kind: 'struct', fields: this.fields(shape, name, this.members()) };
            case 'tagged': {
                const called = new Members(this.language, 'type');
                const variants: Choice[] = [];
                for (const variant of shape.variants) {
                    const taken = this.take(`${name} ${variant.value}`, this.said(variant.doc));
                    // The field the tag is is named first, so that a field is named alike in
                    // every language, Rust's enum holding the tag all the same.
                    const members = this.members();
                    const member = members.take(shape.tag, 'tag').name;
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
                        name: called.takeCased(variant.value, 'pascal', 'variant').name,
                        item: taken,
                    });
                }
                return { kind: 'tagged', tag: shape.tag, variants };
            }
            case 'untagged': {
                const keys = keyed(shape.options);
                return {
                    kind: 'untagged',
                    options: shape.options.map((option, at) => {
                        const key = keys?.[at];
                        const base =
                            key === undefined
                                ? `${name} option ${String(at + 1)}`
                                : `${name} ${key}`;
                        return this.planned(option, base);
                    }),
                };
            }
            case 'alias': {
                const texts = shape.type.kind === 'enum' ? strings(shape.type.values) : undefined;
                if (texts !== undefined) {
                    this.sources.words.push([item, shape.type]);
                    return { kind: 'words', words: this.words(texts, name) };
                }
                return { kind: 'alias', type: this.planned(shape.type, within(shape.type, name)) };
            }
        }
    }

    /** The names of one struct's members, in Python kept clear of the built-ins it refers to. */
    members(): Members {
        return this.language === 'python'
            ? Members.fields(this.language, ...PYTHON_BUILT_INS)
            : Members.fields(this.language);
    }

    /** The fields of `fields`, named among `members`, the types in place in them after `base`. */
    fields(fields: Struct, base: string, members: Members): Fields {
        const written: Member[] = fields.fields.map((field) => {
            const taken = members.take(field.name, 'field');
            const name = this.member(base, field.name, taken);
            return {
                json: field.name,
                name,
                type: this.planned(field.type, `${base} ${field.name}`),
                required: field.required,
                doc: this.said(field.doc),
                ...(this.#defaults ? { preset: field.preset } : {}),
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
                const { name } = members.take('rest');
                const type = this.planned(fields.rest.type, `${base} value`);
                return { kind: 'typed', name, type };
            }
        }
    }

    /**
     * The words of a closed set of `values`, each once, each named as a case of an enum, a member:
     * in Pascal case no word another language keeps from a type is one it keeps from a member, so
     * only PHP's names, kept from a type in any case, are named apart. TypeScript and Python write
     * no word by a name, so none of theirs collide.
     */
    words(values: readonly string[], within: string): Word[] {
        const written = this.language === 'rust' || this.language === 'php';
        const called = new Members(this.language, 'member');
        const words: Word[] = [];
        for (const value of values) {
            if (words.some((word) => word.value === value)) {
                continue;
            }
            const taken = called.takeCased(value, 'pascal', 'value');
            const name = written ? this.member(within, value, taken) : taken.name;
            words.push({ value, name });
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
                return this.constants(type, type.values, base);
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
            case 'secret': {
                this.secret = true;
                this.#within++;
                const inner = this.planned(type.inner, base);
                this.#within--;
                return { kind: 'secret', inner };
            }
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
     * A closed set of `values`, the type `type`: a type of its own where they are strings, that type
     * or null where `null` is among them too, and otherwise the values themselves.
     */
    constants(type: Type, values: readonly Constant[], base: string): Planned {
        const texts = strings(values);
        if (texts !== undefined) {
            return this.wordItem(type, texts, base);
        }
        // Values that are not all strings are strings and null where they are strings without it.
        const others = strings(values.filter((value) => value.kind !== 'null'));
        if (others !== undefined) {
            return { kind: 'nullable', inner: this.wordItem(type, others, base) };
        }
        return { kind: 'constants', values };
    }

    /** An item of the strings `texts` of `type`, named after `base`. */
    wordItem(type: Type, texts: readonly string[], base: string): Planned {
        const item = this.take(base, undefined);
        this.sources.words.push([item, type]);
        item.body = { kind: 'words', words: this.words(texts, item.name) };
        return { kind: 'item', item };
    }
}

/**
 * The member each of a union's `options` written in place is known by, `undefined` for one that is
 * not written in place: the one member of an object that is always there, as serde writes an enum
 * tagged by the names of its variants. `undefined` where an option written in place is anything
 * else, or two are known by one member.
 */
export function keyed(options: readonly Type[]): (string | undefined)[] | undefined {
    const keys: (string | undefined)[] = [];
    for (const given of options) {
        const option = plain(given);
        if (option.kind === 'nullable' && plain(option.inner).kind === 'inline') {
            return undefined;
        }
        if (option.kind !== 'inline') {
            keys.push(undefined);
            continue;
        }
        const shape = option.shape;
        const [field, ...others] = shape.kind === 'struct' ? shape.fields : [];
        const told = shape.kind === 'struct' && shape.rest.kind !== 'typed';
        if (!told || field === undefined || others.length > 0 || !field.required) {
            return undefined;
        }
        if (keys.includes(field.name)) {
            return undefined;
        }
        keys.push(field.name);
    }
    return keys;
}

/**
 * What a type written in place in `type`, which has the name `name`, is named after: `name`, or what
 * its value is where `type` is that type or null, which are two types and cannot both have it.
 */
function within(type: Type, name: string): string {
    const inner = plain(type.kind === 'nullable' ? type.inner : type);
    return inner.kind === 'enum' || inner.kind === 'inline' ? `${name} value` : name;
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
 * the file in TypeScript and Go, and the class in PHP, Java and Swift.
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
        case 'go':
            return cased(name, 'snake');
        case 'php':
        case 'java':
        case 'swift':
            return name;
    }
}

/** A name as it is taken among a struct's members or an enum's variants. */
export interface Name {
    /** The name, free. */
    readonly name: string;
    /** The name that was wanted and the text that has it, where it was taken. */
    readonly wanted: readonly [string, string] | undefined;
}

/** The place a field's name stands in. */
const FIELD: Readonly<Record<Language, Place>> = {
    go: 'member',
    java: 'member',
    php: 'variable',
    python: 'member',
    rust: 'member',
    swift: 'member',
    typescript: 'member',
};

/**
 * The names of the members of one struct, or the variants of one enum, as they are taken: the names
 * of a scope, which numbers one that is taken.
 */
export class Members {
    readonly #taken: Roll;

    /** The names of `place` in `language`, each kept clear of `reserved` by a `_`. */
    constructor(language: Language, place: Place, ...reserved: string[]) {
        this.#taken = new Roll(language, place, false, reserved);
    }

    /**
     * The fields of a struct in `language`, each kept clear of `reserved`: members, and in PHP the
     * parameters of a constructor that promotes them.
     */
    static fields(language: Language, ...reserved: string[]): Members {
        return new Members(language, FIELD[language], ...reserved);
    }

    /**
     * The name of a field `text` names, or `fallback` names where `text` holds no word: in
     * TypeScript the JSON's own, which any text can be.
     */
    take(text: string, fallback: string = text): Name {
        switch (this.#taken.language) {
            case 'typescript':
                return { name: text, wanted: undefined };
            case 'go':
                return this.takeCased(text, 'pascal', fallback);
            case 'php':
            case 'java':
            case 'swift':
                return this.takeCased(text, 'camel', fallback);
            default:
                return this.takeCased(text, 'snake', fallback);
        }
    }

    /**
     * The name `text` gives in `casing`, or `fallback`, a word, gives where it holds no word, free
     * among those taken: as it is, or with the first number from 2 that frees it. A text that is
     * known to hold a word needs no fallback.
     */
    takeCased(text: string, casing: Exclude<Casing, 'kebab'>, fallback: string = text): Name {
        const own = cased(text, casing);
        const found = this.#taken.take(own === '' ? cased(fallback, casing) : own, casing, text);
        return { name: found.name, wanted: found.yielded };
    }
}
