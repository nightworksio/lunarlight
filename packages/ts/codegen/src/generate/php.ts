// The types of a plan in PHP, classes, enums and interfaces with phpstan's types where PHP's own
// say less, as the Rust crate writes them. PHP has no alias of a type and no union of its own, so
// an alias and an untagged union are written where they are named, and one that names itself is
// `mixed` where it is reached again. A property named apart from the JSON carries the JSON's name
// in `#[_Json(…)]`, an attribute `_Json.php` declares, so that a reader or a writer of the JSON
// finds it by reflection.

import { append, byBytes } from '@nightworksio/lunarlight-shared';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import {
    type Body,
    type Fields,
    type Item,
    type Member,
    type Plan,
    type Planned,
    whole,
} from './plan.ts';
import { type Given, given } from './preset.ts';
import { hides, REDACTED, reaches } from './secret.ts';

const UNSET = '_Unset';
const UNSET_CASE = '_Unset::Unset';

/** The attribute that holds a property's name in the JSON. */
const JSON_NAME = '_Json';

/** The attribute that holds what a union tells apart, on the value it was not generated with. */
const KNOWN = '_Known';

/** Where `_Json` may stand: on a promoted parameter, and so on its property. */
const JSON_TARGETS = String.raw`#[\Attribute(\Attribute::TARGET_PARAMETER | \Attribute::TARGET_PROPERTY)]`;

/**
 * What keeps an argument out of a trace, and so out of what an exception prints: of every parameter
 * that holds a secret anywhere, as what is refused for its type is none of a class that hides it.
 */
const SENSITIVE = String.raw`#[\SensitiveParameter]`;

/** What a file names beside its own types. */
interface Wants {
    unset: boolean;
    json: boolean;
}

interface Parameter {
    readonly doc: string | undefined;
    /** Its name in the JSON, where it is named apart from it. */
    readonly json: string | undefined;
    readonly line: string;
    readonly phpstan: string | undefined;
    readonly name: string;
    /** Whether it is a secret, or holds one no class of its own leaves out. */
    readonly hidden: boolean;
    /** Whether it holds a secret anywhere, and so what is handed over for it may. */
    readonly sensitive: boolean;
}

/**
 * The files of `plan` in `namespace`: one for each class, enum and interface, `_Unset.php` where a
 * field may be left out, `_Json.php` where one is named apart from the JSON, and `_Known.php` where
 * a union is open.
 */
export function phpFiles(plan: Plan, namespace: string): File[] {
    const files: File[] = [];
    let unset = false;
    let json = false;
    for (const item of plan.items) {
        const written = itemOf(namespace, item);
        if (written !== undefined) {
            unset ||= written[1].unset;
            json ||= written[1].json;
            files.push({ path: `${item.stem}.php`, text: written[0] });
        }
    }
    if (json) {
        const writer = head(namespace);
        writer.doc('The name a property has in the JSON, where it is named apart from it.');
        writer.line(JSON_TARGETS);
        writer.line(`final readonly class ${JSON_NAME}`);
        writer.open('{');
        writer.open('public function __construct(');
        writer.line('public string $name,');
        writer.dedent();
        writer.open(') {');
        writer.close('}');
        writer.close('}');
        files.push({ path: `${JSON_NAME}.php`, text: writer.text });
    }
    if (plan.items.some((item) => item.body.kind === 'unrecognised')) {
        const writer = head(namespace);
        writer.doc(
            'What a union tells its values apart by, which this one has none of: `$tag`, or a key of its own.',
        );
        writer.line(JSON_TARGETS);
        writer.line(`final readonly class ${KNOWN}`);
        writer.open('{');
        writer.doc('@param list<string> $values');
        writer.open('public function __construct(');
        writer.line('public array $values,');
        writer.line('public ?string $tag = null,');
        writer.dedent();
        writer.open(') {');
        writer.close('}');
        writer.close('}');
        files.push({ path: `${KNOWN}.php`, text: writer.text });
    }
    if (unset) {
        const writer = head(namespace);
        writer.doc('The value of a field that is left out, which no JSON value is.');
        writer.line('enum _Unset');
        writer.open('{');
        writer.line('case Unset;');
        writer.close('}');
        files.push({ path: '_Unset.php', text: writer.text });
    }
    return files;
}

/** A file's opening, up to its `namespace` and a line after it. */
export function head(namespace: string): Writer {
    const writer = new Writer('php');
    writer.line('<?php');
    writer.blank();
    writer.comment(HEADER);
    writer.blank();
    writer.line('declare(strict_types=1);');
    writer.blank();
    writer.line(`namespace ${namespace};`);
    writer.blank();
    return writer;
}

function itemOf(namespace: string, item: Item): [string, Wants] | undefined {
    const body = item.body;
    if (body.kind === 'untagged' || body.kind === 'alias') {
        return undefined;
    }
    const writer = head(namespace);
    if (item.doc !== undefined) {
        writer.doc(item.doc);
    }
    let wants: Wants = { unset: false, json: false };
    switch (body.kind) {
        case 'struct':
            writer.line(`final readonly class ${item.name}`);
            wants = classOf(writer, item, undefined, body.fields);
            break;
        case 'variant':
            writer.line(`final readonly class ${item.name} implements ${body.union.name}`);
            wants = classOf(writer, item, [body.member, body.value, body.tag], body.fields);
            break;
        case 'tagged':
            writer.line(`interface ${item.name}`);
            writer.open('{');
            writer.close('}');
            break;
        case 'words':
            writer.line(`enum ${item.name}: string`);
            writer.open('{');
            for (const word of body.words) {
                writer.line(`case ${word.name} = ${quoted(word.value)};`);
            }
            writer.close('}');
            break;
        case 'unrecognised':
            unrecognised(writer, item, body);
            break;
    }
    return [writer.text, wants];
}

/**
 * Writes the class `name` of a value a union was not generated with: its members, and where the
 * union has no tag a string too.
 */
function unrecognised(
    writer: Writer,
    { name, secret }: Item,
    { union, tag, known }: Extract<Body, { kind: 'unrecognised' }>,
): void {
    const [head, kind, said, meta] =
        tag === undefined
            ? ['', 'array|string', 'array<string, mixed>|string', '']
            : [` implements ${union.name}`, 'array', 'array<string, mixed>', `, ${quoted(tag)}`];
    writer.line(`final readonly class ${name}${head}`);
    writer.open('{');
    writer.doc(`@param ${said} $value`);
    writer.open('public function __construct(');
    if (secret === true) {
        writer.line(SENSITIVE);
    }
    writer.line(`#[${KNOWN}([${known.map((value) => quoted(value)).join(', ')}]${meta})]`);
    writer.line(`public ${kind} $value,`);
    writer.dedent();
    writer.open(') {');
    writer.close('}');
    if (secret === true) {
        printed(writer, [['value', true]]);
    }
    writer.close('}');
}

function classOf(
    writer: Writer,
    { secret }: Item,
    tag: readonly [string, string, string] | undefined,
    fields: Fields,
): Wants {
    // A parameter with a default before one without is deprecated, so the fields that must be there
    // come first.
    const parameters: Parameter[] = fields.fields
        .filter((field) => field.required)
        .map((field) => parameter(field, secret));
    if (tag !== undefined) {
        const [member, value, json] = tag;
        const said = quoted(value);
        parameters.push({
            doc: undefined,
            json: json === member ? undefined : json,
            line: `public string $${member} = ${said},`,
            phpstan: said,
            name: member,
            hidden: secret === true,
            sensitive: secret === true,
        });
    }
    const optional = fields.fields.filter((field) => !field.required);
    append(
        parameters,
        optional.map((field) => parameter(field, secret)),
    );
    if (fields.rest.kind === 'typed') {
        parameters.push({
            doc: undefined,
            json: undefined,
            line: `public array $${fields.rest.name} = [],`,
            phpstan: `array<string, ${union(phpstan(fields.rest.type, []))}>`,
            name: fields.rest.name,
            hidden: secret === true || hides(fields.rest.type),
            sensitive: secret === true || reaches(fields.rest.type),
        });
    }
    const unset = optional.some((field) => given(field) === undefined);
    writer.open('{');
    if (parameters.length > 0) {
        constructorOf(writer, parameters);
        if (parameters.some(({ hidden }) => hidden)) {
            printed(
                writer,
                parameters.map(({ name, hidden }) => [name, hidden]),
            );
        }
    }
    writer.close('}');
    return { unset, json: parameters.some(({ json }) => json !== undefined) };
}

/** Writes the constructor that takes `parameters`, each promoted to a property. */
function constructorOf(writer: Writer, parameters: readonly Parameter[]): void {
    const tags = parameters.flatMap((one) =>
        one.phpstan === undefined ? [] : [`@param ${one.phpstan} $${one.name}`],
    );
    if (tags.length > 0) {
        writer.doc(tags.join('\n'));
    }
    writer.open('public function __construct(');
    for (const one of parameters) {
        if (one.doc !== undefined) {
            writer.doc(one.doc);
        }
        if (one.json !== undefined) {
            writer.line(`#[${JSON_NAME}(${quoted(one.json)})]`);
        }
        if (one.sensitive) {
            writer.line(SENSITIVE);
        }
        writer.line(one.line);
    }
    writer.dedent();
    writer.open(') {');
    writer.close('}');
}

/**
 * Writes what `var_dump` and `print_r` show of a class of `properties`, each with whether it is
 * hidden: what stands for it then, and otherwise its value.
 */
function printed(writer: Writer, properties: readonly (readonly [string, boolean])[]): void {
    writer.blank();
    writer.doc('@return array<string, mixed>');
    writer.line('public function __debugInfo(): array');
    writer.open('{');
    writer.open('return [');
    for (const [name, hidden] of properties) {
        const shown = hidden ? `'${REDACTED}'` : `$this->${name}`;
        writer.line(`'${name}' => ${shown},`);
    }
    writer.close('];');
    writer.close('}');
}

/** The parameter of `field`, hidden where its class is written in place in a `secret`. */
function parameter(field: Member, secret: boolean | undefined): Parameter {
    const native = nativeOf(field.type, []);
    const stan = phpstan(field.type, []);
    let fallback = '';
    const said = given(field);
    if (said !== undefined) {
        fallback = ` = ${presetOf(said)}`;
    } else if (!field.required) {
        native.push(UNSET);
        stan.push(UNSET);
        fallback = ` = ${UNSET_CASE}`;
    }
    return {
        doc: field.doc,
        json: field.json === field.name ? undefined : field.json,
        line: `public ${declared(native)} $${field.name}${fallback},`,
        phpstan: same(native, stan) ? undefined : union(stan),
        name: field.name,
        hidden: secret === true || hides(field.type),
        sensitive: secret === true || reaches(field.type),
    };
}

/** What a field is where it is left out, as PHP writes it. */
function presetOf(said: Given): string {
    switch (said.kind) {
        case 'null':
            return 'null';
        case 'boolean':
            return String(said.value);
        case 'integer':
        case 'number':
            return said.written;
        case 'string':
            return quoted(said.text);
        case 'word':
            return `${said.set}::${said.word.name}`;
        case 'list':
        case 'map':
            return '[]';
    }
}

/** The types PHP itself says `planned` is, of a union; `seen` holds the aliases being written. */
function nativeOf(planned: Planned, seen: Item[]): string[] {
    switch (planned.kind) {
        case 'constants':
            return planned.values.map(kindOf);
        case 'list':
        case 'tuple':
        case 'map':
            return ['array'];
        case 'nullable':
            return [...nativeOf(planned.inner, seen), 'null'];
        case 'secret':
            return nativeOf(planned.inner, seen);
        case 'item':
            return resolved(planned.item, seen, nativeOf);
        default:
            return phpstan(planned, seen);
    }
}

/** The types phpstan reads `planned` as, of a union. */
function phpstan(planned: Planned, seen: Item[]): string[] {
    return read(planned, 'float', (item) => resolved(item, seen, phpstan));
}

/**
 * The types phpstan reads `planned` as, of a union: `number` for a number, and for a type written by
 * its name what `named` says of it.
 */
export function read(planned: Planned, number: string, named: (item: Item) => string[]): string[] {
    const one = (part: Planned): string => union(read(part, number, named));
    switch (planned.kind) {
        case 'any':
            return ['mixed'];
        case 'null':
            return ['null'];
        case 'boolean':
            return ['bool'];
        case 'integer':
            return ['int'];
        case 'number':
            return [number];
        case 'string':
            return ['string'];
        case 'constants':
            return planned.values.map(constant);
        case 'list':
            return [`list<${one(planned.item)}>`];
        case 'tuple':
            return [`array{${planned.items.map(one).join(', ')}}`];
        case 'map':
            return [`array<string, ${one(planned.value)}>`];
        case 'nullable':
            return [...read(planned.inner, number, named), 'null'];
        case 'secret':
            return read(planned.inner, number, named);
        case 'item':
            return named(planned.item);
    }
}

/**
 * The types of `item`, each part as `part` writes it: its name, where it is written as a type of its
 * own, and what it is where it is an alias or an untagged union.
 */
function resolved(
    item: Item,
    seen: Item[],
    part: (planned: Planned, seen: Item[]) => string[],
): string[] {
    const body = item.body;
    if (body.kind !== 'alias' && body.kind !== 'untagged') {
        // A backed enum holds its own cases alone, so any other string is beside it.
        return body.kind === 'words' && item.open === true ? [item.name, 'string'] : [item.name];
    }
    const options = body.kind === 'alias' ? [body.type] : body.options;
    if (seen.includes(item)) {
        return ['mixed'];
    }
    seen.push(item);
    const parts = options.flatMap((option) => part(option, seen));
    seen.pop();
    return parts;
}

/** Whether `one` and `other` say the same types, in any order. */
function same(one: readonly string[], other: readonly string[]): boolean {
    return parts(one).sort(byBytes).join('|') === parts(other).sort(byBytes).join('|');
}

/** The parts of a union, each once, `null` last, and `mixed` alone where it is among them. */
function parts(written: readonly string[]): string[] {
    if (written.includes('mixed')) {
        return ['mixed'];
    }
    const kept = [...new Set(written.filter((part) => part !== 'null'))];
    if (written.includes('null')) {
        kept.push('null');
    }
    return kept;
}

export function union(written: readonly string[]): string {
    return parts(written).join('|');
}

/** A union as PHP declares one: a type or `null` as `?type`. */
function declared(written: readonly string[]): string {
    const all = parts(written);
    // `null` is the last part of a union, where it is one, so a second part that is `null` is the
    // last of two.
    return all[1] === 'null' ? `?${String(all[0])}` : all.join('|');
}

function kindOf(value: Constant): string {
    switch (value.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return 'bool';
        case 'number':
            return whole(value.written) ? 'int' : 'float';
        case 'string':
            return 'string';
    }
}

function constant(value: Constant): string {
    switch (value.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return value.value ? 'true' : 'false';
        case 'number':
            return whole(value.written) ? value.written : 'float';
        case 'string':
            return documented(value.text);
    }
}

/** `text` as a PHP string literal, in single quotes where it can be. */
function quoted(text: string): string {
    return literal('php', text, { quote: 'single' });
}

/**
 * `text` as a string literal of a type in a doc comment, which phpstan reads by rules of its own: it
 * has no `\$`, and a `*\/` would end the comment.
 */
export function documented(text: string): string {
    const written = quoted(text);
    const [opening] = written;
    const ended = String.raw`*\x2F`;
    if (opening !== "'") {
        return written.replaceAll(String.raw`\$`, '$').replaceAll('*/', ended);
    }
    if (!text.includes('*/')) {
        return written;
    }
    const escaped = text.replaceAll('\\', String.raw`\\`).replaceAll('"', String.raw`\"`);
    return '"' + escaped.replaceAll('*/', ended) + '"';
}
