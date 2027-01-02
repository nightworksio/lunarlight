// An environment file, read and written as Docker Compose reads it, without disturbing it, as the
// Rust crate's `Dotenv` does.

import {
    byteRanges,
    lineEnd,
    placed,
    trimmed,
    trimmedEnd,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { without } from '@nightworksio/lunarlight-lines';

import { ConfigError } from './error.ts';
import { Limits } from './limits.ts';
import { type Line, linesOf } from './lines.ts';
import { bare, closed, unquoted, written, writtenBefore } from './quoted.ts';
import { DotenvValue } from './value.ts';

/** One setting, and where it is written. */
interface Entry {
    readonly key: string;
    /** Where its key is written. */
    readonly name: number;
    readonly value: DotenvValue;
    /** Where its first line starts. */
    readonly start: number;
    /**
     * Its value as written: from after its `=` or `:` and the white space after it to its closing
     * quote, or where it is unquoted to the comment after it and the white space before that; to the
     * end of its line's text where it opens a quote nothing closes; and where it is a key alone, the
     * end of its key, where nothing is written.
     */
    readonly raw: number;
    readonly rawEnd: number;
    /** Where the line after its last starts. */
    readonly end: number;
    /** Whether its value opens a quote that nothing closes. */
    readonly open: boolean;
}

/**
 * An environment file: its text, and the settings in it.
 *
 * An environment file is one an operator edits by hand, and its comments are the documentation of
 * the whole stack. So the file is held as the text it is: changing one value rewrites that value,
 * and every other character stays. A line is a setting where it is `KEY=value` or `KEY: value`,
 * with `export ` before it or not, and a key of letters and digits of any script, `_`, `.`, `-`,
 * `[` and `]`, as Compose reads it. A line of a key alone is a setting too, whose value Compose
 * takes from the environment it runs in. Every other line is kept as it is and read as nothing.
 *
 * An edit reads the whole file again, within its limits, so that the place of everything after it
 * is right. Each takes as long as `read` does, however little it changes.
 */
export class Dotenv {
    readonly #limits: Limits;
    #text: string;
    #entries: Entry[];

    private constructor(text: string, limits: Limits) {
        const lines = linesOf(text, limits);
        const entries: Entry[] = [];
        // A line a quoted value took before is no line of its own.
        let taken = 0;
        for (const [index, line] of lines.entries()) {
            const found = index < taken ? undefined : entry(text, lines, line, index + 1);
            if (found !== undefined) {
                entries.push(found[0]);
                taken = found[1];
            }
        }
        this.#text = text;
        this.#entries = entries;
        this.#limits = limits;
    }

    /**
     * The environment file `text`. Nothing in it is refused: a line that is not a setting is kept
     * as it is.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for a file past `limits`
     */
    static read(text: string, limits: Limits = new Limits()): Dotenv {
        return new Dotenv(text, limits);
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /** The value of `key`, where the file sets it last, as Compose reads it. */
    get(key: string): DotenvValue | undefined {
        return this.#last(key)?.value;
    }

    /** Every key the file sets, in the order it sets them, a key set twice twice. */
    keys(): string[] {
        return this.#entries.map((entry) => entry.key);
    }

    /** Every setting, in the order the file has them: each key with the value it is set to there. */
    settings(): [string, DotenvValue][] {
        return this.#entries.map((entry) => [entry.key, entry.value]);
    }

    /**
     * Sets `key`, which the file sets, to `value`, written so that Compose reads back exactly
     * `value` and expands nothing in it. Its value as written is rewritten, its quotes among them,
     * and the white space straight after its `=` and a comment after it stay, which keeps it under
     * the comment that explains it and beside the one that says what it is; where it is set more
     * than once, the last, which Compose reads.
     *
     * @throws {ConfigError} `key` for a key Compose would not read, `no_path` for one the file does
     * not set, `unclosed` where a setting before it opens a quote nothing closes, which the value
     * written would close, and the bounds of the limits it was read within over the file it would
     * make
     */
    set(key: string, value: string): void {
        const entry = this.#found(key);
        const text = this.#text;
        const rest = text.slice(entry.rawEnd);
        // What follows the value on its line: up to the first line end, or the end.
        const tail = rest.slice(0, rest.search(/[\n\r]|$/u));
        // A key alone is given the `=` its value is written after.
        const equals = entry.value.inherits ? '=' : '';
        const changed =
            text.slice(0, entry.raw) +
            equals +
            writtenBefore(value, tail) +
            text.slice(entry.rawEnd);
        this.#written(key, value, changed);
    }

    /**
     * Sets `key` to `value` as {@link Dotenv.set} does, and adds it where the file does not set it:
     * at the end, with the file's line end.
     *
     * @throws {ConfigError} as {@link Dotenv.set}, but for `no_path`
     */
    put(key: string, value: string): void {
        if (this.#last(key) === undefined) {
            this.insert(key, value);
        } else {
            this.set(key, value);
        }
    }

    /**
     * Adds `key`, which the file does not set, with `value`, where {@link Dotenv.put} adds one.
     *
     * @throws {ConfigError} as {@link Dotenv.set}, but for `no_path`, and `key_exists` where the
     * file sets `key`, at the key it sets last
     */
    insert(key: string, value: string): void {
        checked(key);
        const entry = this.#last(key);
        const text = this.#text;
        if (entry !== undefined) {
            throw this.#exists(entry, key);
        }
        const end = lineEnd(text);
        const first = text === '' || text.endsWith('\n') ? '' : end;
        this.#written(key, value, `${text}${first}${key}=${written(value)}${end}`);
    }

    /** Makes the file `changed`, in which `key` was given `value`, where it reads back. */
    #written(key: string, value: string, changed: string): void {
        const text = this.#text;
        const read = new Dotenv(changed, this.#limits);
        // A quote an earlier setting leaves open, which Compose refuses, would close at a quote the
        // value is written in: that setting would read otherwise, and so would every one after it.
        // Where the earlier setting is of the same key, it takes the value's line into its own, and
        // the value does not read back. The setting that opens a quote nothing closes, and not one
        // whose value, read, starts with a quote, as `K="'"` does: nothing but such a quote changes
        // how the settings after it read, so a value written as it is here reads back unless one
        // does, and that setting is the place.
        const opening = this.#entries.find((held) => held.open);
        if (
            opening !== undefined &&
            (read.get(key)?.text !== value || read.#others(key) !== this.#others(key))
        ) {
            const at = utf8(text.slice(0, opening.start)).length;
            throw new ConfigError('unclosed', placed(utf8(text), at), [opening.key]);
        }
        this.#become(read);
    }

    /**
     * How many settings there are but the last of `key`, the one {@link Dotenv.set} writes. A quote
     * that closes where it did not takes the lines up to it into its setting, and every setting on
     * them with them: where the value reads back, they are other settings, and there are fewer.
     */
    #others(key: string): number {
        return this.#entries.length - Number(this.#last(key) !== undefined);
    }

    /**
     * Takes out every line that sets `key`, so that no value a later one hid comes back, and keeps
     * the lines around them.
     *
     * @throws {ConfigError} `key` for a key Compose would not read, and `no_path` for one the file
     * does not set
     */
    remove(key: string): void {
        this.#found(key);
        this.#taken(this.#entries.filter((held) => held.key === key));
    }

    /**
     * Takes out the last setting of `key` alone, the one Compose reads and {@link Dotenv.set} writes,
     * and keeps every one before it: where the file sets `key` more than once, the value it hid comes
     * back. {@link Dotenv.remove} leaves `key` unset.
     *
     * @throws {ConfigError} as {@link Dotenv.remove}
     */
    removeLast(key: string): void {
        this.#taken([this.#found(key)]);
    }

    /** Takes out the lines of `entries`. */
    #taken(entries: readonly Entry[]): void {
        const spans = entries.map((entry): [number, number] => [entry.start, entry.end]);
        const left = without(this.#text, byteRanges(this.#text, spans), 'newline');
        this.#become(new Dotenv(left, this.#limits));
    }

    /**
     * Gives every line that sets `key` the key `to`, and changes nothing else.
     *
     * @throws {ConfigError} `key` for a key Compose would not read, `no_path` where the file does
     * not set `key`, and `key_exists` where it sets `to`, at the key it sets last
     */
    rename(key: string, to: string): void {
        checked(to);
        this.#found(key);
        const other = this.#last(to);
        if (key === to) {
            return;
        }
        if (other !== undefined) {
            throw this.#exists(other, to);
        }
        let text = this.#text;
        for (const entry of this.#entries.filter((held) => held.key === key).reverse()) {
            text = text.slice(0, entry.name) + to + text.slice(entry.name + key.length);
        }
        this.#become(new Dotenv(text, this.#limits));
    }

    /** The last setting of `key`. @throws {ConfigError} `key` or `no_path` where there is none */
    #found(key: string): Entry {
        checked(key);
        const entry = this.#last(key);
        if (entry === undefined) {
            throw new ConfigError('no_path', undefined, [key]);
        }
        return entry;
    }

    /** The refusal of adding `key`, which `entry` sets. */
    #exists(entry: Entry, key: string): ConfigError {
        const text = this.#text;
        return new ConfigError(
            'key_exists',
            placed(utf8(text), utf8(text.slice(0, entry.name)).length),
            [key],
        );
    }

    #become(read: Dotenv): void {
        this.#text = read.#text;
        this.#entries = read.#entries;
    }

    #last(key: string): Entry | undefined {
        return this.#entries.findLast((entry) => entry.key === key);
    }
}

/** Refuses `key` as `key` where Compose would not read it. */
function checked(key: string): void {
    if (!isKey(key)) {
        throw new ConfigError('key', undefined, [key]);
    }
}

/**
 * Whether `key` is one Compose reads as a key: letters and digits of any script, `_`, `.`, `-`, `[`
 * and `]`, at least one. The letters are Unicode's alphabetic characters, as the Rust crate takes
 * them: Go's letters and a few marks that belong to one, which Compose refuses the file for.
 */
function isKey(key: string): boolean {
    // Looked for what is none, and never read as one run, which takes stack for each letter.
    return key !== '' && !/[^\p{Alphabetic}\p{N}_.[\]-]/u.test(key);
}

/** `key` without the `export` and the white space before it, where it has them. */
function exported(key: string): string {
    return /^export[ \t]+(.*)/s.exec(key)?.[1] ?? key;
}

/**
 * The setting of a `line` whose `body` is a key alone, where it is: Compose takes its value from
 * the environment it runs in.
 */
function alone(line: Line, body: string, next: number): readonly [Entry, number] | undefined {
    const key = exported(trimmed(body, ' \t'));
    if (!isKey(key)) {
        return undefined;
    }
    const end = line.start + trimmedEnd(body, ' \t').length;
    const entry: Entry = {
        key,
        name: end - key.length,
        value: new DotenvValue('', false, true),
        start: line.start,
        raw: end,
        rawEnd: end,
        end: line.end,
        open: false,
    };
    return [entry, next];
}

/**
 * The setting `line` holds, where it holds one, and the line after it. A value in quotes that go on
 * past the line takes the lines up to the one that closes them.
 */
function entry(
    text: string,
    lines: readonly Line[],
    line: Line,
    next: number,
): readonly [Entry, number] | undefined {
    const body = text.slice(line.start, line.content);
    // A blank line is no key, and a comment's key starts with `#`, which no key does, so neither is
    // a setting. A key ends at the first `=` or `:`, as Compose reads `KEY: value` as it reads
    // `KEY=value`.
    const separator = body.search(/[=:]/u);
    if (separator === -1) {
        return alone(line, body, next);
    }
    const before = body.slice(0, separator);
    const key = exported(trimmed(before, ' \t'));
    if (!isKey(key)) {
        return undefined;
    }
    // The key is the last word before the `=` or the `:`.
    const name = line.start + trimmedEnd(before, ' \t').length - key.length;
    const raw = line.start + before.length + 1;
    const after = text.slice(raw, line.content);
    const valueAt = raw + after.length - after.replace(/^[ \t]+/u, '').length;
    const quoted = closed(text, valueAt);
    if (quoted === undefined) {
        const value = unquoted(after);
        // A value that starts with a quote and is not closed opens one.
        const open = text[valueAt] === '"' || text[valueAt] === "'";
        const kept = bare(text.slice(valueAt, line.content));
        const rawEnd = open ? line.content : valueAt + kept.length;
        return [
            {
                key,
                name,
                value,
                start: line.start,
                raw: valueAt,
                rawEnd,
                end: line.end,
                open,
            },
            next,
        ];
    }
    const [value, closing] = quoted;
    // The lines up to the one the closing quote is on are the setting's too.
    let last = line;
    let following = next;
    for (const more of lines.slice(next)) {
        if (last.end > closing) {
            break;
        }
        last = more;
        following++;
    }
    return [
        {
            key,
            name,
            value,
            start: line.start,
            raw: valueAt,
            rawEnd: closing + 1,
            end: last.end,
            open: false,
        },
        following,
    ];
}
