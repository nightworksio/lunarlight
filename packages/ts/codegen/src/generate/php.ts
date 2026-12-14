// The types of a plan in PHP, classes, enums and interfaces with phpstan's types where PHP's own
// say less, as the Rust crate writes them. PHP has no alias of a type and no union of its own, so
// an alias and an untagged union are written where they are named, and one that names itself is
// `mixed` where it is reached again. A property named apart from the JSON carries the JSON's name
// in `#[_Json(…)]`, an attribute `_Json.php` declares, so that a reader or a writer of the JSON
// finds it by reflection.

import { byBytes } from '@nightworksio/lunarlight-bytes';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import { type Fields, type Item, type Member, type Plan, type Planned, whole } from './plan.ts';

const UNSET = '_Unset';
const UNSET_CASE = '_Unset::Unset';

/** The attribute that holds a property's name in the JSON. */
const JSON_NAME = '_Json';

/** Where `_Json` may stand: on a promoted parameter, and so on its property. */
const JSON_TARGETS = '#[\\Attribute(\\Attribute::TARGET_PARAMETER | \\Attribute::TARGET_PROPERTY)]';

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
}

/**
 * The files of `plan` in `namespace`: one for each class, enum and interface, `_Unset.php` where a
 * field may be left out, and `_Json.php` where one is named apart from the JSON.
 */
export function phpFiles(plan: Plan, namespace: string): File[] {
    const files: File[] = [];
    let unset = false;
    let json = false;
    for (const item of plan.items) {
        const written = itemOf(plan, namespace, item);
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

function head(namespace: string): Writer {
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

function itemOf(plan: Plan, namespace: string, item: Item): [string, Wants] | undefined {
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
            wants = classOf(writer, plan, undefined, body.fields);
            break;
        case 'variant':
            writer.line(`final readonly class ${item.name} implements ${plan.name(body.union)}`);
            wants = classOf(writer, plan, [body.member, body.value, body.tag], body.fields);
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
    }
    return [writer.text, wants];
}

function classOf(
    writer: Writer,
    plan: Plan,
    tag: readonly [string, string, string] | undefined,
    fields: Fields,
): Wants {
    // A parameter with a default before one without is deprecated, so the fields that must be there
    // come first.
    const parameters: Parameter[] = fields.fields
        .filter((field) => field.required)
        .map((field) => parameter(plan, field));
    if (tag !== undefined) {
        const [member, value, json] = tag;
        const said = quoted(value);
        parameters.push({
            doc: undefined,
            json: json === member ? undefined : json,
            line: `public string $${member} = ${said},`,
            phpstan: said,
            name: member,
        });
    }
    const optional = fields.fields.filter((field) => !field.required);
    parameters.push(...optional.map((field) => parameter(plan, field)));
    if (fields.rest.kind === 'typed') {
        parameters.push({
            doc: undefined,
            json: undefined,
            line: `public array $${fields.rest.name} = [],`,
            phpstan: `array<string, ${union(phpstan(plan, fields.rest.type, []))}>`,
            name: fields.rest.name,
        });
    }
    const wants: Wants = { unset: optional.length > 0, json: false };
    writer.open('{');
    if (parameters.length > 0) {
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
                wants.json = true;
                writer.line(`#[${JSON_NAME}(${quoted(one.json)})]`);
            }
            writer.line(one.line);
        }
        writer.dedent();
        writer.open(') {');
        writer.close('}');
    }
    writer.close('}');
    return wants;
}

function parameter(plan: Plan, field: Member): Parameter {
    const native = nativeOf(plan, field.type, []);
    const stan = phpstan(plan, field.type, []);
    let fallback = '';
    if (!field.required) {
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
    };
}

/** The types PHP itself says `planned` is, of a union; `seen` holds the aliases being written. */
function nativeOf(plan: Plan, planned: Planned, seen: number[]): string[] {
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
            return ['float'];
        case 'string':
            return ['string'];
        case 'constants':
            return planned.values.map(kindOf);
        case 'list':
        case 'tuple':
        case 'map':
            return ['array'];
        case 'nullable':
            return [...nativeOf(plan, planned.inner, seen), 'null'];
        case 'item':
            return resolved(plan, planned.id, seen, nativeOf);
    }
}

/** The types phpstan reads `planned` as, of a union. */
function phpstan(plan: Plan, planned: Planned, seen: number[]): string[] {
    switch (planned.kind) {
        case 'constants':
            return planned.values.map(constant);
        case 'list':
            return [`list<${union(phpstan(plan, planned.item, seen))}>`];
        case 'tuple': {
            const items = planned.items.map((item) => union(phpstan(plan, item, seen)));
            return [`array{${items.join(', ')}}`];
        }
        case 'map':
            return [`array<string, ${union(phpstan(plan, planned.value, seen))}>`];
        case 'nullable':
            return [...phpstan(plan, planned.inner, seen), 'null'];
        case 'item':
            return resolved(plan, planned.id, seen, phpstan);
        default:
            return nativeOf(plan, planned, seen);
    }
}

/**
 * The types of the item at `id`, each part as `part` writes it: its name, where it is written as a
 * type of its own, and what it is where it is an alias or an untagged union.
 */
function resolved(
    plan: Plan,
    id: number,
    seen: number[],
    part: (plan: Plan, planned: Planned, seen: number[]) => string[],
): string[] {
    const item = plan.items[id];
    if (item === undefined) {
        return ['mixed'];
    }
    const body = item.body;
    if (body.kind !== 'alias' && body.kind !== 'untagged') {
        return [item.name];
    }
    const options = body.kind === 'alias' ? [body.type] : body.options;
    if (seen.includes(id)) {
        return ['mixed'];
    }
    seen.push(id);
    const parts = options.flatMap((option) => part(plan, option, seen));
    seen.pop();
    return parts;
}

/** Whether `one` and `other` say the same types, in any order. */
function same(one: readonly string[], other: readonly string[]): boolean {
    const left = parts(one).sort(byBytes);
    const right = parts(other).sort(byBytes);
    return left.length === right.length && left.every((part, at) => part === right[at]);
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

function union(written: readonly string[]): string {
    return parts(written).join('|');
}

/** A union as PHP declares one: a type or `null` as `?type`. */
function declared(written: readonly string[]): string {
    const all = parts(written);
    const [one, null_] = all;
    return all.length === 2 && null_ === 'null' && one !== undefined ? `?${one}` : all.join('|');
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
            return quoted(value.text);
    }
}

/** `text` as a PHP string literal, in single quotes where it can be. */
function quoted(text: string): string {
    return literal('php', text, { quote: 'single' });
}
