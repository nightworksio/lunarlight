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
import {
    type Body,
    type Fields,
    type Item,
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
        writer.blank();
        writer.doc(SOME_DOC);
        for (const line of SOME_FUNCTION) {
            writer.line(line);
        }
    }
    return writer.text;
}

function written(item: Item): [string, boolean] {
    const writer = new Writer('rust');
    writer.comment(HEADER);
    writer.blank();
    if (item.doc !== undefined) {
        writer.doc(prose(item.doc));
    }
    let some = false;
    const body = item.body;
    switch (body.kind) {
        case 'struct':
        case 'variant':
            some = fields(writer, item, body.fields);
            break;
        case 'tagged':
            derive(writer, DERIVE);
            writer.line(`#[serde(tag = ${quoted(body.tag)})]`);
            writer.open(`pub enum ${item.name} {`);
            for (const choice of body.variants) {
                if (choice.item.doc !== undefined) {
                    writer.doc(prose(choice.item.doc));
                }
                writer.line(`#[serde(rename = ${quoted(choice.value)})]`);
                writer.line(`${choice.name}(${reference(choice.item, item)}),`);
            }
            writer.close('}');
            break;
        case 'untagged': {
            derive(writer, DERIVE);
            writer.line('#[serde(untagged)]');
            writer.open(`pub enum ${item.name} {`);
            const called = new Members('rust');
            for (const option of body.options) {
                const name = called.takeCased(variant(option), 'pascal', 'type');
                writer.line(
                    option.kind === 'null' ? `${name},` : `${name}(${typed(option, item)}),`,
                );
            }
            writer.close('}');
            break;
        }
        case 'words':
            derive(writer, DERIVE_WORDS);
            writer.open(`pub enum ${item.name} {`);
            for (const word of body.words) {
                writer.line(`#[serde(rename = ${quoted(word.value)})]`);
                writer.line(`${word.name},`);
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

/** Writes the struct `item` of `held`, and answers whether a field is read with `_some`. */
function fields(writer: Writer, item: Item, held: Fields): boolean {
    const name = item.name;
    derive(writer, DERIVE);
    if (held.rest.kind === 'closed') {
        writer.line('#[serde(deny_unknown_fields)]');
    }
    if (held.fields.length === 0 && held.rest.kind !== 'typed') {
        writer.line(`pub struct ${name} {}`);
        return false;
    }
    let some = false;
    writer.open(`pub struct ${name} {`);
    for (const field of held.fields) {
        if (field.doc !== undefined) {
            writer.doc(prose(field.doc));
        }
        // A raw identifier is the word after its `r#`.
        if (field.json !== field.name && `r#${field.json}` !== field.name) {
            writer.line(`#[serde(rename = ${quoted(field.json)})]`);
        }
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
    }
    if (held.rest.kind === 'typed') {
        writer.line('#[serde(flatten)]');
        writer.line(`pub ${held.rest.name}: ${map(typed(held.rest.type, undefined))},`);
    }
    writer.close('}');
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
            return 'i64';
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
        // Words hold no other type.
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
const RUST_FENCE = [
    'rust',
    'should_panic',
    'no_run',
    'ignore',
    'test_harness',
    'compile_fail',
    'standalone_crate',
];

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
    const written: string[] = [];
    let fence: [string, number] | undefined;
    let indented = false;
    let waiting = 0;
    let afterBlank = true;
    for (const line of doc.replaceAll('\r\n', '\n').replaceAll('\r', '\n').split('\n')) {
        if (fence !== undefined) {
            if (closing(line, fence[0], fence[1])) {
                fence = undefined;
            }
            written.push(line);
            afterBlank = false;
            continue;
        }
        const blank = WHITE.test(line);
        if (indented) {
            if (blank) {
                waiting += 1;
                continue;
            }
            const code = unindented(line);
            if (code !== undefined) {
                written.push(...blanks(waiting), code);
                waiting = 0;
                continue;
            }
            // The line that ends the block is no line of code, wherever it stands.
            written.push('```', ...blanks(waiting));
            waiting = 0;
            indented = false;
        }
        const code = afterBlank && !blank ? unindented(line) : undefined;
        if (code !== undefined) {
            written.push('```text', code);
            indented = true;
            continue;
        }
        const opened = opening(line);
        if (opened === undefined) {
            written.push(line);
        } else {
            const [mark, length, info] = opened;
            fence = [mark, length];
            const label = `${line.slice(0, line.length - info.length)}text`;
            written.push(readAsRust(info) ? label : line);
        }
        afterBlank = blank;
    }
    if (indented) {
        written.push('```', ...blanks(waiting));
    }
    return written.join('\n');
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
        RUST_FENCE.includes(word) || word.startsWith('edition') || word.startsWith('ignore-');
    const words = info.split(PARTED).filter((word) => word !== '');
    return words.some(rustdoc) || words.length === 0;
}

/** `count` empty lines. */
function blanks(count: number): string[] {
    return Array.from({ length: count }, () => '');
}
