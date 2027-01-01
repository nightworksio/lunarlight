// A PHP file that returns an array, as a framework's settings and its translations are written:
// read, and edited a value at a time with every other character as it was, as the Rust crate's
// `Php` edits one.

import { bytesBefore, placed, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';

import { ConfigError } from './error.ts';
import { Limits } from './limits.ts';
import { linesOf } from './lines.ts';
import { arrayValue, Edit, EditRefusal, nodeValue } from './php-edit.ts';
import { Layout } from './php-layout.ts';
import { itemOf, type PhpArray, readArray } from './php-read.ts';
import { MOST_DEPTH, Refusal } from './php-scan.ts';
import type { PhpValue } from './php-value.ts';

/**
 * A PHP file that returns an array, read, and edited a value at a time.
 *
 * The file is never run. Its array is read as PHP reads it, each element a string that says a
 * text, an array, or any other expression, which is kept as it is written: a call, a constant, a
 * number, `true`, a string PHP works out a part of. Such a value can be stepped past, taken out or
 * written over, and is never read as text.
 *
 * A key is a step of a path as PHP reads it: a string, or an integer in decimal, so that `'7'` and
 * `7` are one key and `'07'` is another. An element written with no key has the one PHP gives it,
 * as PHP 8.3 does. Where a key is written twice, PHP keeps the last, and so does each edit.
 *
 * The edits are those of {@link Toml}'s and mean what they mean there. A change rewrites the
 * characters it is about and keeps the rest: a string's quotes and the escapes of what did not
 * change, `[]` or `array()`, the `=>` of a group of elements aligned in a column, a comma after the
 * last element or none, and the comments above an element, which are taken out with it. A text
 * written over another string keeps its quotes; any other is written in the quotes most of the
 * file's strings are in, single where as many are in each, or in double quotes where it holds a
 * control character but the tab. An array is written as the one it goes into is, on lines of their
 * own where that array's elements are, and on one line otherwise.
 *
 * An edit reads the whole file again, within its limits, so that the place of everything after it
 * is right. Each takes as long as `read` does, however little it changes.
 */
export class Php {
    readonly #limits: Limits;
    readonly #original: string;
    #text: string;
    #root: PhpArray;

    private constructor(text: string, root: PhpArray, limits: Limits) {
        this.#original = text;
        this.#text = text;
        this.#root = root;
        this.#limits = limits;
    }

    /**
     * The PHP file `text`.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for a file past `limits`;
     * `php_no_array` where it returns no array written in it, `too_deep` for arrays, or code
     * within strings, nested more than `PHP_MOST_DEPTH` deep, and `php` where it is not PHP as it
     * is read here: at the byte the reader stops at
     */
    static read(text: string, limits: Limits = new Limits()): Php {
        linesOf(text, limits);
        try {
            return new Php(text, readArray(text), limits);
        } catch (error) {
            // The reader refuses a file with nothing but a `Refusal`.
            const refusal = thrownAs(error, Refusal);
            const place = placed(utf8(text), bytesBefore(text, refusal.at));
            throw refusal.reason === 'too_deep'
                ? ConfigError.bound('too_deep', MOST_DEPTH, place)
                : ConfigError.php(refusal.reason, place);
        }
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /** The file as it was read, before any change. */
    get original(): string {
        return this.#original;
    }

    /** The value at `path`, the array the file returns for the empty path; nothing for none. */
    get(path: readonly string[]): PhpValue | undefined {
        let array = this.#root;
        for (const [index, step] of path.entries()) {
            const found = itemOf(array, step)?.[1];
            if (found === undefined) {
                return undefined;
            }
            if (index === path.length - 1) {
                return nodeValue(found.value);
            }
            if (found.value.kind !== 'array') {
                return undefined;
            }
            array = found.value.array;
        }
        return arrayValue(array);
    }

    /**
     * Sets the value at `path`, which the file has, to `value`. A value the same as the one there
     * changes nothing.
     *
     * @throws {ConfigError} `no_path` where the file has no value at `path`, the empty path among
     * them, at the first byte of the array the path stops in; `mismatch` where it steps into a value
     * that is no array, at that value; `php_expression` for a value that holds an expression;
     * `too_deep` at no place for one whose arrays go past `PHP_MOST_DEPTH` with one for each
     * step of the path; and the bounds of the limits the file was read within over the file it
     * would make
     */
    set(path: readonly string[], value: PhpValue): void {
        this.#edited(path, (edit) => edit.set(path, value));
    }

    /**
     * Sets the value at `path` as {@link Php.set} does, and adds the keys on the way that are
     * missing, each an array of the next.
     *
     * @throws {ConfigError} as {@link Php.set}, but for `no_path`, which only the empty path is
     */
    put(path: readonly string[], value: PhpValue): void {
        this.#edited(path, (edit) => edit.put(path, value));
    }

    /**
     * Adds the key `key` with `value` to the array at `path`, the file's own for the empty path,
     * after its last element.
     *
     * @throws {ConfigError} as {@link Php.set} where the file has no array at `path`, and
     * `key_exists` where that array has `key`, at the element that has it. A value is refused as
     * there, `key` a step of its path
     */
    insert(path: readonly string[], key: string, value: PhpValue): void {
        this.#edited(path, (edit) => edit.insert(path, undefined, key, value));
    }

    /**
     * Adds the key `key` with `value` to the array at `path` as {@link Php.insert} does, at `index`
     * among its elements in the order the file writes them, before the comments above the element
     * at `index`, which stay with it. An element after it written with no key is given the key PHP
     * gave it where PHP would number it otherwise: `['a', 'b']` with `2 => 'x'` added at `0` is
     * `[2 => 'x', 0 => 'a', 1 => 'b']`, so that `1` still reads `'b'`.
     *
     * @throws {ConfigError} as {@link Php.insert}, and `no_path` where `index` is past the last
     */
    insertAt(path: readonly string[], index: number, key: string, value: PhpValue): void {
        this.#edited(path, (edit) => edit.insert(path, index, key, value));
    }

    /**
     * Takes out the element at `path`: the one PHP keeps where the key is written twice, so that the
     * one before it is what the key then reads. One on lines of its own goes with them and the
     * comments above it; one on a line with others, with the comma and the space between them. One
     * written with no key is taken out of a list, which closes up behind it as PHP numbers it; the
     * elements after one written with a key keep the keys PHP gave them, written where PHP would
     * number them otherwise: `[5 => 'a', 'b']` without `5` is `[6 => 'b']`.
     *
     * @throws {ConfigError} as {@link Php.set}
     */
    remove(path: readonly string[]): void {
        this.#edited(path, (edit) => edit.remove(path));
    }

    /**
     * Gives the element at `path` the key `key`, written as its key is, in its quotes, with its `=>`
     * in the column of its group where they are aligned. One written with no key is given one. An
     * element after it written with no key is given the key PHP gave it where PHP would number it
     * otherwise: `['x', 'y']` with `0` renamed `k` is `['k' => 'x', 1 => 'y']`.
     *
     * @throws {ConfigError} as {@link Php.set}, and `key_exists` where the array has `key` already
     */
    rename(path: readonly string[], key: string): void {
        this.#edited(path, (edit) => edit.rename(path, key));
    }

    /** Makes `edit` of the file, and takes the text it makes, read within the file's limits. */
    #edited(path: readonly string[], edit: (edit: Edit) => string | undefined): void {
        let text: string | undefined;
        try {
            text = edit(new Edit(new Layout(this.#text), this.#root, this.#limits.mostBytes()));
        } catch (error) {
            // An edit refuses with nothing but an `EditRefusal`.
            throw this.#refusal(thrownAs(error, EditRefusal));
        }
        if (text === undefined) {
            return;
        }
        let made: Php;
        try {
            made = Php.read(text, this.#limits);
        } catch (error) {
            // A file an edit makes is refused only for its bounds, which name no path.
            throw thrownAs(error, ConfigError).about(path);
        }
        this.#text = made.#text;
        this.#root = made.#root;
    }

    /** The refusal of an edit, at its byte of the file. */
    #refusal(refusal: EditRefusal): ConfigError {
        const path = refusal.path.length === 0 ? undefined : refusal.path;
        // Only a value is refused at no place, an expression or one too deep: what is refused is
        // the value, not the file.
        if (refusal.at === undefined) {
            return refusal.reason === 'too_deep'
                ? ConfigError.bound('too_deep', MOST_DEPTH, undefined, path)
                : ConfigError.php('php_expression', undefined, path);
        }
        const place = placed(utf8(this.#text), bytesBefore(this.#text, refusal.at));
        return new ConfigError(
            refusal.reason as 'no_path' | 'mismatch' | 'key_exists',
            place,
            path,
        );
    }
}
