// Why a file is not read or not changed, and where.

import { numbered, utf8 } from '@nightworksio/lunarlight-bytes';
import type { YamlError } from '@nightworksio/lunarlight-yaml';

import type { PhpReason } from './php-scan.ts';

import {
    missingKey,
    TOML_FIXES,
    TOML_SAYS,
    tomlPath,
    tomlPlace,
    tomlReason,
    type TomlReason,
} from './toml.ts';

/**
 * Why a file is not read or not changed, by the name it has in every language: `too_large` and
 * `too_many_lines` for a file past its limits, `line_break`, `key`, `path`, `marks` and `body` for
 * what was asked, `nested` for a list within a list in an INI file, `unclosed` for a `.env` value a
 * quote left open would take, `yaml` for a YAML file the yaml package refuses, whose own kind the
 * error carries, and `toml` for a TOML reader's refusal, whose kind is the `TomlReason` its message
 * says, or for a TOML file `Toml` refuses as a TOML reader would. In a TOML file, at the first byte
 * that names what is in the way, `no_path` is a path that names no value, `mismatch` one that steps
 * into a value of another kind or sets an item of an array of tables, and `key_exists` a key added
 * to a table that has it; the same three in a PHP file, and `php` for a PHP file `Php` refuses, or a
 * value it refuses to write, whose own kind is its `PhpReason`.
 */
export type Reason =
    | 'too_large'
    | 'too_many_lines'
    | 'line_break'
    | 'key'
    | 'path'
    | 'no_path'
    | 'mismatch'
    | 'key_exists'
    | 'marks'
    | 'body'
    | 'nested'
    | 'unclosed'
    | 'yaml'
    | 'toml'
    | 'php';

/**
 * What each reason means, with the limit it went past where it has one. A refusal of the YAML or of
 * a TOML reader says what its own reason means.
 */
const SAYS: Readonly<
    Record<Exclude<Reason, 'yaml' | 'toml' | 'php'>, (limit: number | undefined) => string>
> = {
    too_large: (limit) => `the file is longer than ${numbered(Number(limit), 'byte', 'bytes')}`,
    too_many_lines: (limit) => `the file has more than ${numbered(Number(limit), 'line', 'lines')}`,
    line_break: () => 'what is written into one line holds a line end',
    key: () => 'the format cannot write the key or the section',
    path: () => 'the format cannot name the path',
    no_path: () => 'the path names no value',
    mismatch: () => 'the path steps into a value of another kind',
    key_exists: () => 'the table has that key already',
    marks: () => 'the marks could be read as each other or as nothing',
    body: () => "the region's body holds a line that starts as a mark",
    nested: () => 'a list within a list has no place in an INI file',
    unclosed: () => 'a quote nothing closes would take the value written',
};

/**
 * Why a file was not read or not changed, and, where the file is the reason, at which byte of its
 * UTF-8, on which line and in which column; and, where it is about one setting, the key path of
 * that setting. It never quotes the file or what was to be written: a file of settings holds
 * credentials, and an error is the thing most often printed. A config file is read by a person who
 * fixes it in an editor, so the line and the column are counted from one as the editor counts them,
 * the column in characters on the lines the format reads. The key path names a setting of the file,
 * so the message does not write it: the caller that shows it to the file's author asks for it, as
 * its steps or, with `withPath`, in the message.
 */
export class ConfigError extends Error {
    override readonly name = 'ConfigError';
    readonly reason: Reason;
    /**
     * Its reason's name, the word a vector expects, the same in every language. A refusal of the
     * YAML is named as the yaml package names it.
     */
    readonly kind: string;
    /** The byte it is at, where the file is the reason: where it passes a bound, or what YAML names. */
    readonly at: number | undefined;
    /** The line that byte is on, from 1. */
    readonly line: number | undefined;
    /**
     * The column that byte is in, from 1, in characters from the start of its line: a byte inside a
     * character is that character's, and a byte past the end of the file is where it ends.
     */
    readonly column: number | undefined;
    /**
     * The key path of the setting the error is about, as the steps `get` of the path module reaches
     * it by, where it is about one: the setting whose quote is open, or the key that was asked to be
     * set or reached. A key in a section of an INI file is its section and then its groups; a key
     * in no section is one step, which may hold `/`. A TOML file's holds the index of an item of an
     * array, from `0`, as a step.
     *
     * It is held in a private field behind this getter, so that printing the error, inspecting it
     * or writing it as JSON shows no key the file holds, as the Rust crate's `Debug` shows only how
     * many steps it has.
     */
    get path(): readonly string[] | undefined {
        return this.#path;
    }
    #path: readonly string[] | undefined;
    /** The bound the file passed, for `too_large` and `too_many_lines`. */
    readonly limit: number | undefined;
    /**
     * How to put it right, for the file's author to read beside the message: a TOML reader's
     * refusal and a program's of a setting carry their reason's. Nothing for any other error.
     */
    readonly fix: string | undefined;

    /** @internal `says` is what a refusal of the YAML or of a TOML reader means, which the others hold. */
    constructor(reason: Reason, place?: Place, path?: readonly string[], says?: string) {
        const said = says ?? SAYS[reason as Exclude<Reason, 'yaml' | 'toml' | 'php'>](place?.limit);
        super(place === undefined ? said : `line ${place.line}, column ${place.column}: ${said}`);
        this.reason = reason;
        this.kind = reason;
        this.at = place?.at;
        this.line = place?.line;
        this.column = place?.column;
        this.#path = path === undefined ? undefined : [...path];
        this.limit = place?.limit;
        this.fix = undefined;
    }

    /**
     * @internal The refusal of the YAML `text`, by the yaml package's reason, at its byte and line,
     * in the column of that byte on YAML's lines, which `\n`, `\r\n` and a lone `\r` end; about
     * the setting at `path` where the path is what it is about.
     */
    static yaml(error: YamlError, text: string, path?: readonly string[]): ConfigError {
        const column = columnOf(utf8(text), error.at, true);
        const place = { at: error.at, line: error.line, column };
        const refused = new ConfigError('yaml', place, path, yamlSays(error));
        Object.defineProperties(refused, { kind: { value: error.kind }, cause: { value: error } });
        return refused;
    }

    /**
     * A TOML reader's refusal of `text`, read at the byte its `span` starts at, a byte of `text`'s
     * UTF-8, into the line, the column and the key path of the setting there, and its `message` into
     * the `TomlReason` that is its kind, as the Rust crate's `Error::toml` reads one.
     *
     * The key path is the setting the byte is in, as a TOML reader reads the file up to it: the
     * table a header opens, and in a header's key the table that key names; a key and a value of a
     * line, through each array, by the item's index from `0`, and each inline table; and in what is
     * between them, the table or the array that holds it. A `missing_field` adds the key the message
     * names to the table's. A byte of the file's own table names no setting, and has no path; nor
     * does the empty span at the start of the file, which a reader gives that table.
     *
     * A refusal with no span has no place in the file, and no path. The message is read for its
     * reason alone and not kept: it may quote the file, and the caller holds it already. The
     * error carries the reason's fix.
     */
    static toml(
        text: string,
        span: { readonly start: number; readonly end: number } | undefined,
        message: string,
    ): ConfigError {
        const kind = tomlReason(message);
        const steps = span === undefined || span.end === 0 ? [] : tomlPath(text, span.start);
        const key = missingKey(message);
        if (span !== undefined && key !== undefined) {
            steps.push(key);
        }
        return told(kind, span === undefined ? undefined : placed(utf8(text), span.start), steps);
    }

    /**
     * A program's refusal of the setting at the key path `path` of the TOML `text`, by a check of
     * its own after the reader took it, read at the place the setting is written: its kind
     * `refused_setting`, about that setting, at the byte of `text`'s UTF-8, the line and the column
     * the Rust crate's `Error::toml_setting` places it at.
     *
     * The steps are those `path` holds, an item of an array its index from `0`, and the place is
     * the first byte that names the whole path, as `toml` reads that byte back into it: a key's
     * first byte, a quote where it is quoted, in a header, a line's dotted key or an inline table
     * alike; an item of an array its own first byte; and an entry of an array of tables,
     * `[[vendor]]`'s second as `vendor`, `1`, the key that names it in its header. A key written in
     * several places is at the first.
     *
     * A setting the file leaves out, which the program missed, is at the place of the deepest table
     * or array on its path the file writes, and one whose first step the file leaves out is at the
     * start of the file, where a TOML reader places the file's own table. The error names the path
     * whole either way. An empty path is the file's own table, at its start, and names no setting.
     */
    static tomlSetting(text: string, path: readonly string[]): ConfigError {
        return told('refused_setting', placed(utf8(text), tomlPlace(text, path)), path);
    }

    /**
     * @internal The refusal of the TOML `text` that `Toml` reads, for `kind`, at the byte `at` of
     * its UTF-8, about the setting there as {@link ConfigError.toml} names one.
     */
    static tomlRead(text: string, at: number, kind: TomlReason): ConfigError {
        return told(kind, placed(utf8(text), at), tomlPath(text, at));
    }

    /**
     * @internal An edit of a TOML file refused for `kind`, at `place`, about the setting at `steps`,
     * as `Toml` refuses a table that holds a key twice.
     */
    static tomlEdit(kind: TomlReason, place: Place, steps: readonly string[]): ConfigError {
        return told(kind, place, steps);
    }

    /**
     * @internal The refusal of a PHP file, or of a value to write into one, for `kind`, at `place`
     * where the file is the reason, about the setting at `path` where it is about one.
     */
    static php(kind: PhpReason, place?: Place, path?: readonly string[]): ConfigError {
        const refused = new ConfigError('php', place, path, PHP_SAYS[kind]);
        Object.defineProperty(refused, 'kind', { value: kind });
        return refused;
    }

    /**
     * The message with the key path of the setting it is about, for a caller that shows it to the
     * file's author: `line 3, column 5, setting server.port: …`, or `setting server.port: …` where no
     * place in the file is the reason. The path is written as `dotted` reads it back, a `.` or a `\`
     * within a step behind a `\`. An error about no one setting says what its own message says.
     */
    withPath(): string {
        if (this.path === undefined) {
            return this.message;
        }
        const dotted = this.path.map((step) => step.replace(/[.\\]/gu, String.raw`\$&`)).join('.');
        const setting = `setting ${dotted}`;
        if (this.line === undefined) {
            return `${setting}: ${this.message}`;
        }
        // A placed message is its place, then `: ` and what is wrong.
        const cut = this.message.indexOf(': ');
        return `${this.message.slice(0, cut)}, ${setting}${this.message.slice(cut)}`;
    }

    /**
     * @internal The same error, about the setting whose key path is `path`. It is asked only of a
     * refusal of a path, or of a YAML edit along one, each made naming no setting of its own: a
     * setting at its place, which names itself, is no such refusal.
     */
    about(path: readonly string[]): this {
        this.#path = [...path];
        return this;
    }
}

/**
 * A refusal of a TOML file for `kind`, at `place` where the file is the reason, about the setting
 * at `steps` where they name one, carrying the reason's fix.
 */
function told(kind: TomlReason, place: Place | undefined, steps: readonly string[]): ConfigError {
    const refused = new ConfigError(
        'toml',
        place,
        steps.length === 0 ? undefined : steps,
        TOML_SAYS[kind],
    );
    Object.defineProperties(refused, { kind: { value: kind }, fix: { value: TOML_FIXES[kind] } });
    return refused;
}

/** What each refusal of a PHP file says, as the Rust crate's `php::Reason` says it. */
const PHP_SAYS: Readonly<Record<PhpReason, string>> = {
    php: 'the file is not PHP as it is read here',
    php_too_deep: 'arrays are nested too deep',
    php_no_array: 'the file returns no array written in it',
    php_expression: 'an expression is kept, and never written',
};

/** What a refusal of the YAML says, without the line the yaml package's message starts with. */
function yamlSays(error: YamlError): string {
    return error.message.slice(`line ${error.line}: `.length);
}

/** @internal Where in a file an error is: its byte of UTF-8, its line and column, and the bound passed. */
export interface Place {
    readonly at: number;
    readonly line: number;
    readonly column: number;
    readonly limit?: number;
}

/**
 * @internal The place of byte `at` of `text`'s UTF-8: its line is one more than the `\n`s before
 * it, and its column one more than the characters between the last of them and it.
 */
export function placed(text: Uint8Array, at: number, limit?: number): Place {
    let line = 1;
    for (const byte of text.subarray(0, at)) {
        line += byte === 0x0a ? 1 : 0;
    }
    const column = columnOf(text, at, false);
    return limit === undefined ? { at, line, column } : { at, line, column, limit };
}

/**
 * The column of byte `at` of `text`, from 1, in characters on its line: lines end at `\n`, and,
 * where `everyCr`, at a lone `\r` too. A byte inside a character is that character's, and one past
 * the end is where the text ends.
 */
function columnOf(text: Uint8Array, at: number, everyCr: boolean): number {
    // `text` is UTF-8, whose first byte starts a character, and past its end is no byte.
    let end = Math.min(at, text.length);
    while (((text[end] ?? 0) & 0xc0) === 0x80) {
        end -= 1;
    }
    let start = end;
    for (; start > 0; start -= 1) {
        const before = text[start - 1];
        if (before === 0x0a || (everyCr && before === 0x0d && text[start] !== 0x0a)) {
            break;
        }
    }
    let column = 1;
    for (const byte of text.subarray(start, end)) {
        column += (byte & 0xc0) === 0x80 ? 0 : 1;
    }
    return column;
}
