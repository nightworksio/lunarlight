// An INI file, read and written as Qt's settings read and write it, without disturbing it, as the
// Rust crate's `Ini` does after Qt 6's `qsettings.cpp`.

import {
    byteRanges,
    cut,
    lineEnd,
    lower,
    placed,
    trimmed,
    trimmedEnd,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { without } from '@nightworksio/lunarlight-lines';

import { ConfigError } from './error.ts';
import { Limits } from './limits.ts';
import { breaks, lineStart, linesOf } from './lines.ts';
import { escaped, escapedKey, IniValue, unescaped, unescapedKey } from './qt.ts';

/** What Qt trims from a key and a section's name: ASCII's white space and a vertical tab. */
const BLANK = ' \t\n\v\f\r';

/** A section's header: its name, `undefined` for `General`, and where the line after it starts. */
interface Header {
    readonly name: string | undefined;
    readonly end: number;
}

/** One setting, and where it is written. */
interface Entry {
    /** The index of the header it stands under, or -1 before the first. */
    readonly header: number;
    readonly key: string;
    readonly value: IniValue;
    /** Where the line it starts on starts. */
    readonly start: number;
    /** Where its key starts. */
    readonly name: number;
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
 *
 * An edit reads the whole file again, within its limits, so that the place of everything after it
 * is right. Each takes as long as `read` does, however little it changes.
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
                // A header nothing closes is named by the rest of its line.
                const inside = body.slice(1);
                const [named] = cut(inside, ']') ?? [inside];
                const name = trimmed(named, BLANK);
                this.#headers.push({ name: section(name), end: afterLine(text, end) });
                continue;
            }
            const header = this.#headers.length - 1;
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
     * Sets `key` in `section`, or in no section, which the file sets, to `value`, written as Qt
     * writes it: its value is rewritten, the white space after the `=` and a comment after it kept;
     * where it is set more than once, the last, which Qt reads.
     *
     * @throws {ConfigError} `key` for an empty key or section, `no_path` for a key the section does
     * not set, `nested` for a list within a list, `unclosed` where a line before it runs on through
     * an open quote or a last `\` and would take the value as its own, and the bounds of the limits
     * it was read within over the file it would make
     */
    set(section: string | undefined, key: string, value: IniValue): void {
        const entry = this.#found(section, key);
        const written = escapedOf(value, section, key);
        const text = this.#text;
        const changed = text.slice(0, entry.raw) + written + text.slice(entry.rawEnd);
        this.#written(section, key, changed);
    }

    /**
     * Sets `key` in `section` as {@link Ini.set} does, and adds it where the file does not set it,
     * as {@link Ini.insert} adds it.
     *
     * @throws {ConfigError} as {@link Ini.set}, but for `no_path`
     */
    put(section: string | undefined, key: string, value: IniValue): void {
        if (this.#last(section, key) === undefined) {
            this.insert(section, key, value);
        } else {
            this.set(section, key, value);
        }
    }

    /**
     * Adds `key`, which `section` does not set, with `value`. A new key goes after the last setting
     * of the last header of its section, or straight after that header, with the `=` and its
     * spacing as the setting before it writes them; a key in no section after the last such key, or
     * before the first section; a new section at the end, after a blank line.
     *
     * @throws {ConfigError} as {@link Ini.set}, but for `no_path`, and `key_exists` where `section`
     * sets `key`, at the key it sets last
     */
    insert(section: string | undefined, key: string, value: IniValue): void {
        const asked = checked(section, key);
        const entry = this.#last(section, key);
        if (entry !== undefined) {
            throw this.#exists(entry, asked);
        }
        const written = escapedOf(value, section, key);
        this.#written(section, key, this.#added(section, escapedKey(key), written));
    }

    /**
     * Makes the file `changed`, in which `key` of `section` was written: where what is written
     * reads back as what Qt reads of it, unless a line before it went on over its own line end and
     * took it in.
     */
    #written(section: string | undefined, key: string, changed: string): void {
        const text = this.#text;
        const read = new Ini(changed, this.#limits);
        const back = read.get(section, key);
        // What is written reads back as itself, unless a line before takes its line in, where its
        // key is no key of its own.
        if (back === undefined) {
            const start = this.#taking();
            const taking = utf8(text.slice(0, start)).length;
            // The line that would take it in is a setting's, or a header's or a comment's, which
            // is no setting's. A logical line starts past the blanks before it, where a key does.
            const setting = this.#entries.find((entry) => entry.name === start);
            const path =
                setting === undefined ? undefined : steps(this.#sectionOf(setting), setting.key);
            throw new ConfigError('unclosed', placed(utf8(text), taking), path);
        }
        this.#become(read);
    }

    /**
     * Where the line that would take in what is written starts: the last line of the file. What is
     * written goes after the end of a line, and a line runs on over that end only where the file
     * ends there.
     */
    #taking(): number {
        let last = 0;
        for (
            let line = logical(this.#text, 0);
            line !== undefined;
            line = logical(this.#text, line.end)
        ) {
            last = line.start;
        }
        return last;
    }

    /**
     * Takes out every line that sets `key` in `section`, so that no value a later one hid comes
     * back, and keeps the lines around them.
     *
     * @throws {ConfigError} `key` for an empty key or section, and `no_path` where `section` does
     * not set `key`
     */
    remove(section: string | undefined, key: string): void {
        this.#found(section, key);
        const lines = this.#of(section, key);
        const spans = lines.map((entry): [number, number] => [entry.start, entry.end]);
        const left = without(this.#text, byteRanges(this.#text, spans), 'newline');
        this.#become(new Ini(left, this.#limits));
    }

    /**
     * Gives every line that sets `key` in `section` the key `to`, written as Qt writes a key, and
     * changes nothing else.
     *
     * @throws {ConfigError} `key` for an empty key or section, `no_path` where `section` does not
     * set `key`, and `key_exists` where it sets `to`, at the key it sets last
     */
    rename(section: string | undefined, key: string, to: string): void {
        const asked = checked(section, to);
        this.#found(section, key);
        const other = this.#last(section, to);
        if (key === to) {
            return;
        }
        if (other !== undefined) {
            throw this.#exists(other, asked);
        }
        const written = escapedKey(to);
        let text = this.#text;
        for (const entry of this.#of(section, key).reverse()) {
            text = text.slice(0, entry.name) + written + text.slice(entry.keyEnd);
        }
        this.#become(new Ini(text, this.#limits));
    }

    /** The last setting of `key` in `section`. @throws {ConfigError} `key` or `no_path` */
    #found(section: string | undefined, key: string): Entry {
        const asked = checked(section, key);
        const entry = this.#last(section, key);
        if (entry === undefined) {
            throw new ConfigError('no_path', undefined, asked);
        }
        return entry;
    }

    /** The refusal of adding the key `asked` names, which `entry` sets. */
    #exists(entry: Entry, asked: readonly string[]): ConfigError {
        const text = this.#text;
        return new ConfigError(
            'key_exists',
            placed(utf8(text), utf8(text.slice(0, entry.name)).length),
            asked,
        );
    }

    /** Every setting of `key` in `section`, in the order the file has them. */
    #of(section: string | undefined, key: string): Entry[] {
        return this.#entries.filter(
            (entry) => entry.key === key && this.#sectionOf(entry) === section,
        );
    }

    #become(read: Ini): void {
        this.#text = read.#text;
        this.#headers = read.#headers;
        this.#entries = read.#entries;
    }

    /**
     * The text with the key written `key` set to `written` in `section`, which does not set it.
     */
    #added(section: string | undefined, key: string, written: string): string {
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
            const header = lower(name) === 'general' ? `%${name}` : name;
            at = text.length;
            line = `${gap}[${header}]${end}${line}`;
        } else {
            const [header, held] = last;
            at = this.#entries
                .filter((entry) => entry.header === header)
                .reduce((most, entry) => Math.max(most, entry.end), held.end);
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
        return lineStart(this.#text, trimmedEnd(this.#text.slice(0, first.end), '\r\n').length);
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
        return this.#headers[entry.header]?.name;
    }

    #last(section: string | undefined, key: string): Entry | undefined {
        return this.#entries.findLast(
            (entry) => entry.key === key && this.#sectionOf(entry) === section,
        );
    }
}

/** The section a header names, as Qt reads it: `undefined` for `General`, `General` for `%General`. */
function section(name: string): string | undefined {
    const folded = lower(name);
    if (folded === 'general') {
        return undefined;
    }
    return folded === '%general' ? name.slice(1) : unescapedKey(name);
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
    for (let character = text[index]; character !== undefined; character = text[index]) {
        index += 1;
        if (character === '=' && !quoted && equals === undefined) {
            equals = index - 1;
        } else if (character === '\\') {
            index = pastEscaped(text, index);
        } else if (character === '"') {
            quoted = !quoted;
        } else if (character === ';' && index === start + 1) {
            // A comment that starts a line takes the line, and the line after it is read in its
            // place.
            index = skipBlank(text, lineStop(text, index));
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
    // Past the end is no character, which is no blank. `\t` to `\r` are the tab, the line feed, the
    // vertical tab, the form feed and the carriage return.
    while (/[\t-\r ]/u.test(text.charAt(at))) {
        at += 1;
    }
    return at;
}

/**
 * Where the text goes on after the `\` before `at`: past the character after it, which is its, a
 * line end among them, and `\r\n` and `\n\r` are one line end.
 */
function pastEscaped(text: string, at: number): number {
    const pair = text.slice(at, at + 2);
    // A `\` that ends the text escapes nothing, and the text goes on nowhere past its end.
    return Math.min(at + (pair === '\n\r' || pair === '\r\n' ? 2 : 1), text.length);
}

/** Where the line `at` is on stops, before its line end or at the end of the text. */
function lineStop(text: string, at: number): number {
    return at + text.slice(at).search(/[\n\r]|$/u);
}

/** Where the line `end` is on ends, past its line end. */
function afterLine(text: string, end: number): number {
    const at = lineStop(text, end);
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
    header: number,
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
        name: start + trimmedEnd(before, BLANK).length - key.length,
        keyEnd: start + trimmedEnd(before, BLANK).length,
        raw,
        rawEnd: Math.max(raw, equals + 1 + trimmedEnd(after, ' \t').length),
        end: afterLine(text, end),
    };
}

/** The key path of `key` in `section`. @throws {ConfigError} `key` where either is empty */
function checked(section: string | undefined, key: string): string[] {
    const asked = steps(section, key);
    if (key === '' || section === '') {
        throw new ConfigError('key', undefined, asked);
    }
    return asked;
}

/** `value` as Qt writes it. @throws {ConfigError} `nested` for a list within a list */
function escapedOf(value: IniValue, section: string | undefined, key: string): string {
    const written = escaped(value);
    if (written === undefined) {
        throw new ConfigError('nested', undefined, steps(section, key));
    }
    return written;
}

/**
 * The key path of the key `key` of `section`, as `get` of the path module reaches it: the section
 * and then the key's groups, or the key whole as one step where it is in no section, since a first
 * step of more is read as a section.
 */
function steps(section: string | undefined, key: string): string[] {
    return section === undefined ? [key] : [section, ...key.split('/')];
}
