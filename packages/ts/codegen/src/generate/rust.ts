// The types of a plan in Rust, with serde, as the Rust crate writes them.
//
// A module for each type, which `mod.rs` declares and re-exports, so that each refers to another as
// `super::Name`, and re-exports each through `self::`, since a module named as a crate, `serde`
// for a type `Serde`, is ambiguous beside that crate otherwise. Every other path is written whole,
// from the root of its crate, so that no type of the model hides the one meant. A field that holds
// the struct it is in by value, itself or through others, is boxed; an alias that names itself is a
// struct of one field, read as that field. A description is written as prose, an example in it
// fenced as `text`, so that rustdoc never runs it as a test.

import { byBytes } from '@nightworksio/lunarlight-bytes';

import { literal } from '../literal.ts';
import { unreserved } from '../reserved.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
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
            "fn tag_of<'a, E>(value: &'a ::serde_json::Value, tag: &'static str) -> ::std::result::Result<&'a str, E>",
            'where',
            '    E: ::serde::de::Error,',
            '{',
            '    match value.get(tag) {',
            '        ::std::option::Option::Some(::serde_json::Value::String(found)) => ::std::result::Result::Ok(found),',
            '        ::std::option::Option::Some(_) => ::std::result::Result::Err(E::custom(::std::format_args!("`{tag}` is not a string"))),',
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
    for (const item of items) {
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
        writer.doc(prose(item.doc));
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
                writer.line(`#[serde(rename = ${quoted(word.value)})]`);
                writer.line(`${word.name},`);
            }
            if (item.open === true) {
                writer.doc(UNRECOGNISED_DOC);
                writer.line('#[serde(untagged)]');
                const other = unrecognised(body.words.map((word) => word.name));
                writer.line(`${other}(::std::string::String),`);
            }
            writer.close('}');
            break;
        case 'alias':
            if (namesItself(item, body.type)) {
                derive(writer, DERIVE);
                writer.line('#[serde(transparent)]');
                writer.line(`pub struct ${item.name}(pub ${typed(body.type, item)});`);
            } else {
                writer.line(`pub type ${item.name} = ${typed(body.type, item)};`);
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
    writer.line(`#[serde(tag = ${quoted(body.tag)})]`);
    writer.open(`pub enum ${item.name} {`);
    for (const choice of body.variants) {
        if (choice.item.doc !== undefined) {
            writer.doc(prose(choice.item.doc));
        }
        writer.line(`#[serde(rename = ${quoted(choice.value)})]`);
        writer.line(`${choice.name}(${reference(choice.item, item)}),`);
    }
    if (item.open !== true) {
        writer.close('}');
        return;
    }
    const other = unrecognised(body.variants.map((choice) => choice.name));
    writer.doc(UNRECOGNISED_DOC);
    writer.line('#[serde(untagged)]');
    writer.line(`${other}(::serde_json::Value),`);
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
    const called = new Members('rust');
    const variants: string[] = [];
    for (const option of body.options) {
        const { name } = called.takeCased(variant(option), 'pascal', 'type');
        writer.line(option.kind === 'null' ? `${name},` : `${name}(${typed(option, item)}),`);
        variants.push(name);
    }
    const every = item.open === true ? keys(body.options) : undefined;
    if (every === undefined) {
        writer.close('}');
        return;
    }
    const other = unrecognised(variants);
    writer.doc(UNRECOGNISED_DOC);
    writer.line(`${other}(::serde_json::Value),`);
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
    derive(writer, DERIVE);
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
        writer.line(`pub ${held.rest.name}: ${map(typed(held.rest.type, undefined))},`);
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
        writer.doc(prose(field.doc));
    }
    // A raw identifier is the word after its `r#`.
    if (field.json !== field.name && `r#${field.json}` !== field.name) {
        writer.line(`#[serde(rename = ${quoted(field.json)})]`);
    }
    let some = false;
    let written: string;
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
    writer.line(`pub ${field.name}: ${written},`);
    return some;
}

/** `planned` as a Rust type, in the item `owner` where it is held by value there. */
function typed(planned: Planned, owner: Item | undefined): string {
    switch (planned.kind) {
        case 'any':
        case 'constants':
            return '::serde_json::Value';
        case 'null':
            return '()';
        case 'boolean':
            return 'bool';
        case 'integer':
            return planned.width;
        case 'number':
            return 'f64';
        case 'string':
            return '::std::string::String';
        case 'list':
            return `::std::vec::Vec<${typed(planned.item, undefined)}>`;
        case 'tuple': {
            // A schema's tuple has an element at least, which `prefixItems` says.
            const items = planned.items.map((item) => typed(item, owner)).join(', ');
            return planned.items.length === 1 ? `(${items},)` : `(${items})`;
        }
        case 'map':
            return map(typed(planned.value, undefined));
        case 'nullable':
            return option(typed(planned.inner, owner));
        case 'item':
            return reference(planned.item, owner);
    }
}

/** The type of `item`, boxed where the item `owner` holds it by value and it holds that item. */
function reference(item: Item, owner: Item | undefined): string {
    const name = `super::${item.name}`;
    return owner !== undefined && reaches(item, owner) ? `::std::boxed::Box<${name}>` : name;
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
            into.push(...body.variants.map((choice) => choice.item));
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
        derive(writer, opened);
        writer.line('#[non_exhaustive]');
    } else {
        derive(writer, closed);
    }
}

/** The name of the variant of any other value, free among `names`. */
function unrecognised(names: readonly string[]): string {
    const taken = new Members('rust');
    for (const name of names) {
        taken.takeCased(name, 'pascal', 'type');
    }
    return taken.takeCased('unrecognised', 'pascal', 'type').name;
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

/** Writes how the enum `name` is read. */
function reading(writer: Writer, name: string, { asked, held, variants, other }: Reading): void {
    writer.blank();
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

function derive(writer: Writer, traits: readonly string[]): void {
    writer.open('#[derive(');
    for (const name of traits) {
        writer.line(`${name},`);
    }
    writer.close(')]');
}

/** Members of `value`, by any name. */
function map(value: string): string {
    return `::std::collections::BTreeMap<::std::string::String, ${value}>`;
}

function option(held: string): string {
    return `::std::option::Option<${held}>`;
}

function quoted(text: string): string {
    return literal('rust', text);
}

/** The name a module whose file is `stem` is declared by: raw where it is a keyword. */
function moduleName(stem: string): string {
    return unreserved('rust', stem, 'variable');
}

/**
 * The words rustdoc reads a fence's info string as Rust by, beside `edition…` and `ignore-…`.
 */
const RUST_FENCE: ReadonlySet<string> = new Set([
    'rust',
    'should_panic',
    'no_run',
    'ignore',
    'test_harness',
    'compile_fail',
    'standalone_crate',
]);

/** Rust's white space, which `char::is_whitespace` and `str::trim` read. */
const WHITE = /^[\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]*$/u;

/** Rust's white space, as the words of an info string are parted by it. */
const PARTED = /[\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000,]/u;

/**
 * `doc` as rustdoc reads it as prose and never as a test. Rustdoc runs a code block it reads as
 * Rust, an unlabelled fence, one labelled with its own words, or a block indented four spaces after
 * a blank line, as a doctest of the crate the types are in, and a schema's description often holds
 * an example in JSON. So each such fence is labelled `text`, and each indented block is fenced as
 * `text`.
 */
export function prose(doc: string): string {
    const reading = new Prose();
    for (const line of doc.replaceAll('\r\n', '\n').replaceAll('\r', '\n').split('\n')) {
        reading.read(line);
    }
    return reading.end();
}

/** A doc as `prose` writes it, read a line at a time: where the line is, and what is written. */
class Prose {
    readonly #written: string[] = [];
    /** The mark and the length of the fence the lines are in, where they are in one. */
    #fence: [string, number] | undefined;
    /** Whether the lines are in an indented block, which is written fenced. */
    #indented = false;
    /** The blank lines in an indented block not yet written, as the block may end before them. */
    #waiting = 0;
    /** Whether the line before was blank, as an indented block starts only after one. */
    #afterBlank = true;

    /** Reads the next line. */
    read(line: string): void {
        if (this.#fence !== undefined) {
            this.#fenced(line, this.#fence);
            return;
        }
        const blank = WHITE.test(line);
        if (this.#indented && this.#inBlock(line, blank)) {
            return;
        }
        this.#outside(line, blank);
    }

    /** What is written of the doc, the indented block it ends in closed. */
    end(): string {
        if (this.#indented) {
            this.#closeBlock();
        }
        return this.#written.join('\n');
    }

    /** A line in the fence of `mark` and `length`: written as it is, the fence ended where it closes. */
    #fenced(line: string, [mark, length]: [string, number]): void {
        if (closing(line, mark, length)) {
            this.#fence = undefined;
        }
        this.#written.push(line);
        this.#afterBlank = false;
    }

    /**
     * Whether a line after an indented block's is the block's: a blank, held until the block goes
     * on, or a line of code. A line that is neither closes the block, and is read outside it.
     */
    #inBlock(line: string, blank: boolean): boolean {
        if (blank) {
            this.#waiting += 1;
            return true;
        }
        const code = unindented(line);
        if (code !== undefined) {
            this.#written.push(...blanks(this.#waiting), code);
            this.#waiting = 0;
            return true;
        }
        // The line that ends the block is no line of code, wherever it stands.
        this.#closeBlock();
        return false;
    }

    /** Closes the indented block, the blank lines that ended it written after it. */
    #closeBlock(): void {
        this.#written.push('```', ...blanks(this.#waiting));
        this.#waiting = 0;
        this.#indented = false;
    }

    /**
     * A line in no block: the first line of an indented block, after a blank one; a fence's opening,
     * labelled `text` where rustdoc would read it as Rust; or prose.
     */
    #outside(line: string, blank: boolean): void {
        const code = this.#afterBlank && !blank ? unindented(line) : undefined;
        if (code !== undefined) {
            this.#written.push('```text', code);
            this.#indented = true;
            return;
        }
        const opened = opening(line);
        if (opened === undefined) {
            this.#written.push(line);
        } else {
            const [mark, length, info] = opened;
            this.#fence = [mark, length];
            const label = `${line.slice(0, line.length - info.length)}text`;
            this.#written.push(readAsRust(info) ? label : line);
        }
        this.#afterBlank = blank;
    }
}

/** The line of an indented code block without its indentation: four spaces, or a tab. */
function unindented(line: string): string | undefined {
    if (line.startsWith('    ')) {
        return line.slice(4);
    }
    return line.startsWith('\t') ? line.slice(1) : undefined;
}

/**
 * The mark, the length and the info string of the fence `line` opens: up to three spaces, then
 * three or more of one of `` ` `` and `~`.
 */
function opening(line: string): [string, number, string] | undefined {
    const trimmed = line.replace(/^ +/u, '');
    const mark = trimmed[0];
    if (line.length - trimmed.length > 3 || (mark !== '`' && mark !== '~')) {
        return undefined;
    }
    const length = run(trimmed, mark);
    const info = trimmed.slice(length);
    return length >= 3 && !(mark === '`' && info.includes('`')) ? [mark, length, info] : undefined;
}

/** Whether `line` closes a fence of `length` of `mark`. */
function closing(line: string, mark: string, length: number): boolean {
    const trimmed = line.replace(/^ +/u, '');
    const count = run(trimmed, mark);
    return line.length - trimmed.length <= 3 && count >= length && WHITE.test(trimmed.slice(count));
}

/** How many of `mark` `text` starts with. */
function run(text: string, mark: string): number {
    let count = 0;
    while (text[count] === mark) {
        count += 1;
    }
    return count;
}

/**
 * Whether rustdoc reads a fence of `info` as Rust: where one of its words is its own, or none is
 * another's.
 */
function readAsRust(info: string): boolean {
    const rustdoc = (word: string): boolean =>
        RUST_FENCE.has(word) || word.startsWith('edition') || word.startsWith('ignore-');
    const words = info.split(PARTED).filter((word) => word !== '');
    return words.some(rustdoc) || words.length === 0;
}

/** `count` empty lines. */
function blanks(count: number): string[] {
    return Array.from({ length: count }, () => '');
}
