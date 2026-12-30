// What this package answers for a vector of `vectors/schema/`, here and inside workerd, whose
// shapes are written at the head of `crates/lunarlight-schema/tests/vectors.rs`. The kind of a case
// is its first directory, which `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import { assertingFormats } from '../src/formats.ts';
import {
    compare,
    type Constant,
    type Failure,
    Limits,
    type Model,
    Schema,
    SchemaError,
    type Shape,
    type Struct,
    type Type,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'suite':
            return list(fields(rest, ['cases'])['cases']).map((one) => suite(fields(one)));
        case 'read':
            read(fields(rest, ['documents', 'entry', 'limits']));
            return null;
        case 'check': {
            const { value, formats, ...reading } = fields(rest, [
                'documents',
                'entry',
                'limits',
                'value',
                'formats',
            ]);
            const schema = formats === true ? assertingFormats(read(reading)) : read(reading);
            const failure = schema.check(text(value));
            return failure === undefined ? null : failed(failure);
        }
        case 'every': {
            const { value, formats, most, ...reading } = fields(rest, [
                'documents',
                'entry',
                'limits',
                'value',
                'formats',
                'most',
            ]);
            const schema = formats === true ? assertingFormats(read(reading)) : read(reading);
            const every = schema.checkEvery(text(value), number(most));
            return {
                places: every.places.map((unmet) => ({
                    pointer: unmet.pointer,
                    ...failed(unmet.failure),
                })),
                cut: every.cut,
            };
        }
        case 'format': {
            const read = fields(rest, ['format', 'texts']);
            const schema = assertingFormats(
                Schema.read(JSON.stringify({ format: text(read['format']) })),
            );
            return list(read['texts']).map(
                (each) => schema.check(JSON.stringify(text(each))) === undefined,
            );
        }
        case 'model':
            return written(read(fields(rest, ['documents', 'entry', 'limits'])).model());
        case 'compare': {
            const { before, after } = fields(rest, ['before', 'after']);
            const was = read({ documents: before }).model();
            const now = read({ documents: after }).model();
            return compare(was, now).map((change) => ({
                at: change.at,
                what: change.what,
                reader: change.breaksReader,
                writer: change.breaksWriter,
            }));
        }
        default:
            throw new Error(`no kind of case ${String(kind)}`);
    }
}

/** A failure as a vector writes one. */
function failed(failure: Failure): Readonly<Record<string, unknown>> {
    return {
        keyword: failure.keyword,
        document: failure.document,
        at: failure.at,
        span: [...failure.span],
    };
}

/**
 * The places a refusal names beside its kind, each that is not empty: no `document` where it is
 * about the value checked or the document named `""`, no `at` where it is about a document's own
 * value, and no `keyword` where it is about a whole schema.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    if (!(error instanceof SchemaError)) {
        return {};
    }
    const named: [string, string | undefined][] = [
        ['document', error.document],
        ['at', error.at],
        ['keyword', error.keyword],
    ];
    return Object.fromEntries(named.filter(([, place]) => place !== undefined && place !== ''));
}

/** A refusal as a vector writes one within its answer. */
function refused(error: unknown): unknown {
    if (error instanceof SchemaError) {
        const read = error.offset === undefined ? {} : { line: error.line, offset: error.offset };
        const past = error.limit === undefined ? {} : { what: error.what, limit: error.limit };
        const named = Object.entries(past).filter(([, value]) => value !== undefined);
        return { error: error.kind, ...places(error), ...read, ...Object.fromEntries(named) };
    }
    throw error;
}

/** The schema `input` names, read. */
function read(input: Fields): Schema {
    const { documents, entry, limits } = fields(input, ['documents', 'entry', 'limits']);
    const given = list(documents).map((pair): readonly [string, string] => {
        const [name, said] = list(pair);
        return [text(name), text(said)];
    });
    return Schema.readAll(optional(entry) ?? given[0]?.[0] ?? '', given, limitsOf(limits));
}

/** The defaults, with what `given` sets set. */
function limitsOf(given: unknown): Limits {
    let limits = new Limits();
    if (given === undefined) {
        return limits;
    }
    const set = fields(given, [
        'bytes',
        'depth',
        'documents',
        'schemas',
        'pattern',
        'nesting',
        'work',
    ]);
    for (const [key, value] of Object.entries(set)) {
        const bound = number(value);
        switch (key) {
            case 'bytes':
                limits = limits.bytes(bound);
                break;
            case 'depth':
                limits = limits.depth(bound);
                break;
            case 'documents':
                limits = limits.documents(bound);
                break;
            case 'schemas':
                limits = limits.schemas(bound);
                break;
            case 'pattern':
                limits = limits.pattern(bound);
                break;
            case 'nesting':
                limits = limits.nesting(bound);
                break;
            default:
                limits = limits.work(bound);
        }
    }
    return limits;
}

/**
 * One case of a file of the suite, answered: its schema's refusal, or whether each test is valid,
 * checked with formats asserted where the case says so.
 */
function suite(one: Fields): unknown {
    const { schema, external, formats, tests } = fields(one, [
        'description',
        'schema',
        'external',
        'formats',
        'tests',
    ]);
    const documents: (readonly [string, string])[] = [['', text(schema)]];
    for (const pair of list(external)) {
        const [uri, said] = list(pair);
        documents.push([text(uri), text(said)]);
    }
    let checking: Schema;
    try {
        checking = Schema.readAll('', documents);
    } catch (error) {
        return refused(error);
    }
    if (formats === true) {
        checking = assertingFormats(checking);
    }
    return {
        valid: list(tests).map((test) => {
            const { data } = fields(test, ['description', 'data']);
            try {
                return checking.check(text(data)) === undefined;
            } catch (error) {
                return refused(error);
            }
        }),
    };
}

/** A model as a vector writes it. */
function written(model: Model): unknown {
    return {
        definitions: model.definitions().map((definition) => ({
            name: definition.name,
            doc: definition.doc ?? null,
            shape: shapeOf(definition.shape),
        })),
        entry: typeOf(model.entry()),
    };
}

function typeOf(type: Type): unknown {
    switch (type.kind) {
        case 'any':
        case 'null':
        case 'boolean':
            return type.kind;
        case 'integer':
        case 'number':
        case 'string':
            return { [type.kind]: type.format ?? null };
        case 'enum':
            return { enum: type.values.map(constantOf) };
        case 'list':
            return { list: typeOf(type.item) };
        case 'tuple':
            return { tuple: type.items.map(typeOf) };
        case 'map':
            return { map: typeOf(type.value) };
        case 'nullable':
            return { nullable: typeOf(type.inner) };
        case 'named':
            return { named: type.name };
        case 'inline':
            return { inline: shapeOf(type.shape) };
    }
}

function constantOf(value: Constant): unknown {
    switch (value.kind) {
        case 'null':
            return null;
        case 'bool':
            return value.value;
        case 'number':
            return { number: value.written };
        case 'string':
            return value.text;
    }
}

function shapeOf(shape: Shape): unknown {
    switch (shape.kind) {
        case 'struct':
            return { struct: structure(shape) };
        case 'tagged':
            return {
                tagged: {
                    tag: shape.tag,
                    variants: shape.variants.map((variant) => ({
                        value: variant.value,
                        doc: variant.doc ?? null,
                        fields: structure(variant.fields),
                    })),
                },
            };
        case 'untagged':
            return { untagged: shape.options.map(typeOf) };
        case 'alias':
            return { alias: typeOf(shape.type) };
    }
}

function structure(fields: Struct): unknown {
    const { rest } = fields;
    return {
        fields: fields.fields.map((field) => ({
            name: field.name,
            type: typeOf(field.type),
            required: field.required,
            doc: field.doc ?? null,
        })),
        rest: rest.kind === 'typed' ? { typed: typeOf(rest.type) } : rest.kind,
    };
}
