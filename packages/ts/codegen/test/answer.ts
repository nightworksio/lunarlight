// What this package answers for a vector of `vectors/codegen/`, here and inside workerd, whose
// shapes are written at the head of `crates/lunarlight-codegen/tests/vectors.rs`. The kind of a
// case is its first directory, which `cases.ts` hands over as `kind`.

import { Schema } from '@nightworksio/lunarlight-schema';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    CASINGS,
    type Casing,
    cased,
    Collided,
    Generator,
    identifier,
    inert,
    isReserved,
    type Language,
    LANGUAGES,
    literal,
    type Named,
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
    words,
    Writer,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'words': {
            const { text: said } = fields(rest, ['text']);
            return { words: words(text(said)) };
        }
        case 'casing': {
            const { text: said } = fields(rest, ['text']);
            return Object.fromEntries(CASINGS.map((one) => [one, cased(text(said), one)]));
        }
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
                    'live_markdown',
                ]),
            );
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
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
    const { language: spoken, documents, entry, root, namespace, numbered, open, shapes } = input;
    const live = input['live_markdown'];
    const given = list(documents).map((pair): readonly [string, string] => {
        const [name, said] = list(pair);
        return [text(name), text(said)];
    });
    const model = Schema.readAll(optional(entry) ?? given[0]?.[0] ?? '', given).model();
    const [named, spaced] = [optional(root), optional(namespace)];
    const generator = new Generator(language(spoken), {
        ...(named === undefined ? {} : { root: named }),
        ...(spaced === undefined ? {} : { namespace: spaced }),
        ...(numbered === undefined ? {} : { numbered: numbered === true }),
        ...(open === undefined ? {} : { open: open === true }),
        ...(shapes === undefined ? {} : { shapes: shapes === true }),
        ...(live === undefined ? {} : { liveMarkdown: live === true }),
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
