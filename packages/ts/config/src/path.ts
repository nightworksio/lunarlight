// A value at a dotted path, in whichever of the formats a file is in, as the Rust crate's `path`
// reaches one.

import { type Node, put, read, Sequence, YamlError, Mapping } from '@nightworksio/lunarlight-yaml';

import { Dotenv } from './dotenv.ts';
import { ConfigError } from './error.ts';
import { Ini } from './ini.ts';
import type { Limits } from './limits.ts';

/** The format of a file a value is reached in by a path, by the name every language gives it. */
export type Format = 'yaml' | 'ini' | 'dotenv';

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
    for (let at = 0; at < path.length; at++) {
        const character = path.charAt(at);
        if (character === '.') {
            steps.push(step);
            step = '';
        } else if (character !== '\\') {
            step += character;
        } else if (path[at + 1] === '.' || path[at + 1] === '\\') {
            step += path.charAt(++at);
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
 * The value at `path` of `text`, a file in `format`, as text: a string as it reads; in YAML an
 * integer in decimal and a boolean as `true` or `false`; in an INI file a byte array that is UTF-8
 * as its text. Nothing where the file holds no such value, or a null, a float, a sequence or a
 * mapping there, or in an INI file a list, a geometry, no value or a binary stream. In YAML each
 * step is a key of a mapping, or the index of an item of a sequence. In an INI file the first step
 * is the section and the rest is the key, joined by `/` as Qt names a group within a group; a path
 * of one step is a key in no section, which Qt writes under `[General]`.
 * In a `.env` file the one step is the key.
 *
 * @throws {ConfigError} `path` for a path with an empty step or a number of steps the format has no
 * place for; whatever the format's reader refuses the file for
 */
export function get(
    format: Format,
    text: string,
    path: readonly string[],
    limits: Limits = {},
): string | undefined {
    checked(path);
    if (format === 'dotenv') {
        return Dotenv.read(text, limits).get(only(path))?.text;
    }
    if (format === 'ini') {
        const [section, key] = sectionAndKey(path);
        const value = Ini.read(text, limits).get(section, key);
        if (value?.kind === 'bytes') {
            return utf8(value.bytes());
        }
        return value?.kind === 'text' ? value.said() : undefined;
    }
    let root: Node;
    try {
        root = read(text, limits.yaml).root();
    } catch (error) {
        if (error instanceof YamlError && error.kind === 'empty') {
            return undefined;
        }
        throw error instanceof YamlError ? ConfigError.yaml(error) : error;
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
 * and the keys on the way a block mapping does not have are added.
 *
 * @throws {ConfigError} as {@link get}, and whatever the format's writer refuses the value for
 */
export function set(
    format: Format,
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits = {},
): string {
    checked(path);
    if (format === 'dotenv') {
        const file = Dotenv.read(text, limits);
        file.set(only(path), value);
        return file.text;
    }
    if (format === 'ini') {
        const [section, key] = sectionAndKey(path);
        const file = Ini.read(text, limits);
        file.set(section, key, value);
        return file.text;
    }
    try {
        return put(text, path, kept(text, path, value, limits), limits.yaml);
    } catch (error) {
        throw error instanceof YamlError ? ConfigError.yaml(error) : error;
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
    let old: unknown;
    let fresh: unknown;
    try {
        old = at(read(text, limits.yaml).root(), path)?.value();
        fresh = read(value).root().value();
    } catch {
        return value;
    }
    const same =
        (typeof old === 'bigint' || typeof old === 'boolean') && typeof old === typeof fresh;
    return same ? (fresh as bigint | boolean) : value;
}

/** The value at `path` from `node`: a key of a mapping, or an index of a sequence without a leading zero. */
function at(node: Node, path: readonly string[]): Node | undefined {
    let reached: Node | undefined = node;
    for (const step of path) {
        const value: unknown = reached?.value();
        if (value instanceof Mapping) {
            reached = value.get(step);
        } else if (value instanceof Sequence && /^(?:0|[1-9]\d*)$/u.test(step)) {
            reached = value.get(Number(step));
        } else {
            return undefined;
        }
    }
    return reached;
}

function checked(path: readonly string[]): void {
    if (path.includes('')) {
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

/** The text the UTF-8 `bytes` are, or nothing where they are not UTF-8. */
function utf8(bytes: Uint8Array | undefined): string | undefined {
    try {
        return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
    } catch {
        return undefined;
    }
}
