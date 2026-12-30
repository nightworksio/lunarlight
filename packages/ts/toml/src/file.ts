// A TOML file, edited a value at a time with every other character as it was, as the Rust crate's
// `Toml` edits one.

import {
    byteRanges,
    bytesBefore,
    indentAt,
    lineEnd,
    placed,
    spliced,
    utf8,
    wellFormed,
} from '@nightworksio/lunarlight-shared';
import { without } from '@nightworksio/lunarlight-lines';

import { TomlError } from './error.ts';
import { type Bounds, Limits } from './limits.ts';
import { lineOf, renamed } from './header.ts';
import { bounded } from './lines.ts';
import { MOST_DEPTH, read, Refusal, type Scalar, type Walk } from './document.ts';
import { spelt } from './spelt.ts';
import { dottedKey, TomlValue } from './value.ts';
import type { Document } from './walk.ts';

/**
 * The kinds a path is refused as where it names nothing, and where it steps into a value of
 * another kind.
 */
type Missed = readonly ['no_path' | 'no_source', 'mismatch' | 'source_mismatch'];

/** Those of a path of this file. */
const PATH: Missed = ['no_path', 'mismatch'];

/** Those of a path of the file a section is spliced from, whose place is in that file's text. */
const SOURCE: Missed = ['no_source', 'source_mismatch'];

/**
 * The steps of `path` as the file's UTF-8 holds them: half a character, which a string of
 * JavaScript may hold and no UTF-8 can, as U+FFFD.
 */
function sound(path: readonly string[]): string[] {
    return path.map((step) => wellFormed(step));
}

/**
 * A TOML file: its text, and the tables, keys and values in it, edited one edit after another,
 * each made on the file as the ones before it left it.
 *
 * The edits are those of the json package's `Session` and mean what they mean there:
 * {@link Toml.set} a value the file has, {@link Toml.put} one with the keys on the way added,
 * {@link Toml.insert} a key a table lacks, or {@link Toml.insertAt} an index among its members,
 * {@link Toml.remove} and {@link Toml.rename}, and a path that names nothing is refused as there.
 * Two are TOML's own: {@link Toml.push} an item onto an array or an array of tables, and
 * {@link Toml.clear} a table of every key it holds; and {@link Toml.comment} writes a comment above
 * what a path names. A refused edit leaves the file as it was.
 *
 * A key path names a value as a `TomlError`'s `path` holds one: each step a key of a table, the
 * empty key `""` among them, or the index of an item of an array or of an array of tables, from
 * `0`. A value set over one the file has is written in its place, and every other character stays:
 * its key, the spaces around its `=`, a comment after it, and every other line. A value that
 * already says what the new one says, however it is written, is left as it is.
 *
 * A string of JavaScript may hold half a character, which no UTF-8 can: in a step, a key or a
 * comment, as in a {@link TomlValue}, it is U+FFFD, the character the file's UTF-8 holds in its
 * place.
 *
 * A `table` {@link TomlValue} is a table, and a list of tables an array of tables: where a header
 * can open it, set or added as a section of its own, and in braces anywhere else, as
 * {@link TomlValue} says; an `inline` one is a table in braces wherever it goes,
 * `token = { secret = "NAME" }`. A table set over one the file has keeps its header and its place,
 * and its keys are written into it one after another, as {@link Toml.insert} writes a key.
 * {@link Toml.sectioned} says which of the two ways the file writes a table or an array of them.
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
 *   of every array of tables on its way. A table, or an array of tables, added where a header can
 *   open it is a section of its own in the same place.
 *
 * A line added takes the line end of the file's first line. What it holds is kept where no
 * inspection or serialisation shows it: a setting may be a credential.
 */
export class Toml {
    readonly #limits: Bounds;
    readonly #original: string;
    #text: string;
    #document: Document;

    private constructor(text: string, document: Document, limits: Bounds) {
        this.#original = text;
        this.#text = text;
        this.#document = document;
        this.#limits = limits;
    }

    /**
     * The TOML file `text`.
     *
     * @throws {TomlError} `too_large` and `too_many_lines` for a file past `limits`; of the kind
     * `toml` for a file whose structure a TOML reader refuses: a header, a key, a string, an array or
     * an inline table that is not written as TOML writes one, a bare value that is no boolean and
     * starts as no number and no date, or a control character in a string or a comment; of the kind
     * `duplicate_key` for a key or a table defined twice, an inline table a key is added to, or a
     * table a header defines that a dotted key writes in; `too_deep` for arrays and inline tables
     * nested more than `MOST_DEPTH` deep. Each is at the byte the reader stops at, about the setting
     * there, as `TomlError.refused` names one.
     */
    static read(text: string, limits: Bounds = new Limits()): Toml {
        bounded(text, limits);
        try {
            return new Toml(text, read(text), limits);
        } catch (error) {
            throw error instanceof Refusal
                ? TomlError.read(text, bytesBefore(text, error.at), error.reason)
                : error;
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

    /**
     * The value at `path`, where the file holds one this package reads there: text, a boolean, an
     * integer within 64 bits, an array of them, or a table of them, its keys in the order the file
     * names them, the file's own for the empty path; an array of tables is a list of its tables.
     * Nothing for a float, a date or a time, an array or a table that holds one, tables and arrays
     * nested more than `MOST_DEPTH` deep, and a path that names nothing.
     */
    get(path: readonly string[]): TomlValue | undefined {
        path = sound(path);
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
     * The keys of the table at `path`, in the order the file names them, the file's own for the
     * empty path: a table a header opens, one a dotted key names, one written in braces, or an item
     * of an array of tables. Nothing for a path that names no table.
     */
    keys(path: readonly string[]): string[] | undefined {
        path = sound(path);
        const walk = this.#document.walk(path);
        const table = 'found' in walk ? this.#document.table(walk.found) : undefined;
        return table === undefined ? undefined : [...table.keys.keys()];
    }

    /**
     * How many items the array or the array of tables at `path` holds. Nothing for a path that
     * names neither: a caller reaches each item by its index, from `0`, as a step.
     */
    len(path: readonly string[]): number | undefined {
        path = sound(path);
        const walk = this.#document.walk(path);
        if (!('found' in walk)) {
            return undefined;
        }
        const { shape, items } = this.#document.node(walk.found);
        return shape === 'array' || shape === 'tables' ? items.length : undefined;
    }

    /**
     * Where the value at `path` is written, as the bytes of the file's UTF-8 from its first to past
     * its last: a string with its quotes, an array with its brackets, a table in braces with them.
     * A table a header or a dotted key names, an array of tables and each of its items are written
     * in no one place, and answer the empty span at the first byte that names them; the file's own
     * table the empty span at its start. Nothing for a path that names nothing.
     */
    span(path: readonly string[]): { start: number; end: number } | undefined {
        path = sound(path);
        const walk = this.#document.walk(path);
        if (!('found' in walk)) {
            return undefined;
        }
        const [start, end] = this.#document.node(walk.found).value;
        return { start: bytesBefore(this.#text, start), end: bytesBefore(this.#text, end) };
    }

    /**
     * Holds every value the file writes without quotes to how TOML spells one, as {@link spelt}
     * reads it: a boolean, an integer, a float, a date or a time.
     *
     * `read` leaves the spelling of such a value to the program the file is for, so that a file is
     * edited whatever its numbers say. A caller that is that program, and takes the file as TOML
     * whole, asks here once it is read.
     *
     * @throws {TomlError} `toml` at the first byte of the first value that is spelt as none of
     * them, about the setting there
     */
    spelling(): void {
        const misspelt = this.#document.nodes
            .filter(
                ({ shape, value }) =>
                    shape === 'bare' && spelt(this.#text.slice(...value)) === undefined,
            )
            .map(({ value: [start] }) => start);
        const [first, ...others] = misspelt;
        if (first !== undefined) {
            // One at a time: a file may hold more of them than a call takes arguments.
            const at = others.reduce((least, start) => Math.min(least, start), first);
            throw TomlError.read(this.#text, bytesBefore(this.#text, at), 'toml');
        }
    }

    /**
     * Sets the value at `path`, which the file has, to `value`.
     *
     * A value is written in place of the one there, its key, its spacing and its comment kept. A
     * text written over one in single quotes stays in them where it holds no `'` and no control
     * character but the tab; any other text is written in double quotes, with TOML's escapes. A
     * table value set over a table a header, an item of an array of tables or dotted keys write is
     * written into it: the table is cleared as {@link Toml.clear} clears it, its header and its
     * place kept, and each key of the value inserted in its order. Any other value set over such a
     * table, which no value is written over, takes it out as {@link Toml.remove} does, and adds the
     * key as {@link Toml.put} adds it, an `inline` table among them, which is written in braces on
     * its key's line. An inline table is a value like any other, written over in braces.
     *
     * @throws {TomlError} `no_path` where the file has no value at `path`, and for the empty path,
     * the file's own table; `mismatch` where it steps into a value of another kind, or names an item
     * of an array of tables with a value that is no table, which only a table can be;
     * `duplicate_key` for a value with a table that holds a key twice, about that key's path within
     * the value at `path`, at the first character that names what the path reaches in the file.
     * `too_deep` at no place for a value whose lists and tables nest more than `MOST_DEPTH` deep, which
     * no file holds where it can be read back. The bounds of the limits it was read within over the
     * file it would make, and a refusal of what it would make as {@link Toml.read} refuses a file,
     * at its place in that text.
     */
    set(path: readonly string[], value: TomlValue): void {
        path = sound(path);
        const index = this.#found(path);
        this.#unique(path, value);
        this.#written(index, path, value);
    }

    /**
     * Sets the value at `path` as {@link Toml.set} does, and adds the keys on the way that are
     * missing, where {@link Toml} says.
     *
     * @throws {TomlError} as {@link Toml.set}. An index that is missing is `no_path`: no item is
     * added to an array.
     */
    put(path: readonly string[], value: TomlValue): void {
        path = sound(path);
        this.#unique(path, value);
        const walk = this.#document.walk(path);
        if ('missing' in walk) {
            this.#become(this.#added(walk.missing, path.slice(walk.depth), value));
            return;
        }
        this.#written(this.#found(path), path, value);
    }

    /**
     * Adds the key `key` with `value` to the table at `path`, the file's own table for the empty
     * path, where {@link Toml} says.
     *
     * @throws {TomlError} as {@link Toml.set} where the file has no table at `path`, and
     * `key_exists` where that table has `key`.
     */
    insert(path: readonly string[], key: string, value: TomlValue): void {
        path = sound(path);
        key = wellFormed(key);
        const table = this.#tableNamed(path);
        const steps = [...path, key];
        const keys = this.#document.table(table)?.keys;
        if (keys === undefined) {
            throw this.#refusal('mismatch', table, steps);
        }
        const held = keys.get(key);
        if (held !== undefined) {
            throw this.#refusal('key_exists', held, steps);
        }
        this.put(steps, value);
    }

    /**
     * Adds the key `key` with `value` to the table at `path`, as {@link Toml.insert} does, at
     * `index` among the table's members in the order the file names them: `0` for the first, and
     * the number of members for after the last.
     *
     * The key is written where the member at `index` is: a line before that member's line, with its
     * indentation, or an entry before its entry in braces. Where that member is a table a header
     * names, the key goes where {@link Toml.insert} puts it, which is before the header only where
     * the table's own lines come first; a table only named on the way to a header's is given a
     * header of its own before that member's.
     *
     * @throws {TomlError} as {@link Toml.insert}, `no_path` where `index` is past the last
     * member, and `mismatch` where TOML has no place for a key at `index`: a table a header names
     * comes before the table's own lines, or the key would be written after a member it is to come
     * before. At the first character that names the member in the way.
     */
    insertAt(path: readonly string[], index: number, key: string, value: TomlValue): void {
        path = sound(path);
        key = wellFormed(key);
        const document = this.#document;
        const table = this.#tableNamed(path);
        const steps = [...path, key];
        this.#unique(steps, value);
        const keys = document.table(table)?.keys;
        if (keys === undefined) {
            throw this.#refusal('mismatch', table, steps);
        }
        const held = keys.get(key);
        if (held !== undefined) {
            throw this.#refusal('key_exists', held, steps);
        }
        const members = document.members(table);
        const member = members[index];
        let text: string;
        if (member !== undefined) {
            text = this.#before(table, member, key, value);
        } else if (index === members.length) {
            text = this.#added(table, [key], value);
        } else {
            throw this.#refusal('no_path', table, steps);
        }
        const made = Toml.read(text, this.#limits);
        // Where the key landed is read back: TOML has no place for it at `index` where it is read
        // anywhere else.
        const landed = made.#document.members(made.#tableNamed(path));
        if (landed.findIndex((other) => made.#document.node(other).key === key) !== index) {
            // The member in the way: the one at `index`, or the last where the key goes after it.
            // Members are named in the order they are read, so the last up to `index` is the
            // greatest; a key added to a table of none lands first, so a table has one here.
            throw this.#refusal('mismatch', Math.max(...members.slice(0, index + 1)), steps);
        }
        this.#become(made.#text);
    }

    /**
     * `spelt`, where this file can hold it: a text in three quotes is written with line feeds, so
     * in a file whose lines end in a carriage return and a line feed it is written on one line,
     * which leaves each of the file's lines ending as the rest do.
     */
    #spelt(spelt: Scalar): Scalar {
        const lines = spelt === 'multi_basic' || spelt === 'multi_literal';
        return lines && lineEnd(this.#text) !== '\n' ? 'basic' : spelt;
    }

    /** The text with `key` set to `value` in the table `table`, before its member `member`. */
    #before(table: number, member: number, key: string, value: TomlValue): string {
        const document = this.#document;
        // A line of its own can hold a text over lines; an entry of an inline table is kept on
        // its one line.
        const written = value.written('basic');
        const lined = value.written(this.#spelt('multi_basic'));
        const node = document.node(member);
        const { at } = node;
        const how = node.table?.how;
        const headed = node.shape === 'tables' || how === 'header' || how === 'implicit';
        const held = document.tableAt(table);
        if (held.how === 'inline') {
            return this.#entryBefore(table, at, dottedKey([key]), written);
        }
        if (held.how === 'dotted') {
            const keys = dottedKey([...document.keysFrom(held.owner, table), key]);
            return document.table(held.owner)?.how === 'inline'
                ? this.#entryBefore(held.owner, at, keys, written)
                : this.#lineBefore(at, `${keys} = ${lined}`);
        }
        if (held.how === 'implicit') {
            const end = lineEnd(this.#text);
            const opened = dottedKey(document.headerPath(table));
            return this.#lineBefore(at, `[${opened}]${end}${dottedKey([key])} = ${lined}${end}`);
        }
        return headed
            ? this.#added(table, [key], value)
            : this.#lineBefore(at, `${dottedKey([key])} = ${lined}`);
    }

    /**
     * The text with `line` on a line of its own before the line character `at` is on, with that
     * line's indentation.
     */
    #lineBefore(at: number, line: string): string {
        const after = this.#text.slice(0, at).lastIndexOf('\n') + 1;
        const start = Math.max(after, this.#document.start);
        const indent = indentAt(this.#text, start);
        return this.#spliced([start, start], `${indent}${line}${lineEnd(this.#text)}`);
    }

    /**
     * The text with the entry `key = written` in the inline table `table`, before the entry
     * character `at` is in.
     */
    #entryBefore(table: number, at: number, key: string, written: string): string {
        // `at` is in an entry, which starts at the last of those that start at it or before.
        const { members } = this.#document.node(table);
        const start = members.reduce(
            (latest, [from]) => (from <= at ? Math.max(latest, from) : latest),
            -Infinity,
        );
        return this.#spliced([start, start], `${key} = ${written}, `);
    }

    /**
     * Takes out what `path` names: a setting's lines, a member of an array or an inline table with
     * the `,` that parts it from the next, or from the one before where it is the last, or a table's
     * header and section with every line and section of what it holds. Every other character
     * stays, the comments around it among them.
     *
     * @throws {TomlError} `no_path` and `mismatch` as for {@link Toml.set}
     */
    remove(path: readonly string[]): void {
        path = sound(path);
        this.#cut([this.#found(path)]);
    }

    /**
     * Gives what `path` names the key `key`, written again at every header and dotted key that names
     * it, and nothing else changed.
     *
     * @throws {TomlError} `no_path` and `mismatch` as for {@link Toml.set}, `mismatch` for an item
     * of an array, which has no key, and `key_exists` where its table has `key` for another.
     */
    rename(path: readonly string[], key: string): void {
        path = sound(path);
        key = wellFormed(key);
        const document = this.#document;
        const index = this.#found(path);
        const held = document.node(index);
        // A path names the file's own table only where it is empty, which is refused above.
        const siblings = document.table(document.parentOf(index));
        if (siblings === undefined) {
            throw this.#refusal('mismatch', index, path);
        }
        if (held.key === key) {
            return;
        }
        const other = siblings.keys.get(key);
        if (other !== undefined) {
            throw this.#refusal('key_exists', other, [...path.slice(0, -1), key]);
        }
        const written = dottedKey([key]);
        let text = '';
        let kept = 0;
        for (const [start, end] of held.names) {
            text += this.#text.slice(kept, start) + written;
            kept = end;
        }
        this.#become(text + this.#text.slice(kept));
    }

    /**
     * Takes every key out of the table at `path`, the file's own for the empty path, and leaves the
     * table, empty, where it is: a header's table and an item of an array of tables keep their
     * header's line, and an inline table its braces, `{}`. What is taken is what
     * {@link Toml.remove} takes for each key, and every other character stays, a comment between
     * the lines among them.
     *
     * A table that only dotted keys or the headers of the tables within it write has nothing to keep
     * once its keys are gone: it is taken out and written again empty, as {@link Toml.put} writes an
     * empty table, so that what is inserted next goes into it.
     *
     * @throws {TomlError} `no_path` and `mismatch` as for {@link Toml.set} where the file has no
     * value at `path`, and `mismatch` where what it names is no table.
     */
    clear(path: readonly string[]): void {
        path = sound(path);
        const document = this.#document;
        const index = this.#tableNamed(path);
        const how = document.table(index)?.how;
        if (how === undefined) {
            throw this.#refusal('mismatch', index, path);
        }
        if (how === 'dotted' || how === 'implicit') {
            const emptied = Toml.read(this.#text, this.#limits);
            emptied.#cut([index]);
            emptied.put(path, TomlValue.table([]));
            this.#become(emptied.#text);
            return;
        }
        this.#cut(document.members(index));
    }

    /**
     * Adds `value` as the last item of the array or the array of tables at `path`, or, where the
     * file has no value at `path`, puts a list of that one item there as {@link Toml.put} does.
     *
     * An item of an array of tables is a table, written as a section of its own, `[[a.b]]` and its
     * keys' lines, after the last of the run of sections the array's last item and the tables within
     * it have. An item of an array is written after its last item, on a line of its own with that
     * item's indentation where the array runs over several lines, so that a `,` after the last item
     * follows the new one; into an empty array it is the only one, `[item]`.
     *
     * @throws {TomlError} as {@link Toml.set} where the path steps into a value of another kind,
     * and `mismatch` where it names a value that is no array, or an array of tables and `value` is
     * no `table`, an `inline` one among them, which no array of tables holds.
     */
    push(path: readonly string[], value: TomlValue): void {
        path = sound(path);
        const document = this.#document;
        if ('missing' in document.walk(path)) {
            this.put(path, TomlValue.list([value]));
            return;
        }
        const index = this.#found(path);
        const held = document.node(index);
        const steps = [...path, String(held.items.length)];
        this.#unique(steps, value);
        if (held.shape === 'tables' && value.kind === 'table') {
            const keys = document.headerPath(index);
            this.#become(
                this.#sectionsAdded(document.regionEnd(index), keys, TomlValue.list([value])),
            );
        } else if (held.shape === 'array') {
            this.#become(this.#itemAdded(index, value.written('basic')));
        } else {
            throw this.#refusal('mismatch', index, steps);
        }
    }

    /**
     * Writes `comment` on lines of its own, each `# ` and one of its lines, straight before the line
     * that first names what `path` names, with that line's indentation: a key's line, or the header
     * of a table or of an item of an array of tables. A line the comment holds is ended by `\n`, and
     * a `\r` before it is the line end's, not the comment's; an empty one is written `#`.
     *
     * A comment says why a setting is there, so it goes where a person reads it, above the setting,
     * after any comment already above it. What {@link Toml.put}, {@link Toml.push} or
     * {@link Toml.insert} adds is commented by naming it next: a table added as a section after a
     * blank line has its comment between the two, and a new item of an array of tables,
     * `['routes', '2']`, above its `[[routes]]`.
     *
     * @throws {TomlError} `no_path` and `mismatch` as for {@link Toml.set}, and `mismatch` where
     * what `path` names is within an array or an inline table, whose members a line of their own need
     * not hold. The bounds of the limits it was read within over the file it would make, and a
     * refusal of what it would make as {@link Toml.read} refuses a file, a control character in the
     * comment among it, at its place in that text.
     */
    comment(path: readonly string[], comment: string): void {
        path = sound(path);
        comment = wellFormed(comment);
        const index = this.#found(path);
        if (this.#braced(index)) {
            throw this.#refusal('mismatch', index, path);
        }
        const lines = comment
            .split('\n')
            .map((line) => line.replace(/\r$/u, ''))
            .map((line) => (line === '' ? '#' : `# ${line}`));
        const { at } = this.#document.node(index);
        this.#become(this.#lineBefore(at, lines.join(lineEnd(this.#text))));
    }

    /** Whether the node `index` is within an array or an inline table, or a member of one. */
    #braced(index: number): boolean {
        const document = this.#document;
        for (
            let at = document.node(index).parent;
            at !== undefined;
            at = document.node(at).parent
        ) {
            const held = document.node(at);
            if (held.shape === 'array' || held.table?.how === 'inline') {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether the file writes what `path` names as sections of its own, each under a header: `true`
     * for a table a header opens, one only named on the way to another's header, an array of tables,
     * `[[…]]`, and an item of one; `false` for a value written on the line of its key or within
     * another, an array in brackets, an inline table in braces and a table dotted keys write among
     * them. `undefined` where the path names nothing, and for the empty path, the file's own table,
     * which no header writes.
     *
     * {@link Toml.get} reads an array of tables and an array of inline tables as the same list, and
     * this tells them apart: an item is {@link Toml.push}ed onto either, but only an array of tables
     * takes a section {@link Toml.splice}d onto it.
     */
    sectioned(path: readonly string[]): boolean | undefined {
        path = sound(path);
        const walk = this.#document.walk(path);
        if (!('found' in walk) || path.length === 0) {
            return undefined;
        }
        const held = this.#document.node(walk.found);
        const how = held.table?.how;
        return held.shape === 'tables' || how === 'header' || how === 'implicit' || how === 'item';
    }

    /** The text with the item `written` after the last item of the array `index`, as {@link Toml.push} says. */
    #itemAdded(index: number, written: string): string {
        const text = this.#text;
        const held = this.#document.node(index);
        const last = held.members.at(-1);
        if (last === undefined) {
            // An array is `[` and `]` at least, so what is between them is within its value.
            const within: [number, number] = [held.value[0] + 1, held.value[1] - 1];
            const blank = /^[ \t]*$/u.test(text.slice(...within));
            return this.#spliced(blank ? within : [within[0], within[0]], written);
        }
        const [start, end] = last;
        if (!text.slice(held.value[0], start).includes('\n')) {
            return this.#spliced([end, end], `, ${written}`);
        }
        const indent = indentAt(text, lineOf(text, start));
        const ending = lineEnd(text);
        // Where the last item's line holds nothing after it but a `,` and a comment, the new item is
        // a line of its own after that line, and the comment stays with the item it is about. A `,`
        // after the last item follows the new one, as the author ends the array's items. The spaces
        // after a `,` are read only after one, so no run of spaces is split two ways and the pattern
        // never backtracks.
        // Sticky, from `end`, so the rest of the file is not copied to be read.
        const after = /[ \t]*(?:(,)[ \t]*)?(?:#[^\r\n]*)?\r?\n/uy;
        after.lastIndex = end;
        const line = after.exec(text);
        if (line !== null) {
            const comma = line[1] === ',';
            const next = end + line[0].length;
            return (
                text.slice(0, end) +
                (comma ? '' : ',') +
                text.slice(end, next) +
                `${indent}${written}${comma ? ',' : ''}${ending}` +
                text.slice(next)
            );
        }
        return this.#spliced([end, end], `,${ending}${indent}${written}`);
    }

    /**
     * Refuses `value`, to be written at `path`, where its lists and tables nest past `MOST_DEPTH`,
     * or a table of it holds a key twice, as {@link Toml.set} says. @throws {TomlError} `toml` at no
     * place, and `duplicate_key`
     */
    #unique(path: readonly string[], value: TomlValue): void {
        shallow(path, value);
        const within = value.repeated();
        if (within === undefined) {
            return;
        }
        throw this.#refusal('duplicate_key', reached(this.#document.walk(path)), [
            ...path,
            ...within,
        ]);
    }

    /**
     * Writes the table at `fromPath` of the file `from`, a table a header opens or an item of an
     * array of tables, into this file at `path`, with its own bytes: its header, its comments, its
     * blank lines, its layout and the order of its keys, and every section of a table within it, so
     * that a preset another file holds is taken over as its author wrote it.
     *
     * Each header of what is taken is written again with its key path at `path` in place of its key
     * path at `fromPath`, and every other character of it stays. Its own header is `[path]` where it
     * goes as a table, and `[[path]]` where it goes as an item of an array of tables: over an item,
     * onto an array of tables, or, where the file has nothing at `path`, as the item it was in
     * `from`.
     *
     * - Over a table a header opens, or one only named on the way to another's header, or over an
     *   item of an array of tables, it replaces that table in place: the table's sections are taken
     *   out and what is spliced written where the first of them started.
     * - Onto an array of tables it is the array's last item, after the run of sections of the last
     *   item and the tables within it.
     * - Where the file has nothing at `path`, it goes where {@link Toml.put} writes a table, after a
     *   blank line.
     *
     * Over any other value it is refused, and the value stays: an array, an array of inline tables,
     * `routes = [{ … }]`, among them, which {@link Toml.sectioned} tells from an array of tables, an
     * inline table, a table dotted keys write, and a value of one line. A caller that means to write
     * the sections in its place {@link Toml.remove}s it first.
     *
     * A last line with no line end is given the file's.
     *
     * @throws {TomlError} `no_source` and `source_mismatch`, where {@link Toml.set} would refuse
     * `fromPath` as `no_path` and `mismatch`, about `from` and in its text, and `source_mismatch`
     * where what it names is no table a header opens and no item of an array of tables: kinds of
     * their own, so that a caller knows which of the two files the place is in. As for
     * {@link Toml.set} about this file where `path` is empty or steps into a value of another kind,
     * and `mismatch` where it names a value that is neither a table a header can open nor an array
     * of tables, or is within one, an inline table, a table dotted keys write or an array, which no
     * header can open. The bounds of the limits this file was read within over the file it would
     * make, and a refusal of what it would make as {@link Toml.read} refuses a file, at its place in
     * that text.
     */
    splice(path: readonly string[], from: Toml, fromPath: readonly string[]): void {
        path = sound(path);
        fromPath = sound(fromPath);
        const source = from.#found(fromPath, SOURCE);
        const fromHow = from.#document.table(source)?.how;
        if (fromHow !== 'header' && fromHow !== 'item') {
            throw from.#refusal('source_mismatch', source, fromPath);
        }
        const document = this.#document;
        const walk = document.walk(path);
        let item = fromHow === 'item';
        let keys: string[];
        let over: number | undefined;
        let at: number;
        if ('missing' in walk) {
            if (!this.#headedTable(walk.missing)) {
                throw this.#refusal('mismatch', walk.missing, path);
            }
            keys = [...document.headerPath(walk.missing), ...path.slice(walk.depth)];
            at = this.#headerAt(walk.missing);
        } else {
            const node = this.#found(path);
            const held = document.node(node);
            const how = held.table?.how;
            keys = document.headerPath(node);
            if (how === 'header' || how === 'implicit' || how === 'item') {
                item = how === 'item';
                over = node;
                // A table a header names, or one only named on the way to another's, has a
                // section, and the first of them starts first.
                at = document
                    .runs(node)
                    .reduce((first, [start]) => Math.min(first, start), Infinity);
            } else if (held.shape === 'tables') {
                item = true;
                at = document.regionEnd(node);
            } else {
                // Any other value is what the file says at `path`, an array of inline tables among
                // it, which the sections would take the place of: a caller that means to replace it
                // says so, and takes it out first.
                throw this.#refusal('mismatch', node, path);
            }
        }
        const spliced = from.#takenOut(source, keys, item, lineEnd(this.#text));
        if (over === undefined) {
            this.#become(this.#headed(at, spliced));
            return;
        }
        // Every character the table's sections hold is at or after the first of them, so what
        // comes before it is as it was.
        let text = this.#text.slice(0, at) + spliced;
        let kept = at;
        for (const [start, end] of document.removal([over])) {
            text += this.#text.slice(kept, Math.max(start, kept));
            kept = Math.max(kept, end);
        }
        this.#become(text + this.#text.slice(kept));
    }

    /**
     * Whether the table `index` is one a header can open a table within: the file's own, a
     * header's, an item, or one only named on the way.
     */
    #headedTable(index: number): boolean {
        const how = this.#document.table(index)?.how;
        return how === 'root' || how === 'header' || how === 'item' || how === 'implicit';
    }

    /**
     * The text of every section within the table `source`, each run of them in the order the file
     * writes them, with each header's key path to `source` written as `keys`, and its own header as
     * `[keys]`, or `[[keys]]` where it is an `item`. A run that ends the text with no line end is
     * given `end`.
     */
    #takenOut(source: number, keys: readonly string[], item: boolean, end: string): string {
        const document = this.#document;
        const text = this.#text;
        const named = dottedKey(keys);
        const table = document.tableAt(source);
        // A header names an item by its array of tables, which is the node each header within the
        // item names on its way.
        const by = table.how === 'item' ? document.parentOf(source) : source;
        const { names } = document.node(by);
        let out = '';
        for (const [start, stop] of this.#ordered(source, item)) {
            let kept = start;
            // A name is the run's where its header's line is: a run starts at a header's line, and
            // the next run, or the item's own section, at the line it ends before.
            const within = names.filter(([at]) => {
                const line = lineOf(text, at);
                return line >= start && line < stop;
            });
            for (const [from, to] of within) {
                const [cut, resume, replaced] = renamed(text, from, to, table.header, named, item);
                out += text.slice(kept, Math.max(cut, kept)) + replaced;
                kept = Math.max(kept, resume);
            }
            out += text.slice(kept, stop);
            if (!out.endsWith('\n')) {
                out += end;
            }
        }
        return out;
    }

    /**
     * The runs of the sections within the table `source`, as {@link Toml.splice} writes them: in the
     * order the file writes them, but for an `item` its own section first, since a section of a
     * table within an item before the item's own header would be read as within the item before
     * it.
     */
    #ordered(source: number, item: boolean): [number, number][] {
        const runs = this.#document.runs(source);
        const { header, last } = this.#document.tableAt(source);
        if (!item || header === undefined) {
            return runs;
        }
        // Each run is what comes before the item's own section and what follows it. A run that does
        // not hold it is one of the two whole, and the other ends before it starts, which takes
        // nothing.
        return [
            [header, last],
            ...runs.flatMap(([start, end]): [number, number][] => [
                [start, Math.min(end, header)],
                [Math.max(start, last), end],
            ]),
        ];
    }

    /** The table `path` names, the file's own for the empty path. @throws {TomlError} why it names none */
    #tableNamed(path: readonly string[]): number {
        return path.length === 0 ? 0 : this.#found(path);
    }

    /**
     * The node `path` names. @throws {TomlError} why it names none: `no_path` and `mismatch`, or,
     * for the file a section is spliced from, the kinds `names` gives in their place, `no_source`
     * and `source_mismatch`, so that a caller knows which of the two files the place is in
     */
    #found(path: readonly string[], names: Missed = PATH): number {
        const walk = this.#document.walk(path);
        if ('found' in walk && path.length > 0) {
            return walk.found;
        }
        const [missing, mismatch] = names;
        if ('blocked' in walk) {
            throw this.#refusal(walk.mismatch ? mismatch : missing, walk.blocked, path);
        }
        throw this.#refusal(missing, reached(walk), path);
    }

    /** The refusal of `reason`, at the first character that names the node `index`, about `path`. */
    #refusal(
        reason:
            | 'no_path'
            | 'mismatch'
            | 'key_exists'
            | 'duplicate_key'
            | 'no_source'
            | 'source_mismatch',
        index: number,
        path: readonly string[],
    ) {
        const { at } = this.#document.node(index);
        const place = placed(utf8(this.#text), bytesBefore(this.#text, at));
        return new TomlError(reason, place, path);
    }

    /**
     * Writes `value` at the node `index`, which `path` names: over its value, into a table where it
     * is a table, or in place of a table, which is taken out and the key added again. An item of an
     * array of tables can be nothing but a table. An inline table cleared and given each key is
     * written in braces as the value is written whole.
     */
    #written(index: number, path: readonly string[], value: TomlValue): void {
        const document = this.#document;
        if (document.valueOf(this.#text, index)?.equals(value) === true) {
            return;
        }
        const held = document.node(index);
        const how = held.table?.how;
        if (how !== undefined && value.kind === 'table') {
            const filled = Toml.read(this.#text, this.#limits);
            filled.clear(path);
            for (const [key, item] of value.entries()) {
                filled.insert(path, key, item);
            }
            this.#become(filled.#text);
        } else if (how === 'item') {
            throw this.#refusal('mismatch', index, path);
        } else if (held.shape === 'tables' || (how !== undefined && how !== 'inline')) {
            const taken = Toml.read(this.#text, this.#limits);
            taken.#cut([index]);
            taken.put(path, value);
            this.#become(taken.#text);
        } else {
            const spelt =
                held.shape === 'table' || held.shape === 'array'
                    ? 'basic'
                    : this.#spelt(held.shape);
            this.#become(this.#spliced(held.value, value.written(spelt)));
        }
    }

    /** Takes out the nodes `indices`, each as {@link Toml.remove} says. */
    #cut(indices: readonly number[]): void {
        const ranges = byteRanges(this.#text, this.#document.removal(indices));
        // What is left is shorter and has fewer lines, so it reads within the limits the file was
        // read within.
        this.#become(without(this.#text, ranges, 'newline'));
    }

    /** This file made `text`, read within its limits, as it was read in the first place. */
    #become(text: string): void {
        const file = Toml.read(text, this.#limits);
        this.#text = file.#text;
        this.#document = file.#document;
    }

    /** The text with `written` in place of the characters `range`. */
    #spliced([start, end]: readonly [number, number], written: string): string {
        return spliced(this.#text, start, end, written);
    }

    /**
     * The text with the keys `rest` set to `value` within the table `index`, which holds none of the
     * first: a table or an array of tables as sections of its own where a header can open it.
     */
    #added(index: number, rest: readonly string[], value: TomlValue): string {
        const document = this.#document;
        const held = document.tableAt(index);
        // A line of its own can hold a text over lines; an entry of an inline table is kept on
        // its one line.
        const written = value.written('basic');
        const lined = value.written(this.#spelt('multi_basic'));
        if (held.how === 'inline') {
            return this.#entryAdded(index, dottedKey(rest), written);
        }
        if (held.how === 'dotted') {
            const keys = dottedKey([...document.keysFrom(held.owner, index), ...rest]);
            return document.table(held.owner)?.how === 'inline'
                ? this.#entryAdded(held.owner, keys, written)
                : this.#lineAdded(index, keys, lined);
        }
        if (value.sectioned()) {
            // Every other table is one a header can open, and so can one within it.
            const keys = [...document.headerPath(index), ...rest];
            return this.#sectionsAdded(this.#headerAt(index), keys, value);
        }
        return held.how !== 'implicit' && rest.length === 1
            ? this.#lineAdded(index, dottedKey(rest), lined)
            : this.#headerAdded(index, rest, lined);
    }

    /** The text with the line `key = written` after the last line that sets a key within `index`. */
    #lineAdded(index: number, key: string, written: string): string {
        const held = this.#document.tableAt(index);
        const at = held.last;
        const entry = held.lastEntry;
        const line = entry === undefined ? undefined : this.#document.node(entry).line;
        const indent = line === undefined ? '' : indentAt(this.#text, line[0]);
        const end = lineEnd(this.#text);
        return this.#spliced([at, at], `${this.#ended(at)}${indent}${key} = ${written}${end}`);
    }

    /**
     * The text with the header of the table `rest` names within the table `index`, but for its last
     * step, and the line of that step under it.
     */
    #headerAdded(index: number, rest: readonly string[], written: string): string {
        const keys = dottedKey([...this.#document.headerPath(index), ...rest.slice(0, -1)]);
        const end = lineEnd(this.#text);
        const line = `${dottedKey(rest.slice(-1))} = ${written}`;
        return this.#headed(this.#headerAt(index), `[${keys}]${end}${line}${end}`);
    }

    /**
     * Where a header written for a table within the table `index` goes: at the end of the file for
     * one within the file's own table, and otherwise after the last of the run of sections the table
     * and the tables within it have.
     */
    #headerAt(index: number): number {
        return index === 0 ? this.#text.length : this.#document.regionEnd(index);
    }

    /** The text with `value` written at `at` as the sections of the key path `keys`. */
    #sectionsAdded(at: number, keys: readonly string[], value: TomlValue): string {
        const most = this.#limits.mostBytes();
        return this.#headed(at, value.sections(keys, lineEnd(this.#text), most));
    }

    /**
     * The text with `sections`, which start with a header, at `at`: after a blank line, and after a
     * line end where the line before has none.
     */
    #headed(at: number, sections: string): string {
        const before = this.#text.slice(0, at);
        const blank =
            at <= this.#document.start || before.endsWith('\n\n') || before.endsWith('\n\r\n');
        const gap = blank ? '' : lineEnd(this.#text);
        return this.#spliced([at, at], `${this.#ended(at)}${gap}${sections}`);
    }

    /** The text with the entry `key = written` in the inline table `index`: after its last, or alone. */
    #entryAdded(index: number, key: string, written: string): string {
        const held = this.#document.node(index);
        const last = held.members.at(-1);
        if (last !== undefined) {
            return this.#spliced([last[1], last[1]], `, ${key} = ${written}`);
        }
        // An inline table is `{` and `}` at least, so what is between them is within its value.
        const [start, end] = held.value;
        return this.#spliced([start + 1, end - 1], ` ${key} = ${written} `);
    }

    /** The line end a line added at `at` needs before it: the file's, after a last line with none. */
    #ended(at: number): string {
        const before = this.#text.slice(this.#document.start, at);
        return before === '' || before.endsWith('\n') ? '' : lineEnd(this.#text);
    }
}

/**
 * The node `walk` stops at: the one it found, the table that lacks the key, or the value or array
 * the path cannot go past.
 */
function reached(walk: Walk): number {
    if ('found' in walk) {
        return walk.found;
    }
    return 'missing' in walk ? walk.missing : walk.blocked;
}

/**
 * Refuses `value`, to be written at `path`, where its lists and tables nest more than `MOST_DEPTH`
 * deep, a list or a table in no other one deep.
 *
 * No file holds such a value where it can be read back: a TOML reader refuses arrays and inline
 * tables nested so, and {@link Toml.get} answers nothing for tables nested so however they are
 * written. Checking it for a key written twice, writing it and comparing it with the value there
 * take a call for each level, so a value deep enough would use up the stack first. It is refused as
 * the reader refuses what it would make, at no place, as the value is the reason and not the file.
 * @throws {TomlError} `too_deep`
 */
function shallow(path: readonly string[], value: TomlValue): void {
    if (value.nestedPast(MOST_DEPTH)) {
        throw new TomlError('too_deep', undefined, path);
    }
}
