// An INI file, read and written as Qt's settings read it, without disturbing it, as the Rust crate's
// `Ini` does.

import { ConfigError } from './error.ts';
import type { Limits } from './limits.ts';
import { breaks, lineEnd, linesOf, removedFrom } from './lines.ts';

/** A section's header: its name, and where the line after it starts. */
interface Header {
    readonly name: string;
    readonly end: number;
}

/** One setting, and where it is written. */
interface Entry {
    /** The header it stands under, or none before the first. */
    readonly header: number | undefined;
    readonly key: string;
    readonly value: string;
    readonly start: number;
    /** Where its key ends: what follows, to `raw`, is its `=` and the white space beside it. */
    readonly keyEnd: number;
    /** Its value as written, to the end of the line's text. */
    readonly raw: number;
    readonly rawEnd: number;
    readonly end: number;
}

/**
 * An INI file: its text, and the sections and settings in it.
 *
 * A line is a section where it is `[name]`, a setting where it is `key=value`, white space around
 * either part left out, and a comment where it starts with `;` or `#`. A setting before the first
 * section is in no section; a section written twice is one section, and a key set twice is read
 * where it is set last. Qt keeps a group within a group in the key, parted by `\`: `WebUI\Port` of
 * `[Preferences]`. A value written wholly between double quotes is the text inside them, `\"` read
 * as `"` and `\\` as `\`. A value is written in double quotes where it has white space at an edge
 * or holds `"`, `\`, `,`, `;` or `#`, and as it is otherwise.
 */
export class Ini {
    readonly #limits: Limits;
    #text: string;
    #headers: Header[] = [];
    #entries: Entry[] = [];

    private constructor(text: string, limits: Limits) {
        for (const { start, content, end } of linesOf(text, limits)) {
            const body = trim(text.slice(start, content));
            if (body === '' || body.startsWith(';') || body.startsWith('#')) {
                continue;
            }
            if (body.length >= 2 && body.startsWith('[') && body.endsWith(']')) {
                this.#headers.push({ name: trim(body.slice(1, -1)), end });
                continue;
            }
            const header = this.#headers.length === 0 ? undefined : this.#headers.length - 1;
            const found = entry(text, start, content, end, header);
            if (found !== undefined) {
                this.#entries.push(found);
            }
        }
        this.#text = text;
        this.#limits = limits;
    }

    /**
     * The INI file `text`. Nothing in it is refused: a line that is neither a section nor a setting
     * is kept as it is.
     *
     * @throws {ConfigError} `too_large` and `too_many_lines` for a file past `limits`
     */
    static read(text: string, limits: Limits = {}): Ini {
        return new Ini(text, limits);
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /** The value of `key` in `section`, or in no section where it is `undefined`, where set last. */
    get(section: string | undefined, key: string): string | undefined {
        return this.#last(section, key)?.value;
    }

    /** The name of every section, in the order the file has them, a section written twice twice. */
    sections(): string[] {
        return this.#headers.map((header) => header.name);
    }

    /** Every setting, in the order the file has them: its section, its key and its value there. */
    settings(): [string | undefined, string, string][] {
        return this.#entries.map((entry) => [this.#sectionOf(entry), entry.key, entry.value]);
    }

    /**
     * Sets `key` in `section`, or in no section, to `value`. Where the key is set, its value is
     * rewritten, the white space after the `=` kept; where more than once, the last. A new key goes
     * after the last setting of the last header of its section, or straight after that header, with
     * the `=` and its spacing as the setting before it writes them; a key in no section after the
     * last such key, or before the first section; a new section at the end, after a blank line.
     *
     * @throws {ConfigError} `line_break` where the section, the key or the value holds a line end,
     * `key` for a section or a key no reader would read back, and the bounds of the limits it was
     * read within over the file it would make
     */
    set(section: string | undefined, key: string, value: string): void {
        if (breaks(key) || breaks(value) || (section !== undefined && breaks(section))) {
            throw new ConfigError('line_break');
        }
        if (!isKey(key) || (section !== undefined && !isName(section))) {
            throw new ConfigError('key');
        }
        const entry = this.#last(section, key);
        const text = this.#text;
        const changed =
            entry === undefined
                ? this.#added(section, key, written(value))
                : text.slice(0, entry.raw) + written(value) + text.slice(entry.rawEnd);
        this.#become(new Ini(changed, this.#limits));
    }

    /** Takes out the line that sets `key` in `section` last. Says whether there was one. */
    remove(section: string | undefined, key: string): boolean {
        const entry = this.#last(section, key);
        if (entry === undefined) {
            return false;
        }
        const text = this.#text;
        const start = removedFrom(text, entry.start, entry.end);
        this.#become(new Ini(text.slice(0, start) + text.slice(entry.end), this.#limits));
        return true;
    }

    #become(read: Ini): void {
        this.#text = read.#text;
        this.#headers = read.#headers;
        this.#entries = read.#entries;
    }

    /** The text with `key` set to `value` in `section`, which does not set it. */
    #added(section: string | undefined, key: string, value: string): string {
        const text = this.#text;
        const end = lineEnd(text);
        let line = `${key}${this.#between(section)}${value}${end}`;
        const header = this.#headers.findLastIndex((held) => held.name === section);
        let at: number;
        if (section !== undefined && header < 0) {
            const gap = text === '' || text.endsWith(end + end) ? '' : end;
            at = text.length;
            line = `${gap}[${section}]${end}${line}`;
        } else if (section === undefined) {
            const global = this.#entries.findLast((entry) => entry.header === undefined);
            at = global?.end ?? this.#firstHeaderStart() ?? text.length;
        } else {
            at = this.#entries
                .filter((entry) => entry.header === header)
                .reduce(
                    (most, entry) => Math.max(most, entry.end),
                    this.#headers[header]?.end ?? 0,
                );
        }
        const ended = at < text.length || text === '' || text.endsWith('\n');
        return text.slice(0, at) + (ended ? '' : end) + line + text.slice(at);
    }

    /** Where the first section's header line starts, where the file has one. */
    #firstHeaderStart(): number | undefined {
        const first = this.#headers[0];
        if (first === undefined) {
            return undefined;
        }
        const line = this.#text.slice(0, first.end).replace(/[\r\n]+$/u, '');
        return line.lastIndexOf('\n') + 1;
    }

    /** What a new setting of `section` writes between its key and its value. */
    #between(section: string | undefined): string {
        const chosen =
            this.#entries.findLast((entry) => this.#sectionOf(entry) === section) ??
            this.#entries.at(-1);
        return chosen === undefined ? '=' : this.#text.slice(chosen.keyEnd, chosen.raw);
    }

    #sectionOf(entry: Entry): string | undefined {
        return entry.header === undefined ? undefined : this.#headers[entry.header]?.name;
    }

    #last(section: string | undefined, key: string): Entry | undefined {
        return this.#entries.findLast(
            (entry) => entry.key === key && this.#sectionOf(entry) === section,
        );
    }
}

/** `text` with spaces and tabs at its edges gone. */
function trim(text: string): string {
    return text.replace(/^[ \t]+|[ \t]+$/gu, '');
}

function entry(
    text: string,
    start: number,
    content: number,
    end: number,
    header: number | undefined,
): Entry | undefined {
    const body = text.slice(start, content);
    const equals = body.indexOf('=');
    if (equals < 0) {
        return undefined;
    }
    const before = body.slice(0, equals);
    const key = trim(before);
    if (key === '') {
        return undefined;
    }
    const after = body.slice(equals + 1);
    const raw = start + equals + 1 + after.length - after.replace(/^[ \t]+/u, '').length;
    return {
        header,
        key,
        value: readValue(after),
        start,
        keyEnd: start + before.replace(/[ \t]+$/u, '').length,
        raw,
        rawEnd: content,
        end,
    };
}

/** What a value says: what is between its double quotes, where it is wholly between them, or its text. */
function readValue(raw: string): string {
    const text = trim(raw);
    if (!/^"(?:[^"\\]|\\[\s\S])*"$/u.test(text)) {
        return text;
    }
    return text.slice(1, -1).replace(/\\(["\\])/gu, '$1');
}

/** A value as it is written: in double quotes where a reader would take it otherwise. */
function written(value: string): string {
    if (!/^[ \t]|[ \t]$|["\\,;#]/u.test(value)) {
        return value;
    }
    return `"${value.replaceAll('\\', '\\\\').replaceAll('"', '\\"')}"`;
}

/** Whether a reader reads `key` back as itself: a name with no `=`, that starts no section or comment. */
function isKey(key: string): boolean {
    return isName(key) && !key.includes('=') && !/^[[;#]/u.test(key);
}

/** Whether `name` is not empty and has no white space at an edge. */
function isName(name: string): boolean {
    return name !== '' && trim(name) === name;
}
