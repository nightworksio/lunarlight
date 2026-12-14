// A TOML file, edited a value at a time with every other character as it was, as the Rust crate's
// `Toml` edits one.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { ConfigError, placed } from './error.ts';
import { Limits } from './limits.ts';
import { lineEnd, linesOf, removedFrom } from './lines.ts';
import { type Document, read, Refusal } from './toml-document.ts';
import { dottedKey, type TomlValue } from './toml-value.ts';

/** How many bytes of UTF-8 the first `at` UTF-16 units of `text` are. */
function bytes(text: string, at: number): number {
    return utf8(text.slice(0, at)).length;
}

/** The indentation of the line that starts at `start`: the spaces and tabs it starts with. */
const INDENT = /[ \t]*/uy;

/**
 * A TOML file: its text, and the tables, keys and values in it.
 *
 * A key path names a value as a `ConfigError`'s `path` holds one: each step a key of a table, the
 * empty key `""` among them, or the index of an item of an array or of an array of tables, from
 * `0`. A value set over one the file has is written in its place, and every other character stays:
 * its key, the spaces around its `=`, a comment after it, and every other line. A value that
 * already says what the new one says, however it is written, is left as it is.
 *
 * A key the file does not have is added where a person would write it:
 *
 * - In a table a header opens, or in the file's own table, a line `key = value` after the last line
 *   that sets a key of that table, or straight after its header, or at the start of the file, with
 *   the indentation of the line before it.
 * - In a table dotted keys make, `a.b = 1`, a line of the dotted key from the same table on, after
 *   the last line that sets a key within it.
 * - In an inline table, an entry after its last, `, key = value`, or the only one, `{ key = value }`.
 * - Where tables on the way are missing, or the table is only named on the way to another's header,
 *   a header of its own, `[a.b]`, and the key's line under it, after a blank line: at the end of the
 *   file for one within the file's own table, and otherwise after the last of the run of sections
 *   the table and the tables within it have, so that the header opens a table within the same item
 *   of every array of tables on its way.
 *
 * A line added takes the line end of the file's first line. What it holds is kept where no
 * inspection or serialisation shows it: a setting may be a credential.
 */
export class Toml {
    readonly #limits: Limits;
    #text: string;
    #document: Document;

    private constructor(text: string, document: Document, limits: Limits) {
        this.#text = text;
        this.#document = document;
        this.#limits = limits;
    }

    /**
     * The TOML file `text`.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for a file past `limits`; of the kind
     * `toml` for a file whose structure a TOML reader refuses: a header, a key, a string, an array or
     * an inline table that is not written as TOML writes one, a bare value that is no boolean and
     * starts as no number and no date, a control character in a string or a comment, or arrays and
     * inline tables nested more than `TOML_DEPTH` deep; of the kind `duplicate_key` for a key or a
     * table defined twice, an inline table a key is added to, or a table a header defines that a
     * dotted key writes in. Either is at the byte the reader stops at, about the setting there, as
     * `ConfigError.toml` names one.
     */
    static read(text: string, limits: Limits = new Limits()): Toml {
        linesOf(text, limits);
        try {
            return new Toml(text, read(text), limits);
        } catch (error) {
            throw error instanceof Refusal
                ? ConfigError.tomlRead(text, bytes(text, error.at), error.reason)
                : error;
        }
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /**
     * The value at `path`, where the file holds one this package reads there: text, a boolean, an
     * integer within 64 bits, or an array of them. Nothing for a table, a float, a date or a time, an
     * array that holds one, and a path that names nothing.
     */
    get(path: readonly string[]): TomlValue | undefined {
        const walk = this.#document.walk(path);
        return 'found' in walk ? this.#document.valueOf(this.#text, walk.found) : undefined;
    }

    /**
     * Every value the file sets that is no table and no item of an array, in the order the file sets
     * them: its key path, and its value where it is one {@link Toml.get} reads.
     */
    settings(): [string[], TomlValue | undefined][] {
        return this.#document.settings(this.#text);
    }

    /**
     * Sets the value at `path` to `value`, written in place of the value there or added where the
     * file has none, as {@link Toml} says.
     *
     * A text written over one in single quotes stays in them where it holds no `'` and no control
     * character but the tab; any other text is written in double quotes, with TOML's escapes.
     *
     * @throws {ConfigError} `path` for an empty path; and, at the first byte that names it, for a
     * path that names a table no value writes, or an array of tables, or that steps into a value
     * that is no table, or to an item an array does not have: no item is added to an array. The
     * bounds of the limits it was read within over the file it would make.
     */
    set(path: readonly string[], value: TomlValue): void {
        asked(path);
        const document = this.#document;
        const walk = document.walk(path);
        let at: number;
        if ('missing' in walk) {
            this.#become(this.#added(walk.missing, path.slice(walk.depth), value));
            return;
        }
        if ('found' in walk) {
            const held = document.node(walk.found);
            at = held?.at ?? 0;
            const table = held?.shape === 'tables' || (held?.table?.how ?? 'inline') !== 'inline';
            if (held !== undefined && !table) {
                if (document.valueOf(this.#text, walk.found)?.equals(value) !== true) {
                    const written = value.written(held.shape === 'literal');
                    this.#become(this.#spliced(held.value, written));
                }
                return;
            }
        } else {
            at = document.node(walk.blocked)?.at ?? 0;
        }
        throw new ConfigError('path', placed(utf8(this.#text), bytes(this.#text, at)), path);
    }

    /**
     * Takes out what `path` names: a setting's lines, a member of an array or an inline table with
     * the `,` that parts it from the next, or from the one before where it is the last, or a table's
     * header and section with every line and section of what it holds. Every other character
     * stays, the comments around it among them. Says whether there was anything to take out.
     *
     * @throws {ConfigError} `path` for an empty path
     */
    remove(path: readonly string[]): boolean {
        asked(path);
        const walk = this.#document.walk(path);
        if (!('found' in walk)) {
            return false;
        }
        const ranges = this.#document.removal(walk.found);
        // The last line of a text that ends without a line end takes the line end before it, so
        // that no empty line is left at the end.
        const last = ranges.at(-1);
        if (last !== undefined) {
            last[0] = removedFrom(this.#text, ...last);
        }
        let text = '';
        let kept = 0;
        for (const [start, end] of ranges) {
            text += this.#text.slice(kept, start);
            kept = end;
        }
        // What is left is shorter and has fewer lines, so it reads within the limits the file was
        // read within.
        this.#become(text + this.#text.slice(kept));
        return true;
    }

    /** This file made `text`, read within its limits. */
    #become(text: string): void {
        const file = Toml.read(text, this.#limits);
        this.#text = file.#text;
        this.#document = file.#document;
    }

    /** The text with `written` in place of the characters `range`. */
    #spliced([start, end]: readonly [number, number], written: string): string {
        return this.#text.slice(0, start) + written + this.#text.slice(end);
    }

    /** The text with the keys `rest` set to `value` within the table `index`, which holds none of the first. */
    #added(index: number, rest: readonly string[], value: TomlValue): string {
        const document = this.#document;
        const held = document.table(index);
        const written = value.written(false);
        if (held === undefined) {
            return this.#text;
        }
        if (held.how === 'inline') {
            return this.#entryAdded(index, dottedKey(rest), written);
        }
        if (held.how === 'dotted') {
            const keys = dottedKey([...document.keysFrom(held.owner, index), ...rest]);
            return document.table(held.owner)?.how === 'inline'
                ? this.#entryAdded(held.owner, keys, written)
                : this.#lineAdded(index, keys, written);
        }
        return held.how !== 'implicit' && rest.length === 1
            ? this.#lineAdded(index, dottedKey(rest), written)
            : this.#headerAdded(index, rest, written);
    }

    /** The text with the line `key = written` after the last line that sets a key within `index`. */
    #lineAdded(index: number, key: string, written: string): string {
        const held = this.#document.table(index);
        const at = held?.last ?? this.#document.start;
        const entry = held?.lastEntry;
        const line = entry === undefined ? undefined : this.#document.node(entry)?.line;
        INDENT.lastIndex = line?.[0] ?? this.#text.length;
        const indent = line === undefined ? '' : (INDENT.exec(this.#text)?.[0] ?? '');
        const end = lineEnd(this.#text);
        return this.#spliced([at, at], `${this.#ended(at)}${indent}${key} = ${written}${end}`);
    }

    /**
     * The text with the header of the table `rest` names within the table `index`, but for its last
     * step, and the line of that step under it.
     */
    #headerAdded(index: number, rest: readonly string[], written: string): string {
        const document = this.#document;
        const keys = dottedKey([...document.headerPath(index), ...rest.slice(0, -1)]);
        const at = index === 0 ? this.#text.length : document.regionEnd(index);
        const end = lineEnd(this.#text);
        const before = this.#text.slice(0, at);
        const blank = at <= document.start || before.endsWith('\n\n') || before.endsWith('\n\r\n');
        const line = `${dottedKey(rest.slice(-1))} = ${written}`;
        return this.#spliced(
            [at, at],
            `${this.#ended(at)}${blank ? '' : end}[${keys}]${end}${line}${end}`,
        );
    }

    /** The text with the entry `key = written` in the inline table `index`: after its last, or alone. */
    #entryAdded(index: number, key: string, written: string): string {
        const held = this.#document.node(index);
        const last = held?.members.at(-1);
        if (last !== undefined) {
            return this.#spliced([last[1], last[1]], `, ${key} = ${written}`);
        }
        // An inline table is `{` and `}` at least, so what is between them is within its value.
        const [start, end] = held?.value ?? [0, 0];
        return this.#spliced([start + 1, end - 1], ` ${key} = ${written} `);
    }

    /** The line end a line added at `at` needs before it: the file's, after a last line with none. */
    #ended(at: number): string {
        const before = this.#text.slice(this.#document.start, at);
        return before === '' || before.endsWith('\n') ? '' : lineEnd(this.#text);
    }
}

/** Refuses an empty path, which names no value. An empty step is TOML's empty key, `""`. */
function asked(path: readonly string[]): void {
    if (path.length === 0) {
        throw new ConfigError('path');
    }
}
