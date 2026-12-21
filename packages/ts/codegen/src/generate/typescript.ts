// The types of a plan in TypeScript, as the Rust crate writes them: a file for each type, which
// imports the others it names as types only, and `index.ts`, which exports every one. A field keeps
// the JSON's name, in quotes where it is no identifier. An alias that reaches itself through
// aliases and unions alone, with no array, tuple, map or interface between, is one TypeScript
// refuses to read (TS2456), so it is written as `unknown`, as PHP writes `mixed` where it cannot
// say one.

import { byBytes } from '@nightworksio/lunarlight-bytes';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import { type Body, type Fields, type Item, type Plan, type Planned, refers } from './plan.ts';

/** The files of `plan`: one for each type, and `index.ts`. */
export function typescriptFiles(plan: Plan): File[] {
    const files: File[] = plan.items.map((item) => ({
        path: `${item.stem}.ts`,
        text: written(item),
    }));
    if (plan.items.some(brands)) {
        files.push({ path: `${UNRECOGNISED_STEM}.ts`, text: brand() });
    }
    files.push({ path: 'index.ts', text: index(plan) });
    return files;
}

/** The type of a string a type was not generated with, and the stem of its file. */
const UNRECOGNISED = '_Unrecognised';
const UNRECOGNISED_STEM = '_unrecognised';

/** Whether `item` names `_Unrecognised`. */
function brands({ body, open }: Item): boolean {
    return body.kind === 'unrecognised' || (body.kind === 'words' && open === true);
}

/**
 * The file of `_Unrecognised`: an enum that is declared and never made, as TypeScript takes one to
 * be a string and no literal. A comparison with a string a type names so leaves it out, which it
 * does not for a `string`, whatever that is marked with, and the whole union is then not narrowed.
 */
function brand(): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    writer.blank();
    writer.doc('A string a type was not generated with, which no string it names is.');
    writer.open(`declare enum ${UNRECOGNISED} {`);
    writer.line(`Value = ${quoted(UNRECOGNISED_STEM)},`);
    writer.close('}');
    writer.blank();
    writer.line(`export type { ${UNRECOGNISED} };`);
    return writer.text;
}

/** The module `item` is written in, as an import names it: by the file it is compiled to. */
function moduleOf(item: Item): string {
    return quoted(`./${item.stem}.js`);
}

/** `index.ts`, of every type of `plan`, which has one at least. */
function index(plan: Plan): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    const items = [...plan.items].sort((one, other) => byBytes(one.stem, other.stem));
    writer.blank();
    if (items.some(brands)) {
        writer.line(`export type { ${UNRECOGNISED} } from "./${UNRECOGNISED_STEM}.js";`);
    }
    for (const item of items) {
        writer.line(`export type { ${item.name} } from ${moduleOf(item)};`);
    }
    return writer.text;
}

function written(item: Item): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    writer.blank();
    const circular = namesItself(item);
    const named: Item[] = [];
    if (!circular) {
        refers(item.body, named);
    }
    const imported = [...new Set(named.filter((other) => other !== item))].sort((one, other) =>
        byBytes(one.stem, other.stem),
    );
    if (brands(item)) {
        writer.line(`import type { ${UNRECOGNISED} } from "./${UNRECOGNISED_STEM}.js";`);
    }
    for (const other of imported) {
        writer.line(`import type { ${other.name} } from ${moduleOf(other)};`);
    }
    if (imported.length > 0 || brands(item)) {
        writer.blank();
    }
    if (item.doc !== undefined) {
        writer.doc(item.doc);
    }
    const name = item.name;
    const body = item.body;
    if (circular) {
        writer.line(`export type ${name} = unknown;`);
        return writer.text;
    }
    switch (body.kind) {
        case 'struct':
            interfaceOf(writer, name, undefined, body.fields);
            break;
        case 'variant':
            interfaceOf(writer, name, [body.tag, body.value], body.fields);
            break;
        case 'tagged':
            alias(
                writer,
                name,
                [
                    ...body.variants.map((choice) => choice.item),
                    ...(body.other === undefined ? [] : [body.other]),
                ].map((one) => one.name),
            );
            break;
        case 'untagged':
            alias(
                writer,
                name,
                body.options.map((option) => typed(option)),
            );
            break;
        case 'words':
            alias(writer, name, [
                ...body.words.map((word) => quoted(word.value)),
                ...(item.open === true ? [UNRECOGNISED] : []),
            ]);
            break;
        case 'alias':
            writer.line(`export type ${name} = ${typed(body.type)};`);
            break;
        case 'unrecognised':
            if (body.tag === undefined) {
                alias(writer, name, [UNRECOGNISED, '{ [key: string]: unknown }']);
            } else {
                writer.open(`export interface ${name} {`);
                writer.line(`${key(body.tag)}: ${UNRECOGNISED};`);
                writer.line('[key: string]: unknown;');
                writer.close('}');
            }
            break;
    }
    return writer.text;
}

/** Whether the alias or untagged union `item` reaches itself through aliases and unions alone. */
function namesItself(item: Item): boolean {
    const seen = new Set<Item>();
    const next = bareNames(item);
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at === item) {
            return true;
        }
        if (!seen.has(at)) {
            seen.add(at);
            next.push(...bareNames(at));
        }
    }
    return false;
}

/** The types an alias or an untagged union `body` is one of: none for any other body. */
function optionsOf(body: Body): readonly Planned[] {
    switch (body.kind) {
        case 'alias':
            return [body.type];
        case 'untagged':
            return body.options;
        default:
            return [];
    }
}

/**
 * The items the alias or untagged union `item` names bare, as an option of a union written in
 * place: none for any other item, which an interface or a union of interfaces holds.
 */
function bareNames(item: Item): Item[] {
    const named: Item[] = [];
    for (const option of optionsOf(item.body)) {
        let planned = option;
        while (planned.kind === 'nullable') {
            planned = planned.inner;
        }
        if (planned.kind === 'item') {
            named.push(planned.item);
        }
    }
    return named;
}

/** Writes `name` as a union of `options`. */
function alias(writer: Writer, name: string, options: readonly string[]): void {
    writer.line(`export type ${name} = ${options.join(' | ')};`);
}

function interfaceOf(
    writer: Writer,
    name: string,
    tag: readonly [string, string] | undefined,
    fields: Fields,
): void {
    // A struct of no field is closed or open: an object of a typed rest alone is a map.
    if (tag === undefined && fields.fields.length === 0) {
        writer.line(`export interface ${name} {}`);
        return;
    }
    writer.open(`export interface ${name} {`);
    if (tag !== undefined) {
        writer.line(`${key(tag[0])}: ${quoted(tag[1])};`);
    }
    const values: string[] = [];
    for (const field of fields.fields) {
        if (field.doc !== undefined) {
            writer.doc(field.doc);
        }
        const said = typed(field.type);
        writer.line(`${key(field.json)}${field.required ? '' : '?'}: ${said};`);
        values.push(said);
        if (!field.required) {
            values.push('undefined');
        }
    }
    if (fields.rest.kind === 'typed') {
        // Every member is one of the index's, the fields among them, so the index's type is each of
        // theirs.
        const all = [typed(fields.rest.type)];
        if (tag !== undefined) {
            all.push(quoted(tag[1]));
        }
        const index = [...new Set([...all, ...values])];
        const said = index.includes('unknown') ? 'unknown' : index.join(' | ');
        writer.line(`[key: string]: ${said};`);
    }
    writer.close('}');
}

/** `planned` as a TypeScript type. */
function typed(planned: Planned): string {
    switch (planned.kind) {
        case 'any':
            return 'unknown';
        case 'null':
            return 'null';
        case 'boolean':
            return 'boolean';
        case 'integer':
        case 'number':
            return 'number';
        case 'string':
            return 'string';
        case 'constants':
            return planned.values.map(constant).join(' | ');
        case 'list': {
            const item = typed(planned.item);
            return item.includes(' | ') ? `(${item})[]` : `${item}[]`;
        }
        case 'tuple':
            return `[${planned.items.map((item) => typed(item)).join(', ')}]`;
        case 'map':
            return `{ [key: string]: ${typed(planned.value)} }`;
        case 'nullable':
            return `${typed(planned.inner)} | null`;
        case 'item':
            return planned.item.name;
    }
}

function constant(value: Constant): string {
    switch (value.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return value.value ? 'true' : 'false';
        case 'number':
            return value.written;
        case 'string':
            return quoted(value.text);
    }
}

/** A property's name: as it is where it is an identifier, and otherwise as a string literal. */
function key(name: string): string {
    return /^[A-Za-z_$][A-Za-z0-9_$]*$/u.test(name) ? name : quoted(name);
}

/** `text` as a TypeScript string literal, in double quotes as Prettier writes one. */
function quoted(text: string): string {
    return literal('typescript', text);
}
