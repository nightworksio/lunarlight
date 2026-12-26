// A value at a dotted path, in whichever of the formats a file is in, as the Rust crate's `path`
// reaches one.

import { stepIndex, textOf } from '@nightworksio/lunarlight-bytes';
import { bare, Toml, TomlError, Value as TomlValue } from '@nightworksio/lunarlight-toml';
import { type Node, put, read, Sequence, YamlError, Mapping } from '@nightworksio/lunarlight-yaml';

import { Dotenv } from './dotenv.ts';
import { ConfigError } from './error.ts';
import { Ini } from './ini.ts';
import { gotJson, setJson } from './json.ts';
import { Limits } from './limits.ts';
import { Php } from './php.ts';
import { PhpValue } from './php-value.ts';
import { IniValue } from './qt.ts';
import { gotXml, setXml } from './xml.ts';

/** The format of a file a value is reached in by a path, by the name every language gives it. */
export type Format = 'yaml' | 'ini' | 'dotenv' | 'toml' | 'php' | 'json' | 'xml';

/**
 * The steps of the dotted path `path`: parted at each `.`, where `\.` is a `.` within a step and
 * `\\` a `\`.
 *
 * @throws {ConfigError} `path` for an empty step, an empty path among them, and for a `\` before
 * anything but `.` and `\`
 */
export function dotted(path: string): string[] {
    const steps: string[] = [];
    let step = '';
    // Each character, or a `\` with the one after it, which a `\` at the end has none of.
    for (const [character, escaped] of path.matchAll(/\\(.?)|./gsu)) {
        if (character === '.') {
            steps.push(step);
            step = '';
        } else if (escaped === undefined) {
            step += character;
        } else if (escaped === '.' || escaped === '\\') {
            step += escaped;
        } else {
            throw new ConfigError('path');
        }
    }
    steps.push(step);
    if (steps.includes('')) {
        throw new ConfigError('path');
    }
    return steps;
}

/**
 * The value at `path` of `text`, a file in `format`, as text: a string as it reads; in YAML and
 * TOML an integer in decimal and a boolean as `true` or `false`; in an INI file a byte array that is
 * UTF-8 as its text. Nothing where the file holds no such value, or a null, a float, a sequence or
 * a mapping there, in TOML an array, a table, a date or a time, in an INI file a list, a geometry,
 * no value or a binary stream, in PHP an array or an expression, or in XML an element that holds
 * elements. In YAML each step is a key of a mapping, or the index of
 * an item of a sequence. In an INI file the first step is the section and the rest is the key,
 * joined by `/` as Qt names a group within a group; a path of one step is a key in no section,
 * which Qt writes under `[General]`. In a `.env` file the one step is the key. In TOML each step is
 * a key of a table, or the index of an item of an array or of an array of tables, as {@link Toml}
 * follows one, and TOML's empty key `""` is a step like any other, so that the path of an error
 * about a setting is one `get` reaches it by. In PHP each step is a key of an array, as
 * {@link Php} follows one, and `''` is a key like any other too. In JSON each step is a key of an
 * object, the empty one among them, or the index of an item, and a whole number is read as it is
 * written. In XML the first step is the root element's name and each one after it that of an element
 * within, as the file writes it, or the index of one among those of its name; a last step `@name` is
 * an attribute; and an element says its text, its white space with it.
 *
 * @throws {ConfigError} `path` for a path with an empty step, but in TOML, PHP and JSON, a number of
 * steps the format has no place for, or in XML an attribute with no name, on the way or in no element;
 * whatever the format's reader refuses the file for
 */
export function get(
    format: Format,
    text: string,
    path: readonly string[],
    limits: Limits = new Limits(),
): string | undefined {
    try {
        return got(format, text, path, limits);
    } catch (error) {
        throw about(error, path);
    }
}

/** The value {@link get} answers, with an error that names the path only where its setting names none. */
function got(
    format: Format,
    text: string,
    path: readonly string[],
    limits: Limits,
): string | undefined {
    checked(format, path);
    switch (format) {
        case 'dotenv':
            return Dotenv.read(text, limits).get(only(path))?.text;
        case 'ini':
            return gotIni(text, path, limits);
        case 'toml':
            return gotToml(text, path, limits);
        case 'yaml':
            return gotYaml(text, path, limits);
        case 'php':
            return Php.read(text, limits).get(path)?.said();
        case 'json':
            return gotJson(text, path, limits);
        case 'xml':
            return gotXml(text, path, limits);
    }
}

/** The text of the INI value at `path`: its bytes where it is bytes, else its text, or none. */
function gotIni(text: string, path: readonly string[], limits: Limits): string | undefined {
    const [section, key] = sectionAndKey(path);
    const value = Ini.read(text, limits).get(section, key);
    const bytes = value?.bytes();
    if (bytes !== undefined) {
        return textOf(bytes);
    }
    return value?.kind === 'text' ? value.said() : undefined;
}

/** What `run` answers of a TOML file, a refusal of the toml package as this package's error. */
function ofToml<T>(run: () => T): T {
    try {
        return run();
    } catch (error) {
        throw error instanceof TomlError ? ConfigError.fromToml(error) : error;
    }
}

/**
 * The TOML value at `path` as text, as it is said or its number or flag written; a list and a
 * table, in braces or not, are none.
 */
function gotToml(text: string, path: readonly string[], limits: Limits): string | undefined {
    const value = ofToml(() => Toml.read(text, limits).get(path));
    if (value === undefined) {
        return undefined;
    }
    switch (value.kind) {
        case 'text':
            return value.said();
        case 'integer':
            return String(value.number());
        case 'bool':
            return String(value.flag());
        default:
            return undefined;
    }
}

/**
 * The YAML scalar at `path` as text: a string as it is, an integer or a boolean written; an empty
 * file holds none.
 */
function gotYaml(text: string, path: readonly string[], limits: Limits): string | undefined {
    let root: Node;
    try {
        root = read(text, limits.yamlOptions()).root();
    } catch (error) {
        if (error instanceof YamlError && error.kind === 'empty') {
            return undefined;
        }
        throw error instanceof YamlError ? ConfigError.read('yaml', error, text) : error;
    }
    const value = at(root, path)?.value();
    if (typeof value === 'string') {
        return value;
    }
    return typeof value === 'bigint' || typeof value === 'boolean' ? String(value) : undefined;
}

/**
 * `text`, a file in `format`, with the value at `path` set to `value`, and every other character as
 * it was. In YAML a value keeps its kind: where the value at the path is an integer or a boolean
 * and `value`, read plainly, is one too, it is written as one; anything else is written as text,
 * and the keys on the way a block mapping does not have are added. In TOML a value keeps its kind
 * the same way, `value` read as a bare value of TOML is, and is set as {@link Toml.put} sets it, the
 * keys on the way added. In PHP it is written as text, as {@link Php.put} writes it. In JSON a value
 * keeps its kind as in YAML, and the keys on the way are added in the file's layout. In XML the text
 * of the element, or the value of the attribute, is written over, an attribute the element lacks is
 * added after its last, and the elements on the way after the last one beside them, as that one
 * stands.
 *
 * @throws {ConfigError} as {@link get}, and whatever the format's writer refuses the value for; in
 * JSON and XML `not_scalar` for a value that holds more than one, and in XML `no_path` for a root
 * element of another name or an index no element has, `mismatch` for an element added beside words
 * and `key` for a step that is no name
 */
export function set(
    format: Format,
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits = new Limits(),
): string {
    try {
        return written(format, text, path, value, limits);
    } catch (error) {
        throw about(error, path);
    }
}

/** The refusals that are about the path a change follows, as the yaml and the json package name them. */
const ABOUT_A_PATH: ReadonlySet<string> = new Set([
    'no_path',
    'mismatch',
    'not_scalar',
    'shared',
    'flow',
]);

/**
 * `error`, about the setting at `path` where the path is what it is about: a path the format cannot
 * name, or one an edit cannot follow. A file past its bounds or one that does not read is about no
 * one setting.
 */
function about(error: unknown, path: readonly string[]): unknown {
    if (
        error instanceof ConfigError &&
        // Only an edit's refusals are of these kinds.
        (error.reason === 'path' || ABOUT_A_PATH.has(error.kind))
    ) {
        return error.about(path);
    }
    return error;
}

/** The text {@link set} answers, with an error that names the path only where its setting names none. */
function written(
    format: Format,
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits,
): string {
    checked(format, path);
    if (format === 'dotenv') {
        const file = Dotenv.read(text, limits);
        file.put(only(path), value);
        return file.text;
    }
    if (format === 'ini') {
        const [section, key] = sectionAndKey(path);
        const file = Ini.read(text, limits);
        file.put(section, key, IniValue.text(value));
        return file.text;
    }
    if (format === 'php') {
        const file = Php.read(text, limits);
        file.put(path, PhpValue.text(value));
        return file.text;
    }
    if (format === 'toml') {
        return ofToml(() => {
            const file = Toml.read(text, limits);
            const fresh = bare(value);
            const kept = fresh !== undefined && fresh.kind === file.get(path)?.kind;
            file.put(path, kept ? fresh : TomlValue.text(value));
            return file.text;
        });
    }
    if (format === 'json') {
        return setJson(text, path, value, limits);
    }
    if (format === 'xml') {
        return setXml(text, path, value, limits);
    }
    try {
        return put(text, path, kept(text, path, value, limits), limits.yamlOptions());
    } catch (error) {
        throw error instanceof YamlError ? ConfigError.read('yaml', error, text) : error;
    }
}

/**
 * `value` as the scalar it is written as at `path` of the YAML `text`: an integer or a boolean where
 * the value there is one and `value`, read plainly, is one too, and text otherwise.
 */
function kept(
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits,
): bigint | boolean | string {
    // YAML that does not read is refused as the edit refuses it.
    const old: unknown = at(read(text, limits.yamlOptions()).root(), path)?.value();
    const fresh = plainly(value);
    return typeof old === typeof fresh ? fresh : value;
}

/** `value` read plainly as YAML, where it is an integer or a boolean, and as text otherwise. */
function plainly(value: string): bigint | boolean | string {
    try {
        const held: unknown = read(value).root().value();
        return typeof held === 'bigint' || typeof held === 'boolean' ? held : value;
    } catch {
        return value;
    }
}

/** The value at `path` from `node`: a key of a mapping, or an index of a sequence without a leading zero. */
function at(node: Node, path: readonly string[]): Node | undefined {
    let reached: Node | undefined = node;
    for (const step of path) {
        const value: unknown = reached?.value();
        const index = stepIndex(step);
        if (value instanceof Mapping) {
            reached = value.get(step);
        } else if (value instanceof Sequence && index !== undefined) {
            reached = value.get(index);
        } else {
            return undefined;
        }
    }
    return reached;
}

/** The formats that read the empty key as any other. */
const EMPTY_KEYS: ReadonlySet<Format> = new Set(['toml', 'php', 'json']);

/** Refuses a path with an empty step, but in a format that has an empty key. */
function checked(format: Format, path: readonly string[]): void {
    if (!EMPTY_KEYS.has(format) && path.includes('')) {
        throw new ConfigError('path');
    }
}

function only(path: readonly string[]): string {
    const [key, ...rest] = path;
    if (key === undefined || rest.length > 0) {
        throw new ConfigError('path');
    }
    return key;
}

function sectionAndKey(path: readonly string[]): readonly [string | undefined, string] {
    const [first, ...rest] = path;
    if (first === undefined) {
        throw new ConfigError('path');
    }
    return rest.length === 0 ? [undefined, first] : [first, rest.join('/')];
}
