// What this package answers for a vector of `vectors/codegen/`, here and inside workerd, whose
// shapes are written at the head of `crates/lunarlight-codegen/tests/vectors.rs`. The kind of a
// case is its first directory, which `cases.ts` hands over as `kind`.

import {
    Limits,
    type Model,
    Schema,
    type Shape,
    type Struct,
    type Type,
} from '@nightworksio/lunarlight-schema';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    CASINGS,
    type Casing,
    Collided,
    Generator,
    identifier,
    inert,
    isReserved,
    type Language,
    LANGUAGES,
    literal,
    type Named,
    names,
    objects,
    Opened,
    PLACES,
    type Place,
    property,
    type Quote,
    reserved,
    Scope,
    span,
    type Style,
    Unnamed,
    unreserved,
    Writer,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'reserved': {
            const { language: spoken, place: where } = fields(rest, ['language', 'place']);
            return { words: reserved(language(spoken), place(where)) };
        }
        case 'unreserved': {
            const {
                language: spoken,
                place: where,
                word,
            } = fields(rest, ['language', 'place', 'word']);
            const [asked, at, said] = [language(spoken), place(where), text(word)];
            return { reserved: isReserved(asked, said, at), name: unreserved(asked, said, at) };
        }
        case 'identifier': {
            const {
                language: spoken,
                place: where,
                casing: joined,
                text: said,
            } = fields(rest, ['language', 'place', 'casing', 'text']);
            const name = identifier(language(spoken), text(said), casing(joined), place(where));
            return { name: name ?? null };
        }
        case 'literal': {
            const {
                language: spoken,
                text: said,
                quote: preferred,
                ascii,
            } = fields(rest, ['language', 'text', 'quote', 'ascii']);
            return { literal: literal(language(spoken), text(said), styled(preferred, ascii)) };
        }
        case 'property': {
            const asked = fields(rest, ['name', 'quote', 'ascii']);
            return {
                property: property(text(asked['name']), styled(asked['quote'], asked['ascii'])),
            };
        }
        case 'doc': {
            const asked = fields(rest, ['language', 'inert', 'span']);
            return documented(
                language(asked['language']),
                optional(asked['inert']),
                optional(asked['span']),
            );
        }
        case 'scope':
            return {
                answers: scoped(
                    fields(rest, [
                        'language',
                        'place',
                        'folded',
                        'keeping',
                        'names',
                        'length',
                        'steps',
                    ]),
                ),
            };
        case 'writer':
            return { text: written(fields(rest, ['language', 'indent', 'steps'])) };
        case 'generate':
            return told(
                fields(rest, [
                    'language',
                    'documents',
                    'entry',
                    'root',
                    'namespace',
                    'numbered',
                    'collisions',
                    'open',
                    'shapes',
                    'shapes_with_secrets',
                    'live_markdown',
                    'secret',
                    'defaults',
                    'single_option',
                    'fields_in_place',
                ]),
            );
        case 'objects': {
            const asked = fields(rest, ['language', 'documents', 'entry', 'name', 'secret']);
            const model = modelled(asked);
            const found = objects(model, language(asked['language']), text(asked['name']));
            return { objects: found ?? null };
        }
        case 'names': {
            const asked = fields(rest, ['language', 'documents', 'entry']);
            return { names: [...names(modelled(asked), language(asked['language']))] };
        }
        case 'opened':
            return opened(modelled(fields(rest, ['documents', 'entry', 'secret'])));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The model of the schema the `documents` of `input` hold, read from its `entry` or the first. */
function modelled({ documents, entry, secret }: Fields): Model {
    const given = list(documents).map((pair): readonly [string, string] => {
        const [name, said] = list(pair);
        return [text(name), text(said)];
    });
    const first = optional(entry) ?? given[0]?.[0] ?? '';
    return Schema.readAll(first, given, new Limits(), optional(secret)).model();
}

/**
 * Where each closed set of strings of `model` that is opened is, and each opened union with what it
 * tells its values apart by, as the head of `crates/lunarlight-codegen/tests/vectors.rs` places
 * them.
 */
function opened(model: Model): unknown {
    const asked = Opened.of(model);
    const open: string[][] = [];
    const known: unknown[] = [];
    function shaped(shape: Shape, at: string[]): void {
        const told = asked.known(shape);
        if (told !== undefined) {
            known.push({ at, known: told });
        }
        switch (shape.kind) {
            case 'struct':
                held(shape, at);
                break;
            case 'tagged':
                for (const variant of shape.variants) {
                    held(variant.fields, [...at, 'variant', variant.value]);
                }
                break;
            case 'untagged':
                shape.options.forEach((option, place) => {
                    typed(option, [...at, 'option', String(place)]);
                });
                break;
            case 'alias':
                typed(shape.type, at);
                break;
        }
    }
    function held(struct: Struct, at: string[]): void {
        for (const field of struct.fields) {
            typed(field.type, [...at, 'field', field.name]);
        }
        if (struct.rest.kind === 'typed') {
            typed(struct.rest.type, [...at, 'rest']);
        }
    }
    function typed(type: Type, at: string[]): void {
        switch (type.kind) {
            case 'enum':
                if (asked.holdsAny(type)) {
                    open.push(at);
                }
                break;
            case 'list':
                typed(type.item, [...at, 'item']);
                break;
            case 'tuple':
                type.items.forEach((item, place) => {
                    typed(item, [...at, 'element', String(place)]);
                });
                break;
            case 'map':
                typed(type.value, [...at, 'value']);
                break;
            case 'nullable':
                typed(type.inner, [...at, 'inner']);
                break;
            case 'secret':
                // Where it is in the schema is where what it marks is.
                typed(type.inner, at);
                break;
            case 'inline':
                shaped(type.shape, at);
                break;
            // Nothing else holds a closed set of strings or a union.
        }
    }
    for (const definition of model.definitions()) {
        shaped(definition.shape, ['type', definition.name]);
    }
    typed(model.entry(), ['entry']);
    return { open, known };
}

/** The files of `input`, or the names of it that are written alike where it asks for those. */
function told({ collisions, ...input }: Fields): unknown {
    try {
        return { files: generated(input) };
    } catch (error) {
        if (collisions !== true || !(error instanceof Collided)) {
            throw error;
        }
        const each = error.collisions.map(({ name, within, first, second }) => ({
            name,
            within: within ?? null,
            first: first ?? null,
            second,
        }));
        return { collisions: each };
    }
}

/** The files a generator writes for the schema `input` names. */
function generated(input: Fields): unknown[] {
    const { language: spoken, root, namespace, numbered, open, shapes, defaults } = input;
    const live = input['live_markdown'];
    const model = modelled(input);
    const [named, spaced] = [optional(root), optional(namespace)];
    const generator = new Generator(language(spoken), {
        ...(named === undefined ? {} : { root: named }),
        ...(spaced === undefined ? {} : { namespace: spaced }),
        ...(numbered === undefined ? {} : { numbered: numbered === true }),
        ...(open === undefined ? {} : { open: open === true }),
        ...(shapes === undefined ? {} : { shapes: shapes === true }),
        ...(input['shapes_with_secrets'] === undefined
            ? {}
            : { shapesWithSecrets: input['shapes_with_secrets'] === true }),
        ...(live === undefined ? {} : { liveMarkdown: live === true }),
        ...(defaults === undefined ? {} : { defaults: defaults === true }),
        ...(input['single_option'] === undefined
            ? {}
            : { singleOption: input['single_option'] === true }),
        ...(input['fields_in_place'] === undefined
            ? {}
            : { fieldsInPlace: input['fields_in_place'] === true }),
    });
    return generator.files(model).map((file) => ({ path: file.path, text: file.text }));
}

function language(value: unknown): Language {
    return (LANGUAGES as readonly unknown[]).includes(value)
        ? (value as Language)
        : fail(`no language ${String(value)}`);
}

function place(value: unknown): Place {
    return (PLACES as readonly unknown[]).includes(value)
        ? (value as Place)
        : fail(`no place ${String(value)}`);
}

function casing(value: unknown): Casing {
    return (CASINGS as readonly unknown[]).includes(value)
        ? (value as Casing)
        : fail(`no casing ${String(value)}`);
}

function quote(value: string): Quote {
    return value === 'single' || value === 'double' ? value : fail(`no quote ${value}`);
}

/**
 * The style a case asks for. One that names no quote leaves the package to choose its own, as
 * Rust's runner does.
 */
function styled(preferred: unknown, ascii: unknown): Style {
    const named = optional(preferred);
    return {
        ...(named === undefined ? {} : { quote: quote(named) }),
        ascii: ascii === true,
    };
}

function fail(message: string): never {
    throw new TypeError(message);
}

/**
 * `plain` as `inert` writes it or `code` as `span` does, whichever is asked for, and the doc
 * comment the writer of `spoken` makes of that.
 */
function documented(
    spoken: Language,
    plain: string | undefined,
    code: string | undefined,
): unknown {
    if ((plain === undefined) === (code === undefined)) {
        return fail('a doc is of inert or of span');
    }
    const said = plain === undefined ? span(text(code)) : inert(plain);
    return { text: said, doc: new Writer(spoken).doc(said).text };
}

/** What a scope answers each of the steps of `input`: the name it takes, or why it takes none. */
function scoped(input: Fields): unknown[] {
    const { language: spoken, place: where, folded, keeping, names, length, steps } = input;
    const scope = new Scope(language(spoken), place(where), {
        folded: folded === true,
        ...(keeping === undefined ? {} : { keeping: list(keeping).map(text) }),
        ...(names === undefined ? {} : { names: number(names) }),
        ...(length === undefined ? {} : { length: number(length) }),
    });
    return list(steps).map((step) => {
        const calls = Object.entries(fields(step, ['numbered', 'reported']));
        const [call] = calls;
        if (calls.length !== 1 || call === undefined) {
            throw new TypeError('a step is one call');
        }
        try {
            const named = taken(scope, call[0], call[1]);
            return {
                named: {
                    name: named.name,
                    wanted: named.wanted ?? null,
                    first: named.first ?? null,
                },
            };
        } catch (error) {
            if (!(error instanceof Unnamed)) {
                throw error;
            }
            const none = { name: null, first: null, most: null, held: null };
            return { unnamed: { ...none, ...error.refusal } };
        }
    });
}

/** The name `scope` takes for the call `called` of a step, with what the step hands it. */
function taken(scope: Scope, called: string, handed: unknown): Named {
    if (called === 'numbered') {
        const { name, casing: joined, source } = fields(handed, ['name', 'casing', 'source']);
        return scope.numbered(text(name), casing(joined), text(source));
    }
    const { text: said, casing: how, source } = fields(handed, ['text', 'casing', 'source']);
    return scope.reported(text(said), casing(how), text(source));
}

/** What a writer writes for the steps of `input`. */
function written(input: Fields): string {
    const { language: spoken, indent, steps } = input;
    let writer = new Writer(language(spoken));
    if (indent === 'tab') {
        writer = new Writer(language(spoken), 'tab');
    } else if (indent !== undefined) {
        const { spaces } = fields(indent, ['spaces']);
        writer = new Writer(language(spoken), spaces as number);
    }
    for (const step of list(steps)) {
        const calls = Object.entries(fields(step));
        const [call] = calls;
        if (calls.length !== 1 || call === undefined) {
            throw new TypeError('a step is one call');
        }
        const [name, value] = call;
        const said = value === null ? '' : text(value);
        switch (name) {
            case 'line':
                writer.line(said);
                break;
            case 'open':
                writer.open(said);
                break;
            case 'close':
                writer.close(said);
                break;
            case 'doc':
                writer.doc(said);
                break;
            case 'module_doc':
                writer.moduleDoc(said);
                break;
            case 'comment':
                writer.comment(said);
                break;
            case 'blank':
                writer.blank();
                break;
            case 'indent':
                writer.indent();
                break;
            case 'dedent':
                writer.dedent();
                break;
            default:
                throw new TypeError(`no step ${name}`);
        }
    }
    return writer.text;
}
