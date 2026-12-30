// The types of a plan in Rust, with serde, as the Rust crate writes them.
//
// A module for each type, which `mod.rs` declares and re-exports, so that each refers to another as
// `super::Name`, and re-exports each through `self::`, since a module named as a crate, `serde`
// for a type `Serde`, is ambiguous beside that crate otherwise. Every other path is written whole,
// from the root of its crate, so that no type of the model hides the one meant. A field that holds
// the struct it is in by value, itself or through others, is boxed; an alias that names itself is a
// struct of one field, read as that field. A description is written as plain text, so that
// rustdoc runs no example in it as a test, and links nothing in it. Where its Markdown is kept
// instead, it is handed over with no block of code in it.

import { append, byBytes } from '@nightworksio/lunarlight-shared';

import { literal } from '../literal.ts';
import { unreserved } from '../reserved.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import { put } from './layout.ts';
import { keys } from './open.ts';
import {
    type Body,
    type Fields,
    type Item,
    type Member,
    Members,
    names,
    type Plan,
    type Planned,
} from './plan.ts';
import {
    type Attributed,
    derive,
    generic,
    Layout,
    named,
    option,
    tuple,
    type Type,
    version,
} from './rust-layout.ts';

const DERIVE = [
    '::std::fmt::Debug',
    '::std::clone::Clone',
    '::std::cmp::PartialEq',
    '::serde::Serialize',
    '::serde::Deserialize',
];

const DERIVE_WORDS = [
    '::std::fmt::Debug',
    '::std::clone::Clone',
    '::std::marker::Copy',
    '::std::cmp::PartialEq',
    '::std::cmp::Eq',
    '::std::hash::Hash',
    '::serde::Serialize',
    '::serde::Deserialize',
];

/** What an open closed set of strings derives: a string it was not generated with is no `Copy`. */
const DERIVE_OPEN_WORDS = DERIVE_WORDS.filter((name) => name !== '::std::marker::Copy');

/**
 * What an open union derives, whose `Deserialize` is written out: one serde derives tries a variant
 * of any value after the others, and so says of a known tag's value that nothing takes it, rather
 * than what is wrong.
 */
const DERIVE_OPEN = DERIVE.filter((name) => name !== '::serde::Deserialize');

/** The doc of the variant of an open type that holds any other value. */
const UNRECOGNISED_DOC = 'A value this type was not generated with, as it came.';

/**
 * The functions an open union is read with: the doc and the lines of each, and the kinds of union
 * that read with it. A function shares no namespace with a type's module, and no type is named in
 * lower case, so none is hidden.
 */
const OPEN_FUNCTIONS: readonly (readonly [string, readonly string[], readonly Body['kind'][]])[] = [
    [
        'The string `value` holds under `tag`, which says which variant it is.',
        [
            "fn tag_of<'a, E>(",
            "    value: &'a ::serde_json::Value,",
            "    tag: &'static str,",
            ") -> ::std::result::Result<&'a str, E>",
            'where',
            '    E: ::serde::de::Error,',
            '{',
            '    match value.get(tag) {',
            '        ::std::option::Option::Some(::serde_json::Value::String(found)) => {',
            '            ::std::result::Result::Ok(found)',
            '        }',
            '        ::std::option::Option::Some(_) => {',
            '            ::std::result::Result::Err(E::custom(::std::format_args!("`{tag}` is not a string")))',
            '        }',
            '        ::std::option::Option::None => ::std::result::Result::Err(E::missing_field(tag)),',
            '    }',
            '}',
        ],
        ['tagged'],
    ],
    [
        "`value` without the member `tag`, as a variant's fields are written.",
        [
            'fn without_tag(mut value: ::serde_json::Value, tag: &str) -> ::serde_json::Value {',
            '    if let ::std::option::Option::Some(members) = value.as_object_mut() {',
            '        members.remove(tag);',
            '    }',
            '    value',
            '}',
        ],
        ['tagged'],
    ],
    [
        'What says which variant `value` is: itself where it is a string, or the\n' +
            'name of its one member.',
        [
            'fn key_of<E>(value: &::serde_json::Value) -> ::std::result::Result<&str, E>',
            'where',
            '    E: ::serde::de::Error,',
            '{',
            '    let key = match value {',
            '        ::serde_json::Value::String(key) => ::std::option::Option::Some(key),',
            '        ::serde_json::Value::Object(members) if members.len() == 1 => members.keys().next(),',
            '        _ => ::std::option::Option::None,',
            '    };',
            '    key.map(::std::string::String::as_str)',
            '        .ok_or_else(|| E::custom("neither a string nor an object of one member"))',
            '}',
        ],
        ['untagged'],
    ],
    [
        '`value`, read as what its tag or its key says it is.',
        [
            'fn read_as<T, E>(value: ::serde_json::Value) -> ::std::result::Result<T, E>',
            'where',
            '    T: ::serde::de::DeserializeOwned,',
            '    E: ::serde::de::Error,',
            '{',
            '    ::serde_json::from_value(value).map_err(E::custom)',
            '}',
        ],
        ['tagged', 'untagged'],
    ],
];

const OPTIONAL = '#[serde(default, skip_serializing_if = "::std::option::Option::is_none")]';
const SOME = '#[serde(deserialize_with = "super::_some")]';
const PRESENT = '#[serde(deserialize_with = "::serde::Deserialize::deserialize")]';

const SOME_DOC =
    'Reads a field that may be left out and may be null: `None` where it is\n' +
    'left out, as its default says, and `Some(None)` where it is null.';

const SOME_FUNCTION = [
    "fn _some<'de, D, T>(deserializer: D) -> ::std::result::Result<::std::option::Option<T>, D::Error>",
    'where',
    "    D: ::serde::Deserializer<'de>,",
    "    T: ::serde::Deserialize<'de>,",
    '{',
    "    <T as ::serde::Deserialize<'de>>::deserialize(deserializer).map(::std::option::Option::Some)",
    '}',
];

/** The files of `plan`: a module for each type, and `mod.rs`. */
export function rustFiles(plan: Plan): File[] {
    const files: File[] = [];
    let some = false;
    for (const item of plan.items) {
        const [text, wanted] = written(item);
        some ||= wanted;
        files.push({ path: `${item.stem}.rs`, text });
    }
    files.push({ path: 'mod.rs', text: module(plan, some) });
    return files;
}

/** `mod.rs`, of every type of `plan`, which has one at least. */
function module(plan: Plan, some: boolean): string {
    const writer = new Writer('rust');
    writer.comment(HEADER);
    const items = [...plan.items].sort((one, other) => byBytes(one.stem, other.stem));
    writer.blank();
    for (const item of items) {
        writer.line(`mod ${moduleName(item.stem)};`);
    }
    writer.blank();
    // rustfmt puts a `use` where its path's number says, and a `mod` where its name's bytes do.
    for (const item of [...items].sort((one, other) => version(one.stem, other.stem))) {
        writer.line(`pub use self::${moduleName(item.stem)}::${item.name};`);
    }
    if (some) {
        functionOf(writer, SOME_DOC, SOME_FUNCTION);
    }
    const open = new Set(items.filter((item) => item.open === true).map((item) => item.body.kind));
    for (const [doc, lines, by] of OPEN_FUNCTIONS) {
        if (by.some((kind) => open.has(kind))) {
            functionOf(writer, doc, lines);
        }
    }
    return writer.text;
}

/** Writes a function of `mod.rs`, after a blank line, with its doc. */
function functionOf(writer: Writer, doc: string, lines: readonly string[]): void {
    writer.blank();
    writer.doc(doc);
    for (const line of lines) {
        writer.line(line);
    }
}

/**
 * Whether Rust warns of the type's name `name`: one the schema gives keeps a `_` it is written with
 * between two other characters, which Rust takes in a type's name and warns of.
 */
export function warned(name: string): boolean {
    return /[^_]_+[^_]/u.test(name);
}

function written(item: Item): [string, boolean] {
    const writer = new Writer('rust');
    writer.comment(HEADER);
    writer.blank();
    if (item.doc !== undefined) {
        writer.doc(item.doc);
    }
    if (warned(item.name)) {
        writer.line('#[allow(non_camel_case_types)]');
    }
    let some = false;
    const body = item.body;
    switch (body.kind) {
        case 'struct':
        case 'variant':
            some = fields(writer, item, body.fields);
            break;
        case 'tagged':
            tagged(writer, item, body);
            break;
        case 'untagged':
            untagged(writer, item, body);
            break;
        case 'words':
            deriveOpen(writer, item, DERIVE_WORDS, DERIVE_OPEN_WORDS);
            writer.open(`pub enum ${item.name} {`);
            for (const word of body.words) {
                renamed(writer, word.value, 'item');
                writer.line(`${word.name},`);
            }
            if (item.open === true) {
                writer.doc(UNRECOGNISED_DOC);
                writer.line('#[serde(untagged)]');
                const other = unrecognised(body.words.map((word) => word.name));
                put(writer, MEMBER.variant(other, STRING));
            }
            writer.close('}');
            break;
        case 'alias':
            if (namesItself(item, body.type)) {
                put(writer, derive(DERIVE));
                writer.line('#[serde(transparent)]');
                put(writer, TOP.wrapped(item.name, typed(body.type, item)));
            } else {
                put(writer, TOP.assigned(`pub type ${item.name} =`, typed(body.type, item), ';'));
            }
            break;
    }
    return [writer.text, some];
}

/**
 * Writes the enum `item` of the variants of `body`, which serde tells apart by the member its tag
 * names, each variant holding the struct of its value.
 */
function tagged(writer: Writer, item: Item, body: Extract<Body, { kind: 'tagged' }>): void {
    deriveOpen(writer, item, DERIVE, DERIVE_OPEN);
    put(writer, TOP.attribute(`tag = ${quoted(body.tag)}`, 'item'));
    writer.open(`pub enum ${item.name} {`);
    for (const choice of body.variants) {
        if (choice.item.doc !== undefined) {
            writer.doc(choice.item.doc);
        }
        renamed(writer, choice.value, 'item');
        put(writer, MEMBER.variant(choice.name, reference(choice.item, item)));
    }
    if (item.open !== true) {
        writer.close('}');
        return;
    }
    const other = unrecognised(body.variants.map((choice) => choice.name));
    writer.doc(UNRECOGNISED_DOC);
    writer.line('#[serde(untagged)]');
    put(writer, MEMBER.variant(other, VALUE));
    writer.close('}');
    const tag = quoted(body.tag);
    reading(writer, item.name, {
        asked: `tag_of::<D::Error>(&value, ${tag})`,
        held: `super::without_tag(value, ${tag})`,
        variants: body.variants.map((choice) => [quoted(choice.value), choice.name]),
        other,
    });
}

/**
 * Writes the enum `item` of the options of `body`, which serde tries in order: each a variant named
 * for its type, and `null` a variant that holds nothing.
 */
function untagged(writer: Writer, item: Item, body: Extract<Body, { kind: 'untagged' }>): void {
    deriveOpen(writer, item, DERIVE, DERIVE_OPEN);
    writer.line('#[serde(untagged)]');
    writer.open(`pub enum ${item.name} {`);
    const called = new Members('rust', 'type');
    const variants: string[] = [];
    for (const option of body.options) {
        const { name } = called.takeCased(variant(option), 'pascal');
        put(
            writer,
            option.kind === 'null' ? [`${name},`] : MEMBER.variant(name, typed(option, item)),
        );
        variants.push(name);
    }
    const every = item.open === true ? keys(body.options) : undefined;
    if (every === undefined) {
        writer.close('}');
        return;
    }
    const other = unrecognised(variants);
    writer.doc(UNRECOGNISED_DOC);
    put(writer, MEMBER.variant(other, VALUE));
    writer.close('}');
    reading(writer, item.name, {
        asked: 'key_of::<D::Error>(&value)',
        held: 'value',
        variants: every.map((own, at) => [own.map(quoted).join(' | '), String(variants[at])]),
        other,
    });
}

/** Writes the struct `item` of `held`, and answers whether a field is read with `_some`. */
function fields(writer: Writer, item: Item, held: Fields): boolean {
    const name = item.name;
    put(writer, derive(DERIVE));
    if (held.rest.kind === 'closed' && item.open !== true) {
        writer.line('#[serde(deny_unknown_fields)]');
    }
    if (held.fields.length === 0 && held.rest.kind !== 'typed') {
        writer.line(`pub struct ${name} {}`);
        return false;
    }
    let some = false;
    writer.open(`pub struct ${name} {`);
    for (const field of held.fields) {
        some = member(writer, item, field) || some;
    }
    if (held.rest.kind === 'typed') {
        writer.line('#[serde(flatten)]');
        const rest = map(typed(held.rest.type, undefined));
        put(writer, MEMBER.assigned(`pub ${held.rest.name}:`, rest, ','));
    }
    writer.close('}');
    return some;
}

/**
 * Writes `field` of the struct `item`, and answers whether it is read with `_some`. One that may be
 * `null` and left out both is an option of an option, which `_some` reads so that a `null` written
 * is told from a member left out.
 */
function member(writer: Writer, item: Item, field: Member): boolean {
    if (field.doc !== undefined) {
        writer.doc(field.doc);
    }
    // A raw identifier is the word after its `r#`.
    if (field.json !== field.name && `r#${field.json}` !== field.name) {
        renamed(writer, field.json, 'field');
    }
    let some = false;
    let written: Type;
    if (field.type.kind === 'nullable' && field.required) {
        writer.line(PRESENT);
        written = option(typed(field.type.inner, item));
    } else if (field.type.kind === 'nullable') {
        some = true;
        writer.line(OPTIONAL);
        writer.line(SOME);
        written = option(option(typed(field.type.inner, item)));
    } else if (field.required) {
        written = typed(field.type, item);
    } else {
        writer.line(OPTIONAL);
        written = option(typed(field.type, item));
    }
    put(writer, MEMBER.assigned(`pub ${field.name}:`, written, ','));
    return some;
}

/** `planned` as a Rust type, in the item `owner` where it is held by value there. */
function typed(planned: Planned, owner: Item | undefined): Type {
    switch (planned.kind) {
        case 'any':
        case 'constants':
            return VALUE;
        case 'null':
            return named('()');
        case 'boolean':
            return named('bool');
        case 'integer':
            return named(planned.width);
        case 'number':
            return named('f64');
        case 'string':
            return STRING;
        case 'list':
            return generic('::std::vec::Vec', [typed(planned.item, undefined)]);
        case 'tuple':
            // A schema's tuple has an element at least, which `prefixItems` says.
            return tuple(planned.items.map((item) => typed(item, owner)));
        case 'map':
            return map(typed(planned.value, undefined));
        case 'nullable':
            return option(typed(planned.inner, owner));
        case 'item':
            return reference(planned.item, owner);
    }
}

/** The type of `item`, boxed where the item `owner` holds it by value and it holds that item. */
function reference(item: Item, owner: Item | undefined): Type {
    const name = named(`super::${item.name}`);
    return owner !== undefined && reaches(item, owner)
        ? generic('::std::boxed::Box', [name])
        : name;
}

/** The words a variant of an untagged union that holds `planned` is named by. */
function variant(planned: Planned): string {
    switch (planned.kind) {
        case 'any':
        case 'constants':
            return 'value';
        case 'nullable':
            return variant(planned.inner);
        case 'item':
            return planned.item.name;
        default:
            // `null`, `boolean`, `integer`, `number`, `string`, `list`, `tuple` and `map`, each as
            // its kind is named.
            return planned.kind;
    }
}

/** Whether the item `from` holds the item `to` by value, itself or through others. */
function reaches(from: Item, to: Item): boolean {
    const seen = new Set<Item>();
    const next = [from];
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at === to) {
            return true;
        }
        if (seen.has(at)) {
            continue;
        }
        seen.add(at);
        held(at.body, next);
    }
    return false;
}

/** Whether the alias `item` of `type` names itself through aliases alone. */
function namesItself(item: Item, type: Planned): boolean {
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

/** Adds the items `body` holds by value to `into`. */
function held(body: Body, into: Item[]): void {
    switch (body.kind) {
        case 'struct':
        case 'variant':
            for (const field of body.fields.fields) {
                byValue(field.type, into);
            }
            break;
        case 'tagged':
            append(
                into,
                body.variants.map((choice) => choice.item),
            );
            break;
        case 'untagged':
            for (const option of body.options) {
                byValue(option, into);
            }
            break;
        case 'alias':
            byValue(body.type, into);
            break;
        // Words hold no other type, and Rust writes a value it does not recognise as a variant.
    }
}

/** Adds the items `planned` holds by value to `into`: not those of a list or a map. */
function byValue(planned: Planned, into: Item[]): void {
    switch (planned.kind) {
        case 'item':
            into.push(planned.item);
            break;
        case 'nullable':
            byValue(planned.inner, into);
            break;
        case 'tuple':
            for (const item of planned.items) {
                byValue(item, into);
            }
            break;
        // Every other type holds no item, or holds it apart from the value, as a list or a map does.
    }
}

/**
 * Writes a `derive` of `closed`, or, where the enum `item` is open, of `opened`, and that a match on
 * it is to expect a variant it has not got: the next client may name what this one does not
 * recognise.
 */
function deriveOpen(
    writer: Writer,
    item: Item,
    closed: readonly string[],
    opened: readonly string[],
): void {
    if (item.open === true) {
        put(writer, derive(opened));
        writer.line('#[non_exhaustive]');
    } else {
        put(writer, derive(closed));
    }
}

/** The name of the variant of any other value, free among `names`. */
function unrecognised(names: readonly string[]): string {
    const taken = new Members('rust', 'type');
    for (const name of names) {
        taken.takeCased(name, 'pascal');
    }
    return taken.takeCased('unrecognised', 'pascal').name;
}

/** How an enum is read. */
interface Reading {
    /** The function of `mod.rs` that says which variant the value is. */
    readonly asked: string;
    /** The value as a variant holds it. */
    readonly held: string;
    /** Each variant: a pattern of what `asked` says, and its name. */
    readonly variants: readonly (readonly [string, string])[];
    /** The variant of what none of them is. */
    readonly other: string;
}

/**
 * Writes how the enum `name` is read.
 *
 * A pattern and a variant's name are as long as a schema makes them, and rustfmt breaks an arm of
 * the two in more ways than its width says. So the `impl` is marked as one rustfmt leaves as it is
 * written.
 */
function reading(writer: Writer, name: string, { asked, held, variants, other }: Reading): void {
    writer.blank();
    writer.line('#[rustfmt::skip]');
    writer.open(`impl<'de> ::serde::Deserialize<'de> for ${name} {`);
    writer.line('fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>');
    writer.line('where');
    writer.line("    D: ::serde::Deserializer<'de>,");
    writer.open('{');
    writer.line(
        'let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;',
    );
    writer.open(`match super::${asked}? {`);
    for (const [pattern, variant] of variants) {
        writer.line(`${pattern} => super::read_as(${held}).map(Self::${variant}),`);
    }
    writer.line(`_ => ::std::result::Result::Ok(Self::${other}(value)),`);
    writer.close('}');
    writer.close('}');
    writer.close('}');
}

/** What is written at no depth: a type, and what is said of it. */
const TOP = new Layout(0);

/** What is written a level deep: a field, a variant, and what is said of either. */
const MEMBER = new Layout(1);

/** The type of any value. */
const VALUE = named('::serde_json::Value');

/** The type of a string. */
const STRING = named('::std::string::String');

/** Writes that what follows, of `kind`, is `json` in the JSON. */
function renamed(writer: Writer, json: string, kind: Attributed): void {
    put(writer, MEMBER.attribute(`rename = ${quoted(json)}`, kind));
}

/** Members of `value`, by any name. */
function map(value: Type): Type {
    return generic('::std::collections::BTreeMap', [STRING, value]);
}

function quoted(text: string): string {
    return literal('rust', text);
}

/** The name a module whose file is `stem` is declared by: raw where it is a keyword. */
function moduleName(stem: string): string {
    return unreserved('rust', stem, 'variable');
}
