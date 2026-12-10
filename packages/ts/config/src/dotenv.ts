// An environment file, read and written as Docker Compose reads it, without disturbing it, as the
// Rust crate's `Dotenv` does.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { ConfigError, placed } from './error.ts';
import { Limits } from './limits.ts';
import { type Line, lineEnd, linesOf, removedFrom } from './lines.ts';
import { closed, unquoted, written } from './quoted.ts';
import type { DotenvValue } from './value.ts';

/** One setting, and where it is written. */
interface Entry {
    readonly key: string;
    readonly value: DotenvValue;
    /** Where its first line starts. */
    readonly start: number;
    /** What follows its `=` and the white space after it, to the end of its last line's text. */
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
 * and every other character stays. A line is a setting where it is `KEY=value`, with `export `
 * before it or not, and a key of ASCII letters, digits, `_`, `.` and `-`. Every other line is kept
 * as it is and read as nothing.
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
     * Sets `key` to `value`, written so that Compose reads back exactly `value` and expands nothing
     * in it. Where the key is set, what follows its `=` is rewritten but for the white space
     * straight after it; where it is set more than once, the last. A new key is added at the end,
     * with the file's line end.
     *
     * @throws {ConfigError} `key` for a key Compose would not read, `unclosed` where a setting before
     * it opens a quote nothing closes, which the value written would close, and the bounds of the
     * limits it was read within over the file it would make
     */
    set(key: string, value: string): void {
        if (!isKey(key)) {
            throw new ConfigError('key', undefined, [key]);
        }
        const text = this.#text;
        const entry = this.#last(key);
        let changed: string;
        if (entry === undefined) {
            const end = lineEnd(text);
            const first = text === '' || text.endsWith('\n') ? '' : end;
            changed = `${text}${first}${key}=${written(value)}${end}`;
        } else {
            changed = text.slice(0, entry.raw) + written(value) + text.slice(entry.rawEnd);
        }
        const read = new Dotenv(changed, this.#limits);
        // A quote an earlier setting leaves open, which Compose refuses, would close at a quote the
        // value is written in: that setting would read otherwise, and so would every one after it.
        // Where the earlier setting is of the same key, it takes the value's line into its own, and
        // the value does not read back.
        if (read.get(key)?.text !== value || read.#others(key) !== this.#others(key)) {
            // The setting that opens a quote nothing closes, and not one whose value, read, starts
            // with a quote, as `K="'"` does: nothing but such a quote changes how the settings
            // after it read.
            const opening = this.#entries.find((held) => held.open);
            const at = utf8(text.slice(0, opening?.start ?? text.length)).length;
            const path = opening === undefined ? undefined : [opening.key];
            throw new ConfigError('unclosed', placed(utf8(text), at), path);
        }
        this.#become(read);
    }

    /**
     * Every setting but the last of `key`, the one {@link Dotenv.set} writes, in order, as one text to
     * compare: one of `key` before it is another setting, which stays as it is.
     */
    #others(key: string): string {
        const last = this.#entries.findLastIndex((entry) => entry.key === key);
        return JSON.stringify(
            this.#entries
                .filter((_, at) => at !== last)
                .map((entry) => [entry.key, entry.value.text, entry.value.refers]),
        );
    }

    /** Takes out the lines that set `key` last, and keeps the lines around them. Says whether there were any. */
    remove(key: string): boolean {
        const entry = this.#last(key);
        if (entry === undefined) {
            return false;
        }
        const text = this.#text;
        const start = removedFrom(text, entry.start, entry.end);
        this.#become(new Dotenv(text.slice(0, start) + text.slice(entry.end), this.#limits));
        return true;
    }

    #become(read: Dotenv): void {
        this.#text = read.#text;
        this.#entries = read.#entries;
    }

    #last(key: string): Entry | undefined {
        return this.#entries.findLast((entry) => entry.key === key);
    }
}

/** Whether `key` is one Compose reads as a key: ASCII letters, digits, `_`, `.` and `-`, at least one. */
function isKey(key: string): boolean {
    return /^[A-Za-z0-9_.-]+$/u.test(key);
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
    // A blank line has no `=`, and a comment's key starts with `#`, which no key does, so neither
    // is a setting.
    const equals = body.indexOf('=');
    if (equals < 0) {
        return undefined;
    }
    // The run at the end is tried only where a run starts: tried at every character, a long run
    // inside the key is read again from each of its characters.
    let key = body.slice(0, equals).replace(/^[ \t]+|(?<![ \t])[ \t]+$/gu, '');
    if (/^export[ \t]/u.test(key)) {
        key = key.slice(6).replace(/^[ \t]+/u, '');
    }
    if (!isKey(key)) {
        return undefined;
    }
    const raw = line.start + equals + 1;
    const after = text.slice(raw, line.content);
    const valueAt = raw + after.length - after.replace(/^[ \t]+/u, '').length;
    const quoted = closed(text, valueAt);
    if (quoted === undefined) {
        const value = unquoted(after);
        // A value that starts with a quote and is not closed opens one.
        const open = text[valueAt] === '"' || text[valueAt] === "'";
        return [
            {
                key,
                value,
                start: line.start,
                raw: valueAt,
                rawEnd: line.content,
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
            value,
            start: line.start,
            raw: valueAt,
            rawEnd: last.content,
            end: last.end,
            open: false,
        },
        following,
    ];
}
