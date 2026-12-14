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
import { type Fields, type Item, type Plan, type Planned, refers } from './plan.ts';

/** The files of `plan`: one for each type, and `index.ts`. */
export function typescriptFiles(plan: Plan): File[] {
    const files: File[] = plan.items.map((item, id) => ({
        path: `${item.stem}.ts`,
        text: written(plan, id, item),
    }));
    files.push({ path: 'index.ts', text: index(plan) });
    return files;
}

function index(plan: Plan): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    const items = [...plan.items].sort((one, other) => byBytes(one.stem, other.stem));
    if (items.length > 0) {
        writer.blank();
    }
    for (const item of items) {
        writer.line(`export type { ${item.name} } from ${quoted(`./${item.stem}.js`)};`);
    }
    return writer.text;
}

function written(plan: Plan, id: number, item: Item): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    writer.blank();
    const circular = namesItself(plan, id);
    const named: number[] = [];
    if (!circular) {
        refers(item.body, named);
    }
    const imported = [...new Set(named.filter((other) => other !== id))].sort((one, other) =>
        byBytes(plan.stem(one), plan.stem(other)),
    );
    for (const other of imported) {
        writer.line(
            `import type { ${plan.name(other)} } from ${quoted(`./${plan.stem(other)}.js`)};`,
        );
    }
    if (imported.length > 0) {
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
            interfaceOf(writer, plan, name, undefined, body.fields);
            break;
        case 'variant':
            interfaceOf(writer, plan, name, [body.tag, body.value], body.fields);
            break;
        case 'tagged':
            alias(
                writer,
                name,
                body.variants.map((choice) => plan.name(choice.item)),
            );
            break;
        case 'untagged':
            alias(
                writer,
                name,
                body.options.map((option) => typed(plan, option)),
            );
            break;
        case 'words':
            alias(
                writer,
                name,
                body.words.map((word) => quoted(word.value)),
            );
            break;
        case 'alias':
            writer.line(`export type ${name} = ${typed(plan, body.type)};`);
            break;
    }
    return writer.text;
}

/** Whether the alias or untagged union at `id` reaches itself through aliases and unions alone. */
function namesItself(plan: Plan, id: number): boolean {
    const seen = new Set<number>();
    const next = bareNames(plan, id);
    for (let at = next.pop(); at !== undefined; at = next.pop()) {
        if (at === id) {
            return true;
        }
        if (!seen.has(at)) {
            seen.add(at);
            next.push(...bareNames(plan, at));
        }
    }
    return false;
}

/**
 * The items the alias or untagged union at `id` names bare, as an option of a union written in
 * place: none for any other item, which an interface or a union of interfaces holds.
 */
function bareNames(plan: Plan, id: number): number[] {
    const body = plan.items[id]?.body;
    const options =
        body?.kind === 'alias' ? [body.type] : body?.kind === 'untagged' ? body.options : [];
    const named: number[] = [];
    for (const option of options) {
        let planned = option;
        while (planned.kind === 'nullable') {
            planned = planned.inner;
        }
        if (planned.kind === 'item') {
            named.push(planned.id);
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
    plan: Plan,
    name: string,
    tag: readonly [string, string] | undefined,
    fields: Fields,
): void {
    const typedRest = fields.rest.kind === 'typed';
    if (tag === undefined && fields.fields.length === 0 && !typedRest) {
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
        const said = typed(plan, field.type);
        writer.line(`${key(field.json)}${field.required ? '' : '?'}: ${said};`);
        values.push(said);
        if (!field.required) {
            values.push('undefined');
        }
    }
    if (fields.rest.kind === 'typed') {
        // Every member is one of the index's, the fields among them, so the index's type is each of
        // theirs.
        const all = [typed(plan, fields.rest.type)];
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
function typed(plan: Plan, planned: Planned): string {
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
            const item = typed(plan, planned.item);
            return item.includes(' | ') ? `(${item})[]` : `${item}[]`;
        }
        case 'tuple':
            return `[${planned.items.map((item) => typed(plan, item)).join(', ')}]`;
        case 'map':
            return `{ [key: string]: ${typed(plan, planned.value)} }`;
        case 'nullable':
            return `${typed(plan, planned.inner)} | null`;
        case 'item':
            return plan.name(planned.id);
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
