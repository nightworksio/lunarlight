// What the tests of a TOML file's edits share: a value put at a path, and what an edit is refused
// for, each held to what the Rust crate's `Toml` answers.
import { expect } from 'vitest';

import { Toml, TomlError, type Value as TomlValue } from '../src/index.ts';

/** `text` with `value` put at `path`, which reads back as `value`; set there, the same or refused. */
export function put(text: string, path: readonly string[], value: TomlValue): string {
    const file = Toml.read(text);
    file.put(path, value);
    expect(file.get(path)?.equals(value)).toBe(true);
    const set = Toml.read(text);
    try {
        set.set(path, value);
        expect(set.text).toBe(file.text);
    } catch (error) {
        expect(error instanceof TomlError && error.kind).toBe('no_path');
    }
    return file.text;
}

/** What `edit` of `text` is refused for: its kind, its byte and its path, the file as it was. */
export function refusal(
    text: string,
    edit: (file: Toml) => void,
): [string, number | undefined, readonly string[]] {
    const file = Toml.read(text);
    try {
        edit(file);
    } catch (error) {
        expect(file.text).toBe(text);
        if (error instanceof TomlError) {
            return [error.kind, error.at, error.path ?? []];
        }
        throw error;
    }
    throw new Error('the edit was made');
}

/** What `run` throws, as the `TomlError` it is. */
export function thrown(run: () => unknown): TomlError {
    try {
        run();
    } catch (error) {
        if (error instanceof TomlError) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was thrown');
}
