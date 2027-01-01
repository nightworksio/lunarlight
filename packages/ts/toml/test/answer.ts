// What this package answers for a vector of `vectors/toml/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them.

import {
    type Fields,
    type Places,
    fields,
    list,
    number,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import { bare, Limits, quoted, spelt, Toml, TomlError, Value as TomlValue } from '../src/index.ts';

/** What a refusal names beside its kind: the byte and the line it is at, where it is at one. */
export const places: Places = placesNamed('at', 'line');

/**
 * What this package answers for `input`, by its kind; for a case of `where/`, all of where the
 * refusal is that the case after it asks for, `null` for what there is none of.
 */
export function answer(input: Fields): unknown {
    const kind = text(input['kind']);
    const asked = kind.startsWith('where/') ? kind.slice('where/'.length) : undefined;
    try {
        const found = answered({ ...input, kind: asked ?? kind });
        if (asked !== undefined) {
            throw new TypeError(`${kind} asks for a refusal, and was answered`);
        }
        return found;
    } catch (error) {
        if (asked === undefined || !(error instanceof TomlError)) {
            throw error;
        }
        return {
            error: error.kind,
            at: error.at ?? null,
            line: error.line ?? null,
            column: error.column ?? null,
            path: error.path ?? null,
            // A refusal that carries a fix answers it after where it is.
            ...(error.fix === undefined ? {} : { fix: error.fix.english }),
        };
    }
}

/** The most a JSON number holds exactly in every language; an integer past it is its text. */
const SAFE = BigInt(Number.MAX_SAFE_INTEGER);

/** A TOML value, as a vector writes one. */
function shown(value: TomlValue): unknown {
    const number = value.number() ?? 0n;
    switch (value.kind) {
        case 'text':
            return { text: value.said() };
        case 'integer':
            return { integer: number >= -SAFE && number <= SAFE ? Number(number) : String(number) };
        case 'bool':
            return { bool: value.flag() };
        case 'table':
        case 'inline':
            return {
                [value.kind]: value.entries().map(([key, item]) => ({
                    key,
                    value: shown(item),
                })),
            };
        default:
            return { list: value.items().map(shown) };
    }
}

/** The TOML value a vector writes. */
function typedOf(json: unknown): TomlValue {
    const [kind, held] =
        Object.entries(fields(json, ['text', 'integer', 'bool', 'list', 'table', 'inline']))[0] ??
        [];
    switch (kind) {
        case 'text':
            return TomlValue.text(text(held));
        case 'integer':
            return TomlValue.integer(BigInt(typeof held === 'number' ? held : text(held)));
        case 'bool':
            return TomlValue.bool(held === true);
        case 'list':
            return TomlValue.list(list(held).map(typedOf));
        case 'table':
        case 'inline': {
            const entries = list(held).map((entry) => {
                const { key, value } = fields(entry, ['key', 'value']);
                return [text(key), typedOf(value)] as const;
            });
            return kind === 'table' ? TomlValue.table(entries) : TomlValue.inline(entries);
        }
        default:
            throw new TypeError(`no TOML value ${String(kind)}`);
    }
}

/**
 * The TOML value a vector writes, within as many lists, each its one item, as `lists` counts: so
 * that a value as deep as the bound is written in fewer levels than a JSON reader takes.
 */
function valueOf(typed: unknown, lists: unknown): TomlValue {
    let value = typedOf(typed);
    for (let level = 0; level < (lists === undefined ? 0 : number(lists)); level += 1) {
        value = TomlValue.list([value]);
    }
    return value;
}

/** The kinds of case that read a file and ask it something. */
const ASKED = new Set([
    'read',
    'get',
    'keys',
    'len',
    'span',
    'set',
    'put',
    'push',
    'insert',
    'insert_at',
    'remove',
    'rename',
    'clear',
    'splice',
    'comment',
    'sectioned',
    'spelling',
]);

/**
 * A TOML file read, a value of it got, its keys, its length or its span asked, a value set, put,
 * pushed, inserted, inserted at an index, taken out, renamed, cleared, spliced from another or
 * commented, or the file asked whether it is written as sections; a text written as a string, or a
 * bare word read; or a TOML reader's refusal, or a program's of a setting, which is always
 * answered as one.
 */
function answered(input: Fields): unknown {
    const { kind: how, limits: bounds, ...rest } = input;
    if (how === 'quoted' || how === 'bare' || how === 'spelt') {
        const { text: written } = fields(rest, ['text']);
        if (how === 'quoted') {
            return quoted(text(written));
        }
        if (how === 'spelt') {
            return spelt(text(written)) ?? null;
        }
        const value = bare(text(written));
        return value === undefined ? null : shown(value);
    }
    if (typeof how === 'string' && ASKED.has(how)) {
        const sizes = bounds === undefined ? {} : fields(bounds, ['bytes', 'lines']);
        let limits = new Limits();
        if (sizes['bytes'] !== undefined) {
            limits = limits.bytes(Number(sizes['bytes']));
        }
        if (sizes['lines'] !== undefined) {
            limits = limits.lines(Number(sizes['lines']));
        }
        const {
            text: written,
            path: steps,
            key,
            typed,
            lists,
            index,
            from,
            from_path: fromPath,
            comment,
        } = fields(rest, [
            'text',
            'path',
            'key',
            'typed',
            'lists',
            'index',
            'from',
            'from_path',
            'comment',
        ]);
        const file = Toml.read(text(written), limits);
        const named = () => list(steps).map(text);
        switch (how) {
            case 'read':
                return {
                    settings: file.settings().map(([held, value]) => ({
                        path: held,
                        value: value === undefined ? null : shown(value),
                    })),
                };
            case 'get': {
                const value = file.get(named());
                return value === undefined ? null : shown(value);
            }
            case 'set':
                file.set(named(), valueOf(typed, lists));
                break;
            case 'put':
                file.put(named(), valueOf(typed, lists));
                break;
            case 'push':
                file.push(named(), valueOf(typed, lists));
                break;
            case 'clear':
                file.clear(named());
                break;
            case 'splice':
                file.splice(named(), Toml.read(text(from)), list(fromPath).map(text));
                break;
            case 'comment':
                file.comment(named(), text(comment));
                break;
            case 'sectioned':
                return file.sectioned(named()) ?? null;
            case 'spelling':
                file.spelling();
                return true;
            case 'keys':
                return file.keys(named()) ?? null;
            case 'len':
                return file.len(named()) ?? null;
            case 'span':
                return file.span(named()) ?? null;
            case 'insert':
                file.insert(named(), text(key), valueOf(typed, lists));
                break;
            case 'insert_at':
                file.insertAt(named(), number(index), text(key), valueOf(typed, lists));
                break;
            case 'rename':
                file.rename(named(), text(key));
                break;
            default:
                file.remove(named());
        }
        return file.text;
    }
    if (how === 'setting') {
        const { text: written, path: steps } = fields(rest, ['text', 'path']);
        throw TomlError.setting(text(written), list(steps).map(text));
    }
    if (how !== 'refused') {
        throw new TypeError(`no kind of case ${String(how)}`);
    }
    const { text: written, span, message } = fields(rest, ['text', 'span', 'message']);
    const bytes = span === null || span === undefined ? undefined : fields(span, ['start', 'end']);
    throw TomlError.refused(
        text(written),
        bytes === undefined
            ? undefined
            : { start: number(bytes['start']), end: number(bytes['end']) },
        text(message),
    );
}
