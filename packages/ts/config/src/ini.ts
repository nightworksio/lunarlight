// An INI file, read and written as Qt's settings read and write it, without disturbing it, as the
// Rust crate's `Ini` does after Qt 6's `qsettings.cpp`.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { ConfigError, placed } from './error.ts';
import { Limits } from './limits.ts';
import { breaks, lineEnd, lineStart, linesOf, removedFrom } from './lines.ts';
import { escaped, escapedKey, IniValue, unescaped, unescapedKey } from './qt.ts';

/**
 * A character Qt trims from a key and a section's name. The vertical tab is written by its code
 * point: Stryker's regex mutator reads `\v` as a class and negates it to `\V`, which a `u` pattern
 * refuses, and the module would not load.
 */
const BLANK = /[ \t\n\u000b\f\r]/u;

/**
 * `text` without the characters `one` matches at its edges, a character at a time from each end,
 * where a pattern anchored at the end would be tried again from every character of a long run.
 */
function trimmed(text: string, one: RegExp): string {
    let start = 0;
    while (one.test(text.charAt(start))) {
        start += 1;
    }
    return trimmedEnd(text.slice(start), one);
}

/** `text` without the characters `one` matches at its end, read as {@link trimmed} reads them. */
function trimmedEnd(text: string, one: RegExp): string {
    let end = text.length;
    while (one.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(0, end);
}

/** A section's header: its name, `undefined` for `General`, and where the line after it starts. */
interface Header {
    readonly name: string | undefined;
    readonly end: number;
}

/** One setting, and where it is written. */
interface Entry {
    /** The header it stands under, or none before the first. */
    readonly header: number | undefined;
    readonly key: string;
    readonly value: IniValue;
    /** Where the line it starts on starts. */
    readonly start: number;
    /** Where its key ends: what follows, to `raw`, is its `=` and the white space beside it. */
    readonly keyEnd: number;
    /** Its value as written, to the end of its text before a comment. */
    readonly raw: number;
    readonly rawEnd: number;
    /** Where the line after it starts. */
    readonly end: number;
}

/**
 * An INI file: its text, and the sections and settings in it.
 *
 * A line is a section where it starts with `[`, a setting where it has an `=` outside double
 * quotes, and a comment where it starts with `;`; a `;` outside quotes ends a line, and a `#` is no
 * comment. A value in quotes, or a line that ends with `\`, goes on over the line end. A section
 * named `General`, in any case, holds the keys in no section, and `[%General]` is the section
 * `General`. A key and a section are read as Qt reads them: `\` is the `/` that parts a group from a
 * key, and `%XX` and `%UXXXX` are characters. A value is an {@link IniValue}. A key, a section and a
 * value are written as Qt writes them.
 */
export class Ini {
    readonly #limits: Limits;
    #text: string;
    #headers: Header[] = [];
    #entries: Entry[] = [];

    private constructor(text: string, limits: Limits) {
        linesOf(text, limits);
        for (let line = logical(text, 0); line !== undefined; line = logical(text, line.end)) {
            const { start, end, equals } = line;
            const body = text.slice(start, end);
            if (body.startsWith('[')) {
                const close = body.indexOf(']');
                const name = trimmed(body.slice(1, close < 0 ? undefined : close), BLANK);
                this.#headers.push({ name: section(name), end: afterLine(text, end) });
                continue;
            }
            const header = this.#headers.length === 0 ? undefined : this.#headers.length - 1;
            const found =
                equals === undefined ? undefined : entry(text, start, end, equals, header);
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
    static read(text: string, limits: Limits = new Limits()): Ini {
        return new Ini(text, limits);
    }

    /** The file as it is: as it was read, with every change made since. */
    get text(): string {
        return this.#text;
    }

    /**
     * The value of `key` in `section`, or in no section where it is `undefined`, where the file sets
     * it last. A key's groups are parted by `/`, as Qt names them: `WebUI/Port`.
     */
    get(section: string | undefined, key: string): IniValue | undefined {
        return this.#last(section, key)?.value;
    }

    /**
     * The name of every section, in the order the file has them, a section written twice twice;
     * `undefined` for `General`.
     */
    sections(): (string | undefined)[] {
        return this.#headers.map((header) => header.name);
    }

    /** Every setting, in the order the file has them: its section, its key and its value there. */
    settings(): [string | undefined, string, IniValue][] {
        return this.#entries.map((entry) => [this.#sectionOf(entry), entry.key, entry.value]);
    }

    /**
     * Sets `key` in `section`, or in no section, to the text `value`, as {@link Ini.setValue} sets
     * text.
     *
     * @throws {ConfigError} as {@link Ini.setValue}
     */
    set(section: string | undefined, key: string, value: string): void {
        this.setValue(section, key, IniValue.text(value));
    }

    /**
     * Sets `key` in `section`, or in no section, to `value`, written as Qt writes it. Where the key
     * is set, its value is rewritten, the white space after the `=` and a comment after it kept;
     * where more than once, the last. A new key goes after the last setting of the last header of
     * its section, or straight after that header, with the `=` and its spacing as the setting before
     * it writes them; a key in no section after the last such key, or before the first section; a
     * new section at the end, after a blank line.
     *
     * @throws {ConfigError} `key` for an empty key or section, `nested` for a list within a list,
     * `unclosed` where a line before the new key's place runs on to the end of the file, through an
     * open quote or a last `\`, and would take the new line as its own, and the bounds of the limits
     * it was read within over the file it would make
     */
    setValue(section: string | undefined, key: string, value: IniValue): void {
        if (key === '' || section === '') {
            throw new ConfigError('key', undefined, steps(section, key));
        }
        const written = escaped(value);
        if (written === undefined) {
            throw new ConfigError('nested', undefined, steps(section, key));
        }
        const entry = this.#last(section, key);
        const text = this.#text;
        const [changed, at] =
            entry === undefined
                ? this.#added(section, escapedKey(key), written)
                : [text.slice(0, entry.raw) + written + text.slice(entry.rawEnd), entry.raw];
        const read = new Ini(changed, this.#limits);
        // What is written reads back as what Qt reads of it, unless a line before it went on over
        // its own line end and took it in.
        const back = read.get(section, key);
        if (back === undefined || escaped(back) !== escaped(unescaped(written))) {
            const start = this.#taking(at);
            const taking = utf8(text.slice(0, start)).length;
            // The line that would take it in is a setting's, or a header's or a comment's, which is no
            // setting's.
            const setting = this.#entries.find((entry) => entry.start === start);
            const path =
                setting === undefined ? undefined : steps(this.#sectionOf(setting), setting.key);
            throw new ConfigError('unclosed', placed(utf8(text), taking), path);
        }
        this.#become(read);
    }

    /** Where the line that would take in what is written at `at` starts: the last before it. */
    #taking(at: number): number {
        let last = at;
        for (
            let line = logical(this.#text, 0);
            line !== undefined && line.start < at;
            line = logical(this.#text, line.end)
        ) {
            last = line.start;
        }
        return last;
    }

    /** Takes out the lines that set `key` in `section` last. Says whether there were any. */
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

    /**
     * The text with the key written `key` set to `written` in `section`, which does not set it, and
     * where its line goes in.
     */
    #added(section: string | undefined, key: string, written: string): [string, number] {
        const text = this.#text;
        const end = lineEnd(text);
        let line = `${key}${this.#between(section)}${written}${end}`;
        const last = [...this.#headers.entries()].findLast(([, held]) => held.name === section);
        let at: number;
        if (section === undefined) {
            const global = this.#entries.findLast((entry) => this.#sectionOf(entry) === undefined);
            at = global?.end ?? this.#firstHeaderStart() ?? text.length;
        } else if (last === undefined) {
            const gap = text === '' || text.endsWith(end + end) ? '' : end;
            const name = escapedKey(section);
            // A section named `General`, in any case, is written after a `%`, so that it is not read
            // as the keys in no section; Qt writes `%General`, which reads back in that case alone,
            // so the name keeps the case it was given.
            const header = name.toLowerCase() === 'general' ? `%${name}` : name;
            at = text.length;
            line = `${gap}[${header}]${end}${line}`;
        } else {
            const [header, held] = last;
            at = this.#entries
                .filter((entry) => entry.header === header)
                .reduce((most, entry) => Math.max(most, entry.end), held.end);
        }
        const ended = at < text.length || text === '' || text.endsWith('\n');
        return [text.slice(0, at) + (ended ? '' : end) + line + text.slice(at), at];
    }

    /** Where the first section's header line starts, where the file has one. */
    #firstHeaderStart(): number | undefined {
        const first = this.#headers[0];
        if (first === undefined) {
            return undefined;
        }
        let end = first.end;
        while (end > 0 && (this.#text[end - 1] === '\n' || this.#text[end - 1] === '\r')) {
            end -= 1;
        }
        return lineStart(this.#text, end);
    }

    /** What a new setting of `section` writes between its key and its value. */
    #between(section: string | undefined): string {
        const chosen =
            this.#entries.findLast((entry) => this.#sectionOf(entry) === section) ??
            this.#entries.at(-1);
        const between = chosen === undefined ? '=' : this.#text.slice(chosen.keyEnd, chosen.raw);
        // A setting's that goes over a line end, as one after a last `\` does, is not copied.
        return breaks(between) ? '=' : between;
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

/** The section a header names, as Qt reads it: `undefined` for `General`, `General` for `%General`. */
function section(name: string): string | undefined {
    const lower = name.toLowerCase();
    if (lower === 'general') {
        return undefined;
    }
    return lower === '%general' ? name.slice(1) : unescapedKey(name);
}

/** A line as Qt reads one: where it starts, where it ends, and its first `=` outside quotes. */
interface Logical {
    readonly start: number;
    readonly end: number;
    readonly equals: number | undefined;
}

/**
 * The next line of `text` from `at` on, as `readIniLine` reads one: where it starts, where it ends,
 * before its line end or the `;` of a comment, and its first `=` outside quotes; `undefined` where
 * the text holds no more.
 */
function logical(text: string, at: number): Logical | undefined {
    let start = skipBlank(text, at);
    let quoted = false;
    let equals: number | undefined;
    let index = start;
    while (index < text.length) {
        const character = text[index++];
        if (character === '=' && !quoted && equals === undefined) {
            equals = index - 1;
        } else if (character === '\\') {
            // The character after a `\` is its, a line end among them, and `\r\n` and `\n\r` are
            // one line end.
            const escaped = text[index];
            index += escaped === undefined ? 0 : 1;
            const pair = `${escaped ?? ''}${text[index] ?? ''}`;
            index += pair === '\n\r' || pair === '\r\n' ? 1 : 0;
        } else if (character === '"') {
            quoted = !quoted;
        } else if (character === ';' && index === start + 1) {
            // A comment that starts a line takes the line, and the line after it is read in its
            // place.
            while (index < text.length && text[index] !== '\n' && text[index] !== '\r') {
                index += 1;
            }
            index = skipBlank(text, index);
            start = index;
        } else if ((character === '\n' || character === '\r' || character === ';') && !quoted) {
            // A line end ends a line outside quotes, and so does the `;` of a comment after it.
            index -= 1;
            break;
        }
    }
    return index > start ? { start, end: index, equals } : undefined;
}

function skipBlank(text: string, at: number): number {
    while (at < text.length && ' \t\n\r\v\f'.includes(text.charAt(at))) {
        at += 1;
    }
    return at;
}

/** Where the line `end` is on ends, past its line end. */
function afterLine(text: string, end: number): number {
    let at = end;
    while (at < text.length && text[at] !== '\n' && text[at] !== '\r') {
        at += 1;
    }
    if (at >= text.length) {
        return text.length;
    }
    return at + (text.startsWith('\r\n', at) ? 2 : 1);
}

function entry(
    text: string,
    start: number,
    end: number,
    equals: number,
    header: number | undefined,
): Entry | undefined {
    const before = text.slice(start, equals);
    const key = trimmed(before, BLANK);
    if (key === '') {
        return undefined;
    }
    const after = text.slice(equals + 1, end);
    const raw = equals + 1 + after.length - after.replace(/^[ \t]+/u, '').length;
    return {
        header,
        key: unescapedKey(key),
        value: unescaped(after),
        start: lineStart(text, start),
        keyEnd: start + trimmedEnd(before, BLANK).length,
        raw,
        rawEnd: Math.max(raw, equals + 1 + trimmedEnd(after, /[ \t]/u).length),
        end: afterLine(text, end),
    };
}

/**
 * The key path of the key `key` of `section`, as `get` of the path module reaches it: the section
 * and then the key's groups, or the key whole as one step where it is in no section, since a first
 * step of more is read as a section.
 */
function steps(section: string | undefined, key: string): string[] {
    return section === undefined ? [key] : [section, ...key.split('/')];
}
