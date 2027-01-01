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
    namesItself,
    type Plan,
    type Planned,
    whole,
} from './plan.ts';
import { type Given, given } from './preset.ts';
import { holds, REDACTED, reaches as reachesSecret } from './secret.ts';
import {
    type Attributed,
    derive,
    flat,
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

/** What derives the type of a secret, whose `Debug` and `Deserialize` are written out. */
const DERIVE_SECRET = ['::std::clone::Clone', '::std::cmp::PartialEq', '::serde::Serialize'];

const SECRET_DOC =
    'A value nothing prints: a `Debug` has what stands for it, and an error of\n' +
    'reading one says nothing of it. It is written in the JSON as what it is, since\n' +
    'that is what is sent, so the JSON itself is never for a log.';

/** The type of a secret: a line after its doc and its `derive`, and each `impl` of it. */
const SECRET_LINES: readonly string[] = [
    '#[serde(transparent)]',
    'pub struct _Secret<T>(T);',
    '',
    'impl<T> _Secret<T> {',
    '    /// `value`, kept out of what is printed.',
    '    pub const fn new(value: T) -> Self {',
    '        Self(value)',
    '    }',
    '',
    '    /// The value itself, for what it is for and never for a log.',
    '    pub const fn expose(&self) -> &T {',
    '        &self.0',
    '    }',
    '',
    '    /// The value itself, which is then kept no more.',
    '    pub fn into_exposed(self) -> T {',
    '        self.0',
    '    }',
    '}',
    '',
    'impl<T> ::std::fmt::Debug for _Secret<T> {',
    "    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {",
    `        f.write_str("${REDACTED}")`,
    '    }',
    '}',
    '',
    "impl<'de, T> ::serde::Deserialize<'de> for _Secret<T>",
    'where',
    "    T: ::serde::Deserialize<'de>,",
    '{',
    '    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>',
    '    where',
    "        D: ::serde::Deserializer<'de>,",
    '    {',
    "        <T as ::serde::Deserialize<'de>>::deserialize(deserializer)",
    '            .map(Self)',
    '            .map_err(_unsaid)',
    '    }',
    '}',
];

const UNSAID_DOC =
    "The error of reading what holds a secret, in place of serde's own, which has\n" +
    'the value it does not take in it.';

const UNSAID_FUNCTION = [
    'fn _unsaid<E>(_: E) -> E',
    'where',
    '    E: ::serde::de::Error,',
    '{',
    '    E::custom("a value that holds a secret is not of its type")',
    '}',
];

/** How the types of Rust are asked to be written. */
export interface Styled {
    /** One `Option` for a field that may be left out or null, which are then told apart no more. */
    readonly singleOption?: boolean;
    /** The fields of a tagged union's variant in the variant, and not in a struct of its own. */
    readonly fieldsInPlace?: boolean;
}

/** The files of `plan`: a module for each type, and `mod.rs`. */
export function rustFiles(plan: Plan, styled: Styled = {}): File[] {
    const style: Style = {
        single: styled.singleOption === true,
        within: styled.fieldsInPlace === true,
        secret: plan.secret,
    };
    const files: File[] = [];
    let some = false;
    const items = plan.items.filter(
        ({ body }) => body.kind !== 'variant' || !inPlace(body.union, style),
    );
    for (const item of items) {
        const [text, wanted] = written(item, style);
        some ||= wanted;
        files.push({ path: `${item.stem}.rs`, text });
    }
    files.push({ path: 'mod.rs', text: module(items, some, plan.secret) });
    return files;
}

/** How a plan's types are written. */
interface Style {
    /** One `Option` for a field that may be left out or null. */
    readonly single: boolean;
    /** The fields of a variant in the variant. */
    readonly within: boolean;
    /** Whether a type holds a secret, and so a value none of them is may hold one. */
    readonly secret: boolean;
}

/**
 * Whether the tagged union `union` has the fields of each variant in it. An open one is read by what
 * its tag says, which reads each variant as a type of its own.
 */
function inPlace({ open }: Item, { within }: Style): boolean {
    return within && open !== true;
}

/** `mod.rs`, of every type of `written`, which has one at least. */
function module(written: readonly Item[], some: boolean, secret: boolean): string {
    const writer = new Writer('rust');
    writer.comment(HEADER);
    const items = [...written].sort((one, other) => byBytes(one.stem, other.stem));
    writer.blank();
    for (const item of items) {
        writer.line(`mod ${moduleName(item.stem)};`);
    }
    writer.blank();
    // rustfmt puts a `use` where its path's number says, and a `mod` where its name's bytes do.
    for (const item of [...items].sort((one, other) => version(one.stem, other.stem))) {
        writer.line(`pub use self::${moduleName(item.stem)}::${item.name};`);
    }
    if (secret) {
        writer.blank();
        writer.doc(SECRET_DOC);
        put(writer, derive(DERIVE_SECRET));
        for (const line of SECRET_LINES) {
            writer.line(line);
        }
        functionOf(writer, UNSAID_DOC, UNSAID_FUNCTION);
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

function written(item: Item, style: Style): [string, boolean] {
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
            some = fields(writer, item, body.fields, style);
            break;
        case 'tagged':
            some = tagged(writer, item, body, style);
            break;
        case 'untagged':
            untagged(writer, item, body, style);
            break;
        case 'words':
            deriveOpen(writer, item, DERIVE_WORDS, DERIVE_OPEN_WORDS);
            remote(writer, item);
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
            guarded(writer, item);
            break;
        case 'alias':
            if (bares(body.type)) {
                put(writer, derive(DERIVE_OPEN));
                writer.line('#[serde(transparent)]');
                put(writer, TOP.wrapped(item.name, typed(body.type, item)));
                unsaid(
                    writer,
                    item.name,
                    '::serde::Deserialize::deserialize(deserializer).map(Self)',
                );
            } else if (namesItself(item, body.type)) {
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
 * names, each variant holding the struct of its value or its fields, and answers whether a field is
 * read with `_some`.
 */
function tagged(
    writer: Writer,
    item: Item,
    body: Extract<Body, { kind: 'tagged' }>,
    style: Style,
): boolean {
    if (inPlace(item, style)) {
        return variantsOf(writer, item, body, style);
    }
    deriveOpen(writer, item, DERIVE, DERIVE_OPEN);
    if (item.open !== true) {
        remote(writer, item);
    }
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
        guarded(writer, item);
        return false;
    }
    const other = unrecognised(body.variants.map((choice) => choice.name));
    writer.doc(UNRECOGNISED_DOC);
    writer.line('#[serde(untagged)]');
    put(writer, MEMBER.variant(other, unknown(style)));
    writer.close('}');
    const tag = quoted(body.tag);
    reading(writer, item.name, {
        asked: `tag_of::<D::Error>(&value, ${tag})`,
        held: `super::without_tag(value, ${tag})`,
        variants: body.variants.map((choice) => [quoted(choice.value), choice.name]),
        other,
        secret: style.secret,
    });
    return false;
}

/**
 * Writes the enum `item` of the variants of `body`, each with the fields of its value in it. serde
 * takes an enum to refuse members it does not know whole or not at all, so one is refused where no
 * variant may have one.
 */
function variantsOf(
    writer: Writer,
    item: Item,
    body: Extract<Body, { kind: 'tagged' }>,
    { single }: Style,
): boolean {
    put(writer, derive(DERIVE));
    remote(writer, item);
    const held = body.variants.map((choice) => ({ choice, fields: fieldsOf(choice.item) }));
    const closed = held.every(({ fields }) => fields.rest.kind === 'closed');
    put(writer, TOP.attribute(`tag = ${quoted(body.tag)}`, 'item'));
    if (closed) {
        writer.line('#[serde(deny_unknown_fields)]');
    }
    writer.open(`pub enum ${item.name} {`);
    const defaults = new Defaults();
    let some = false;
    for (const { choice, fields } of held) {
        if (choice.item.doc !== undefined) {
            writer.doc(choice.item.doc);
        }
        renamed(writer, choice.value, 'item');
        if (fields.fields.length === 0 && fields.rest.kind !== 'typed') {
            writer.line(`${choice.name} {},`);
            continue;
        }
        writer.open(`${choice.name} {`);
        some =
            membersOf(writer, fields, { owner: item, at: INNER, lead: '', single, defaults }) ||
            some;
        writer.close('},');
    }
    writer.close('}');
    guarded(writer, item);
    defaults.write(writer);
    return some;
}

/** The fields of `item`, which is a struct or a variant of a tagged union. */
function fieldsOf({ body }: Item): Fields {
    return body.kind === 'struct' || body.kind === 'variant'
        ? body.fields
        : { fields: [], rest: { kind: 'open' } };
}

/**
 * Writes the enum `item` of the options of `body`, which serde tries in order: each a variant named
 * for its type, and `null` a variant that holds nothing.
 */
function untagged(
    writer: Writer,
    item: Item,
    body: Extract<Body, { kind: 'untagged' }>,
    style: Style,
): void {
    deriveOpen(writer, item, DERIVE, DERIVE_OPEN);
    const every = item.open === true ? keys(body.options) : undefined;
    if (every === undefined) {
        remote(writer, item);
    }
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
    if (every === undefined) {
        writer.close('}');
        guarded(writer, item);
        return;
    }
    const other = unrecognised(variants);
    writer.doc(UNRECOGNISED_DOC);
    put(writer, MEMBER.variant(other, unknown(style)));
    writer.close('}');
    reading(writer, item.name, {
        asked: 'key_of::<D::Error>(&value)',
        held: 'value',
        variants: every.map((own, at) => [own.map(quoted).join(' | '), String(variants[at])]),
        other,
        secret: style.secret,
    });
}

/** Writes the struct `item` of `held`, and answers whether a field is read with `_some`. */
function fields(writer: Writer, item: Item, held: Fields, { single }: Style): boolean {
    const name = item.name;
    put(writer, derive(DERIVE));
    remote(writer, item);
    if (held.rest.kind === 'closed' && item.open !== true) {
        writer.line('#[serde(deny_unknown_fields)]');
    }
    if (held.fields.length === 0 && held.rest.kind !== 'typed') {
        writer.line(`pub struct ${name} {}`);
        guarded(writer, item);
        return false;
    }
    const defaults = new Defaults();
    writer.open(`pub struct ${name} {`);
    const some = membersOf(writer, held, {
        owner: item,
        at: MEMBER,
        lead: 'pub ',
        single,
        defaults,
    });
    writer.close('}');
    guarded(writer, item);
    defaults.write(writer);
    return some;
}

/** Where a field is written. */
interface Within {
    /** The item that holds it by value. */
    readonly owner: Item;
    readonly at: Layout;
    /** What is before its name. */
    readonly lead: string;
    readonly single: boolean;
    readonly defaults: Defaults;
}

/**
 * The functions of a module that say what a field is where it is left out, which serde takes by
 * name: each by its field's name, with a number where another has it.
 */
class Defaults {
    readonly #written: (readonly [string, Type, string])[] = [];

    /** The name of the function that gives `value`, of `type`, for the field `field`. */
    add(field: string, type: Type, value: string): string {
        const base = `_default_${field.replace('r#', '')}`;
        let name = base;
        for (let number = 2; this.#written.some(([taken]) => taken === name); number++) {
            name = `${base}_${String(number)}`;
        }
        this.#written.push([name, type, value]);
        return name;
    }

    /** Writes each, as rustfmt is to leave it, since a type and a string are as long as they are. */
    write(writer: Writer): void {
        for (const [name, type, value] of this.#written) {
            writer.blank();
            writer.line('#[rustfmt::skip]');
            writer.open(`fn ${name}() -> ${flat(type)} {`);
            writer.line(value);
            writer.close('}');
        }
    }
}

/** Writes each of `held`, and answers whether one is read with `_some`. */
function membersOf(writer: Writer, held: Fields, within: Within): boolean {
    let some = false;
    for (const field of held.fields) {
        some = member(writer, field, within) || some;
    }
    if (held.rest.kind === 'typed') {
        writer.line('#[serde(flatten)]');
        const rest = map(typed(held.rest.type, undefined));
        put(writer, within.at.assigned(`${within.lead}${held.rest.name}:`, rest, ','));
    }
    return some;
}

/**
 * Writes `field` where `within` says, and answers whether it is read with `_some`. One that may be
 * `null` and left out both is an option of an option, which `_some` reads so that a `null` written
 * is told from a member left out, or a `single` option that tells neither. One that is something
 * where it is left out is that, and always written.
 */
function member(writer: Writer, field: Member, within: Within): boolean {
    const { owner: item, at, lead, single, defaults } = within;
    if (field.doc !== undefined) {
        writer.doc(field.doc);
    }
    // A raw identifier is the word after its `r#`.
    if (field.json !== field.name && `r#${field.json}` !== field.name) {
        renamed(writer, field.json, 'field', at);
    }
    let some = false;
    let written: Type;
    const said = given(field);
    if (said !== undefined) {
        written = typed(field.type, item);
        const value = presetOf(field.type, said);
        put(
            writer,
            value === undefined
                ? ['#[serde(default)]']
                : at.attribute(`default = "${defaults.add(field.name, written, value)}"`, 'field'),
        );
    } else if (field.type.kind === 'nullable' && field.required) {
        writer.line(PRESENT);
        written = option(typed(field.type.inner, item));
    } else if (field.type.kind === 'nullable' && single) {
        writer.line(OPTIONAL);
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
    put(writer, at.assigned(`${lead}${field.name}:`, written, ','));
    return some;
}

/**
 * What a field of `planned` is where it is left out, as Rust writes it: in an option for each `null`
 * its type has beside it, and `undefined` where it is that `null`, which is the type's own default.
 */
function presetOf(planned: Planned, said: Given): string | undefined {
    if (planned.kind === 'nullable') {
        const inner = said.kind === 'null' ? undefined : presetOf(planned.inner, said);
        return inner === undefined ? undefined : `::std::option::Option::Some(${inner})`;
    }
    if (planned.kind === 'item' && planned.item.body.kind === 'alias') {
        return presetOf(planned.item.body.type, said);
    }
    switch (said.kind) {
        case 'null':
            return undefined;
        case 'boolean':
            return String(said.value);
        case 'integer':
            return said.written;
        case 'number':
            return whole(said.written) ? `${said.written}.0` : said.written;
        case 'string':
            return `::std::string::String::from(${quoted(said.text)})`;
        case 'word':
            return `super::${said.set}::${said.word.name}`;
        case 'list':
            return '::std::vec::Vec::new()';
        case 'map':
            return '::std::collections::BTreeMap::new()';
    }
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
        case 'secret':
            return secret(typed(planned.inner, owner));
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
        case 'secret':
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
        case 'secret':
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
 * Whether what reads a value of `planned` may say what it does not take, which is a secret or holds
 * one: a list, a tuple or a map that holds one. A `_Secret` says nothing of it, nor does a type that
 * holds one, and an `Option` is read as what it holds.
 */
function bares(planned: Planned): boolean {
    switch (planned.kind) {
        case 'list':
        case 'tuple':
        case 'map':
            return reachesSecret(planned);
        case 'nullable':
            return bares(planned.inner);
        default:
            return false;
    }
}

/**
 * Writes that what is next is read and written by functions of its own, where `item` holds a secret:
 * serde derives those, and {@link guarded} writes how it is read, whose error says nothing of it.
 */
function remote(writer: Writer, item: Item): void {
    if (holds(item)) {
        writer.line('#[serde(remote = "Self")]');
    }
}

/** Writes how `item` is read and written where {@link remote} wrote that it is so. */
function guarded(writer: Writer, item: Item): void {
    if (!holds(item)) {
        return;
    }
    writer.blank();
    writer.line('#[rustfmt::skip]');
    writer.open(`impl ::serde::Serialize for ${item.name} {`);
    writer.line('fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>');
    writer.line('where');
    writer.line('    S: ::serde::Serializer,');
    writer.open('{');
    writer.line('Self::serialize(self, serializer)');
    writer.close('}');
    writer.close('}');
    unsaid(writer, item.name, 'Self::deserialize(deserializer)');
}

/** Writes that the type `name` is `read`, and that an error of that says nothing of the value. */
function unsaid(writer: Writer, name: string, read: string): void {
    writer.blank();
    writer.line('#[rustfmt::skip]');
    writer.open(`impl<'de> ::serde::Deserialize<'de> for ${name} {`);
    writer.line('fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>');
    writer.line('where');
    writer.line("    D: ::serde::Deserializer<'de>,");
    writer.open('{');
    writer.line(`${read}.map_err(super::_unsaid)`);
    writer.close('}');
    writer.close('}');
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
    /** The variant of what none of them is, and whether that may hold a secret. */
    readonly other: string;
    readonly secret: boolean;
}

/**
 * Writes how the enum `name` is read.
 *
 * A pattern and a variant's name are as long as a schema makes them, and rustfmt breaks an arm of
 * the two in more ways than its width says. So the `impl` is marked as one rustfmt leaves as it is
 * written.
 */
function reading(
    writer: Writer,
    name: string,
    { asked, held, variants, other, secret }: Reading,
): void {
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
    const value = secret ? 'super::_Secret::new(value)' : 'value';
    writer.line(`_ => ::std::result::Result::Ok(Self::${other}(${value})),`);
    writer.close('}');
    writer.close('}');
    writer.close('}');
}

/** What is written at no depth: a type, and what is said of it. */
const TOP = new Layout(0);

/** What is written a level deep: a field, a variant, and what is said of either. */
const MEMBER = new Layout(1);

/** What is written two levels deep: a field of a variant. */
const INNER = new Layout(2);

/** The type of any value. */
const VALUE = named('::serde_json::Value');

/** The type of a string. */
const STRING = named('::std::string::String');

/** `type` as a secret. */
function secret(type: Type): Type {
    return generic('super::_Secret', [type]);
}

/** The type of a value an open union was not generated with, which may hold a secret none marks. */
function unknown(style: Style): Type {
    return style.secret ? secret(VALUE) : VALUE;
}

/** Writes that what follows, of `kind`, is `json` in the JSON. */
function renamed(writer: Writer, json: string, kind: Attributed, at = MEMBER): void {
    put(writer, at.attribute(`rename = ${quoted(json)}`, kind));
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
