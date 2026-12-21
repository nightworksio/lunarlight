// What this package answers for a vector of `vectors/config/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them.

import { Options as YamlOptions } from '@nightworksio/lunarlight-yaml';

import {
    type Fields,
    fields,
    hexBytes,
    list,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';
import {
    ConfigError,
    dotted,
    Dotenv,
    type Format,
    get,
    Ini,
    IniValue,
    Limits,
    Marker,
    Php,
    PhpValue,
    Regions,
    set,
    Toml,
    TomlValue,
} from '../src/index.ts';

/**
 * What this package answers for `input`, by its kind, a refusal as its kind and the byte and the
 * line it is at, `null` where what was asked is the reason; for a case of `where/`, the refusal the
 * case after it asks for, with its column and the key path of its setting too.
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
        if (!(error instanceof ConfigError)) {
            throw error;
        }
        const place = { error: error.kind, at: error.at ?? null, line: error.line ?? null };
        // A refusal that carries a fix answers it after where it is.
        const fix = error.fix === undefined ? {} : { fix: error.fix };
        // A case of `where/` asks for all of where the refusal is.
        return asked === undefined
            ? { ...place, ...fix }
            : { ...place, column: error.column ?? null, path: error.path ?? null, ...fix };
    }
}

function answered(input: Fields): unknown {
    const { kind, limits: bounds, ...rest } = input;
    const { tags, ...sizes } =
        bounds === undefined ? {} : fields(bounds, ['bytes', 'lines', 'tags']);
    let limits = new Limits().yaml(new YamlOptions({ tags: tags === true }));
    if (sizes['bytes'] !== undefined) {
        limits = limits.bytes(Number(sizes['bytes']));
    }
    if (sizes['lines'] !== undefined) {
        limits = limits.lines(Number(sizes['lines']));
    }
    const [format, how] = text(kind).split('/');
    switch (format) {
        case 'dotenv':
            return dotenv(how, rest, limits);
        case 'ini':
            return ini(how, rest, limits);
        case 'path':
            return path(how, rest, limits);
        case 'region':
            return region(how, rest, limits);
        case 'ours':
            return ours(how, rest);
        case 'toml':
            return toml(how, rest, limits);
        case 'php':
            return php(how, rest, limits);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function dotenv(how: string | undefined, input: Fields, limits: Limits): unknown {
    const { text: written, key, value, to } = fields(input, ['text', 'key', 'value', 'to']);
    const file = Dotenv.read(text(written), limits);
    switch (how) {
        case 'read':
            return {
                settings: file
                    .settings()
                    .map(([name, held]) => ({ key: name, value: held.text, refers: held.refers })),
            };
        case 'set':
            file.set(text(key), text(value));
            break;
        case 'put':
            file.put(text(key), text(value));
            break;
        case 'insert':
            file.insert(text(key), text(value));
            break;
        case 'remove':
            file.remove(text(key));
            break;
        case 'rename':
            file.rename(text(key), text(to));
            break;
        default:
            throw new TypeError(`no kind of .env case ${String(how)}`);
    }
    return file.text;
}

function ini(how: string | undefined, input: Fields, limits: Limits): unknown {
    const {
        text: written,
        section,
        key,
        value,
        typed,
        to,
    } = fields(input, ['text', 'section', 'key', 'value', 'typed', 'to']);
    const file = Ini.read(text(written), limits);
    const named = section === null ? undefined : optional(section);
    const given = (): IniValue =>
        typed === undefined ? IniValue.text(text(value)) : typedOf(typed);
    switch (how) {
        case 'read':
            return {
                sections: file.sections().map((name) => name ?? null),
                settings: file.settings().map(([held, name, said]) => ({
                    section: held ?? null,
                    key: name,
                    value: shown(said),
                })),
            };
        case 'set':
            file.set(named, text(key), given());
            break;
        case 'put':
            file.put(named, text(key), given());
            break;
        case 'insert':
            file.insert(named, text(key), given());
            break;
        case 'remove':
            file.remove(named, text(key));
            break;
        case 'rename':
            file.rename(named, text(key), text(to));
            break;
        default:
            throw new TypeError(`no kind of INI case ${String(how)}`);
    }
    return file.text;
}

/** An INI value, as a vector writes one. */
function shown(value: IniValue): unknown {
    switch (value.kind) {
        case 'text':
        case 'kept':
            return { [value.kind]: value.said() };
        case 'list':
            return { list: value.items().map(shown) };
        case 'bytes':
            return {
                bytes_hex: Array.from(value.bytes() ?? [], (byte) =>
                    byte.toString(16).padStart(2, '0'),
                ).join(''),
            };
        case 'invalid':
            return { invalid: true };
        default:
            return { [value.kind]: value.numbers() };
    }
}

/** The INI value a vector writes. */
function typedOf(json: unknown): IniValue {
    const [[kind, held] = ['', undefined]] = Object.entries(
        fields(json, ['text', 'kept', 'bytes_hex', 'list', 'rect', 'size', 'point', 'invalid']),
    );
    const numbers = Array.isArray(held) ? held.filter((item) => typeof item === 'number') : [];
    const [a = 0, b = 0, c = 0, d = 0] = numbers;
    switch (kind) {
        case 'text':
            return IniValue.text(text(held));
        case 'kept':
            return IniValue.kept(text(held));
        case 'bytes_hex':
            return IniValue.bytes(hexBytes(held));
        case 'list':
            return IniValue.list(list(held).map(typedOf));
        case 'rect':
            return IniValue.rect(a, b, c, d);
        case 'size':
            return IniValue.size(a, b);
        case 'point':
            return IniValue.point(a, b);
        case 'invalid':
            return IniValue.invalid();
        default:
            throw new TypeError(`no INI value ${kind}`);
    }
}

function path(how: string | undefined, input: Fields, limits: Limits): unknown {
    const {
        format,
        text: written,
        path: steps,
        value,
    } = fields(input, ['format', 'text', 'path', 'value']);
    if (how === 'dotted') {
        return dotted(text(steps));
    }
    const chosen = text(format) as Format;
    const named = list(steps).map(text);
    if (how === 'get') {
        return get(chosen, text(written), named, limits) ?? null;
    }
    return set(chosen, text(written), named, text(value), limits);
}

/** The most a JSON number holds exactly in every language; an integer past it is its text. */
const SAFE = BigInt(Number.MAX_SAFE_INTEGER);

/** A TOML value, as a vector writes one. */
function tomlShown(value: TomlValue): unknown {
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
                    value: tomlShown(item),
                })),
            };
        default:
            return { list: value.items().map(tomlShown) };
    }
}

/** The TOML value a vector writes. */
function tomlTyped(json: unknown): TomlValue {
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
            return TomlValue.list(list(held).map(tomlTyped));
        case 'table':
        case 'inline': {
            const entries = list(held).map((entry) => {
                const { key, value } = fields(entry, ['key', 'value']);
                return [text(key), tomlTyped(value)] as const;
            });
            return kind === 'table' ? TomlValue.table(entries) : TomlValue.inline(entries);
        }
        default:
            throw new TypeError(`no TOML value ${String(kind)}`);
    }
}

function region(how: string | undefined, input: Fields, limits: Limits): unknown {
    const fieldsOf = fields(input, ['opens', 'closes', 'note', 'text', 'owner', 'body', 'desired']);
    const { opens, closes, note, text: written, owner, body, desired } = fieldsOf;
    const [inText, named, more] = [
        text(written),
        optional(owner) ?? '',
        optional(body ?? desired) ?? '',
    ];
    const regions = new Regions(text(opens), text(closes), optional(note), limits);
    switch (how) {
        case 'put':
            return regions.put(inText, named, more);
        case 'within':
            return regions.within(inText, named) ?? null;
        case 'without':
            return regions.without(inText, named) ?? null;
        case 'carried':
            return regions.carried(inText, more);
        case 'owners':
            return { owners: regions.owners(inText), holds: regions.holds(inText) };
        default:
            throw new TypeError(`no kind of region case ${String(how)}`);
    }
}

function ours(how: string | undefined, input: Fields): unknown {
    const { prefix, text: written } = fields(input, ['prefix', 'text']);
    const [marked, file] = [text(prefix), text(written)];
    const marker = new Marker(marked);
    if (how === 'mark') {
        return marker.mark(file);
    }
    const { standing, rest } = marker.check(file);
    return standing === 'ours' ? { standing, rest } : { standing };
}

/** The kinds of TOML case that read a file and ask it something. */
const EDITS = new Set([
    'read',
    'get',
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
]);

/**
 * A TOML file read, a value of it got, set, put, pushed, inserted, inserted at an index, taken out,
 * renamed, cleared, spliced from another or commented, or asked whether it is written as sections; or a TOML reader's refusal, or a program's of a setting, which is always answered as
 * one.
 */
function toml(how: string | undefined, input: Fields, limits: Limits): unknown {
    if (how !== undefined && EDITS.has(how)) {
        const {
            text: written,
            path: steps,
            key,
            typed,
            index,
            from,
            from_path: fromPath,
            comment,
        } = fields(input, [
            'text',
            'path',
            'key',
            'typed',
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
                        value: value === undefined ? null : tomlShown(value),
                    })),
                };
            case 'get': {
                const value = file.get(named());
                return value === undefined ? null : tomlShown(value);
            }
            case 'set':
                file.set(named(), tomlTyped(typed));
                break;
            case 'put':
                file.put(named(), tomlTyped(typed));
                break;
            case 'push':
                file.push(named(), tomlTyped(typed));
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
            case 'insert':
                file.insert(named(), text(key), tomlTyped(typed));
                break;
            case 'insert_at':
                file.insertAt(named(), number(index), text(key), tomlTyped(typed));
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
        const { text: written, path: steps } = fields(input, ['text', 'path']);
        throw ConfigError.tomlSetting(text(written), list(steps).map(text));
    }
    if (how !== 'refused') {
        throw new TypeError(`no kind of TOML case ${String(how)}`);
    }
    const { text: written, span, message } = fields(input, ['text', 'span', 'message']);
    const bytes = span === null || span === undefined ? undefined : fields(span, ['start', 'end']);
    throw ConfigError.toml(
        text(written),
        bytes === undefined
            ? undefined
            : { start: number(bytes['start']), end: number(bytes['end']) },
        text(message),
    );
}

function php(how: string | undefined, input: Fields, limits: Limits): unknown {
    const {
        text: written,
        path: steps,
        key,
        typed,
        index,
    } = fields(input, ['text', 'path', 'key', 'typed', 'index']);
    const file = Php.read(text(written), limits);
    const path = list(steps).map(text);
    switch (how) {
        case 'get': {
            const value = file.get(path);
            return value === undefined ? null : phpShown(value);
        }
        case 'set':
            file.set(path, phpTyped(typed));
            break;
        case 'put':
            file.put(path, phpTyped(typed));
            break;
        case 'insert':
            file.insert(path, text(key), phpTyped(typed));
            break;
        case 'insert_at':
            file.insertAt(path, number(index), text(key), phpTyped(typed));
            break;
        case 'remove':
            file.remove(path);
            break;
        case 'rename':
            file.rename(path, text(key));
            break;
        default:
            throw new TypeError(`no kind of PHP case ${String(how)}`);
    }
    return file.text;
}

/** A PHP value, as a vector writes one. */
function phpShown(value: PhpValue): unknown {
    switch (value.kind) {
        case 'text':
            return { text: value.said() };
        case 'array':
            return {
                array: value
                    .entries()
                    .map(([key, held]) => ({ key: key ?? null, value: phpShown(held) })),
            };
        default:
            return { expression: true };
    }
}

/** The PHP value a vector writes. */
function phpTyped(json: unknown): PhpValue {
    const { text: said, array } = fields(json, ['text', 'array', 'expression']);
    if (said !== undefined) {
        return PhpValue.text(text(said));
    }
    if (array === undefined) {
        return PhpValue.expression();
    }
    return PhpValue.array(
        list(array).map((entry) => {
            const { key, value } = fields(entry, ['key', 'value']);
            return [key === null ? undefined : text(key), phpTyped(value)] as const;
        }),
    );
}
