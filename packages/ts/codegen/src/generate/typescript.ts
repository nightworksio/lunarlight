// The types of a plan in TypeScript, as the Rust crate writes them: a file for each type, which
// imports the others it names as types only, and `index.ts`, which exports every one. A field keeps
// the JSON's name, in quotes where it is no identifier. An alias that reaches itself through
// aliases and unions alone, with no array, tuple, map or interface between, is one TypeScript
// refuses to read (TS2456), so it is written as `unknown`, as PHP writes `mixed` where it cannot
// say one.

import { append, byBytes } from '@nightworksio/lunarlight-shared';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { property } from '../property.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import { put } from './layout.ts';
import {
    type Body,
    type Fields,
    type Item,
    type Member,
    type Plan,
    type Planned,
    refers,
} from './plan.ts';
import { type Given, given } from './preset.ts';
import { REDACTED, secretly } from './secret.ts';
import {
    atom,
    either,
    flat,
    IGNORE,
    number,
    type Stated,
    statement,
    type Type,
    union,
} from './typescript-layout.ts';

/** The files of `plan`: one for each type, and `index.ts`. */
export function typescriptFiles(plan: Plan): File[] {
    const files: File[] = plan.items.map((item) => ({
        path: `${item.stem}.ts`,
        text: written(item),
    }));
    if (plan.items.some(brands)) {
        files.push({ path: `${UNRECOGNISED_STEM}.ts`, text: brand() });
    }
    if (plan.secret) {
        files.push({ path: `${SECRET_STEM}.ts`, text: secret() });
    }
    files.push({ path: 'index.ts', text: index(plan) });
    return files;
}

/** The type of a string a type was not generated with, and the stem of its file. */
const UNRECOGNISED = '_Unrecognised';
const UNRECOGNISED_STEM = '_unrecognised';

/**
 * Whether `item` names `_Unrecognised`: a value a union was not generated with that is a secret whole,
 * and has no tag to be told by, names none.
 */
function brands({ body, open, secret }: Item): boolean {
    return body.kind === 'unrecognised'
        ? body.tag !== undefined || secret !== true
        : body.kind === 'words' && open === true;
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

/** The class of a value nothing prints, what shows one, and the stem of their file. */
const SECRET = '_Secret';
const EXPOSED = '_exposed';
const SECRET_STEM = '_secret';

/**
 * The file of `_Secret`. An interface is gone when its code runs, and a string prints itself, so what
 * nothing prints is an object of a class: its value is private, which no inspection reads, and it is
 * read as a string or as JSON as what stands for it.
 */
const SECRET_LINES = [
    `export class ${SECRET}<T> {`,
    '  readonly #value: T;',
    '',
    '  constructor(value: T) {',
    '    this.#value = value;',
    '  }',
    '',
    '  /** The value itself, for what it is for and never for a log. */',
    '  expose(): T {',
    '    return this.#value;',
    '  }',
    '',
    '  toString(): string {',
    `    return "${REDACTED}";`,
    '  }',
    '',
    '  toJSON(): string {',
    `    return "${REDACTED}";`,
    '  }',
    '}',
    '',
    '/** `value` as its JSON is sent: each secret in it as what it is. It is never for a log. */',
    `export function ${EXPOSED}(value: unknown): unknown {`,
    `  if (value instanceof ${SECRET}) {`,
    `    return ${EXPOSED}(value.expose());`,
    '  }',
    '  if (Array.isArray(value)) {',
    `    return value.map((item) => ${EXPOSED}(item));`,
    '  }',
    '  if (typeof value !== "object" || value === null) {',
    '    return value;',
    '  }',
    '  return Object.fromEntries(',
    `    Object.entries(value).map(([name, held]) => [name, ${EXPOSED}(held)]),`,
    '  );',
    '}',
];

function secret(): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    writer.blank();
    writer.doc(
        `A value nothing prints: a log, a string it is written into and JSON have \`${REDACTED}\` in its\n` +
            'place. What reads the JSON of a type makes one of each value the type says is one.',
    );
    return writer.line(SECRET_LINES.join('\n')).text;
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
    if (plan.secret) {
        writer.line(`export { ${EXPOSED}, ${SECRET} } from "./${SECRET_STEM}.js";`);
    }
    for (const item of items) {
        writer.line(`export type { ${item.name} } from ${moduleOf(item)};`);
    }
    return writer.text;
}

/**
 * Writes the type `name` of an option that is not known, which has the member `tag` where its union
 * has one, and is a secret whole where it is `secret`.
 */
function unrecognisedOf(
    writer: Writer,
    name: string,
    tag: string | undefined,
    secret: boolean,
): void {
    const any = secret ? secretOf(atom('unknown')) : atom('unknown');
    if (tag === undefined && secret) {
        // No comparison narrows what is a secret whole, so the string is one as it is.
        const value = union([atom('string'), { kind: 'map', value: atom('unknown') }]);
        alias(writer, name, [secretOf(value)]);
    } else if (tag === undefined) {
        const held = `${UNRECOGNISED} | { [key: string]: unknown }`;
        put(writer, either(`export type ${name} =`, held));
    } else {
        writer.open(`export interface ${name} {`);
        member(writer, tag, '', atom(UNRECOGNISED));
        // The tag is one of the members, so the type of any is its type too.
        const every = secret ? union([any, atom(UNRECOGNISED)]) : any;
        put(writer, statement('[key: string]:', every, 1, 'index'));
        writer.close('}');
    }
}

function written(item: Item): string {
    const writer = new Writer('typescript');
    writer.comment(HEADER);
    writer.blank();
    const circular = namesItself(item);
    const { body } = item;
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
    const unrecognised = body.kind === 'unrecognised' && item.secret === true;
    const secret = !circular && (secretly(body) || unrecognised);
    if (secret) {
        writer.line(`import type { ${SECRET} } from "./${SECRET_STEM}.js";`);
    }
    for (const other of imported) {
        writer.line(`import type { ${other.name} } from ${moduleOf(other)};`);
    }
    if (imported.length > 0 || brands(item) || secret) {
        writer.blank();
    }
    if (item.doc !== undefined) {
        writer.doc(item.doc);
    }
    const name = item.name;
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
                ].map((one) => atom(one.name)),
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
                ...body.words.map((word) => atom(quoted(word.value))),
                ...(item.open === true ? [atom(UNRECOGNISED)] : []),
            ]);
            break;
        case 'alias':
            alias(writer, name, [typed(body.type)]);
            break;
        case 'unrecognised':
            unrecognisedOf(writer, name, body.tag, unrecognised);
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
            append(next, bareNames(at));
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
function alias(writer: Writer, name: string, options: readonly Type[]): void {
    put(writer, statement(`export type ${name} =`, union(options), 0, 'alias'));
}

/**
 * Writes the member `name` of an interface, of `type`, with `mark` after
 * its name.
 */
function member(writer: Writer, name: string, mark: string, type: Type): void {
    const lead = `${key(name)}${mark}:`;
    // A name written in brackets is one of the few `property` writes so.
    const stated: Stated = lead.startsWith('[') ? 'computed' : 'member';
    const written = statement(lead, type, 1, stated);
    // Prettier takes the quotes off a name it reads as an identifier, and
    // it reads one in letters beyond ASCII, which are quoted here whatever
    // they are. So such a name is one Prettier is told to leave.
    const left = BEYOND_ASCII.test(name) && written[0] !== IGNORE;
    put(writer, left ? [IGNORE, ...written] : written);
}

/** A character beyond ASCII. */
const BEYOND_ASCII = /\P{ASCII}/u;

function interfaceOf(
    writer: Writer,
    name: string,
    tag: readonly [string, string] | undefined,
    fields: Fields,
): void {
    // A schema's object of a typed rest alone is a map, and a plan that holds a struct of one
    // writes its index, as the crate does.
    if (tag === undefined && fields.fields.length === 0 && fields.rest.kind !== 'typed') {
        writer.line(`export interface ${name} {}`);
        return;
    }
    writer.open(`export interface ${name} {`);
    if (tag !== undefined) {
        member(writer, tag[0], '', atom(quoted(tag[1])));
    }
    const values: Type[] = [];
    for (const field of fields.fields) {
        const doc = docOf(field);
        if (doc !== undefined) {
            writer.doc(doc);
        }
        const said = typed(field.type);
        member(writer, field.json, field.required ? '' : '?', said);
        values.push(said);
        if (!field.required) {
            values.push(atom('undefined'));
        }
    }
    if (fields.rest.kind === 'typed') {
        // Every member is one of the index's, the fields among them, so the index's type is each of
        // theirs.
        const all = [typed(fields.rest.type)];
        if (tag !== undefined) {
            all.push(atom(quoted(tag[1])));
        }
        // A type is the one it is written as, so each is kept once by what
        // it is written as.
        const index = new Map([...all, ...values].map((one) => [flat(one), one]));
        const said = index.has('unknown') ? atom('unknown') : union([...index.values()]);
        put(writer, statement('[key: string]:', said, 1, 'index'));
    }
    writer.close('}');
}

/** The doc of `field`, with what it is where it is left out, which no interface says. */
function docOf(field: Member): string | undefined {
    const said = given(field);
    if (said === undefined) {
        return field.doc;
    }
    const tag = `@default ${presetOf(said)}`;
    return field.doc === undefined ? tag : `${field.doc}\n\n${tag}`;
}

/** What a field is where it is left out, as TypeScript writes it. */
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
            return quoted(said.word.value);
        case 'list':
            return '[]';
        case 'map':
            return '{}';
    }
}

/** `type` as a secret. */
function secretOf(type: Type): Type {
    return { kind: 'secret', head: SECRET, inner: type };
}

/** `planned` as a TypeScript type. */
function typed(planned: Planned): Type {
    switch (planned.kind) {
        case 'any':
            return atom('unknown');
        case 'null':
            return atom('null');
        case 'boolean':
            return atom('boolean');
        case 'integer':
        case 'number':
            return atom('number');
        case 'string':
            return atom('string');
        case 'constants':
            return union(planned.values.map((value) => atom(constant(value))));
        case 'list':
            return { kind: 'list', item: typed(planned.item) };
        case 'tuple':
            return { kind: 'tuple', elements: planned.items.map((item) => typed(item)) };
        case 'map':
            return { kind: 'map', value: typed(planned.value) };
        case 'nullable':
            return union([typed(planned.inner), atom('null')]);
        case 'secret':
            return secretOf(typed(planned.inner));
        case 'item':
            return atom(planned.item.name);
    }
}

function constant(value: Constant): string {
    switch (value.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return value.value ? 'true' : 'false';
        case 'number':
            return number(value.written);
        case 'string':
            return quoted(value.text);
    }
}

/** A property's name, quoted as Prettier writes one where it is. */
function key(name: string): string {
    return property(name);
}

/** `text` as a TypeScript string literal, in double quotes as Prettier writes one. */
function quoted(text: string): string {
    return literal('typescript', text);
}
