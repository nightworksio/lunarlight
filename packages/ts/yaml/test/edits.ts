// The edits of a whole text, each made on a `Yaml` read from it, for the tests that hold one edit
// to the text it writes.

import { Options, type Tree, Yaml, YamlError } from '../src/index.ts';

/** `text` with the scalar `path` names set to `value`, as a file read within `options` sets it. */
export function set(
    text: string,
    path: readonly string[],
    value: Tree,
    options: Options = new Options(),
): string {
    const file = Yaml.read(text, options);
    file.set(path, value);
    return file.text;
}

/** `text` with the scalar `path` names put as `value`, as a file read within `options` puts it. */
export function put(
    text: string,
    path: readonly string[],
    value: Tree,
    options: Options = new Options(),
): string {
    const file = Yaml.read(text, options);
    file.put(path, value);
    return file.text;
}

/** `text` with `value` pushed onto the sequence at `path`, as a file read within `options` does. */
export function push(
    text: string,
    path: readonly string[],
    value: Tree,
    options: Options = new Options(),
): string {
    const file = Yaml.read(text, options);
    file.push(path, value);
    return file.text;
}

/** `text` with `value` added at `index` of the sequence at `path`, as a file read within `options` does. */
export function insertAt(
    text: string,
    path: readonly string[],
    index: number,
    value: Tree,
    options: Options = new Options(),
): string {
    const file = Yaml.read(text, options);
    file.insertAt(path, index, value);
    return file.text;
}

/** `text` without the item at `index` of the sequence at `path`, as a file read within `options` does. */
export function removeAt(
    text: string,
    path: readonly string[],
    index: number,
    options: Options = new Options(),
): string {
    const file = Yaml.read(text, options);
    file.removeAt(path, index);
    return file.text;
}

/** Why `edit` is refused, and the byte it is refused at. */
export function refused(edit: () => unknown): [string, number] {
    try {
        edit();
    } catch (error) {
        if (error instanceof YamlError) {
            return [error.kind, error.at];
        }
        throw error;
    }
    throw new Error('the edit was made');
}
