// Why a file is not read or not changed, and where.

import {
    columnOf,
    dotted,
    lineAt,
    type Placed as Place,
    utf8,
} from '@nightworksio/lunarlight-shared';
import type { JsonError } from '@nightworksio/lunarlight-json';
import {
    KindedError,
    Message,
    type Says,
    type Sentence,
    joined,
    messageOf,
    refused,
} from '@nightworksio/lunarlight-said';
import { TomlError } from '@nightworksio/lunarlight-toml';
import type { YamlError } from '@nightworksio/lunarlight-yaml';

import * as messages from './messages.ts';
import type { PhpReason } from './php-scan.ts';
import { XML_SAID, type XmlReason } from './xml-reason.ts';

/**
 * Why a file is not read or not changed, by the name it has in every language: `too_large`,
 * `too_many_lines` and `too_deep` for a file of any format past its bytes, its lines or its depth,
 * or an edit that would make one, whichever format's reader found it; `line_break`, `key`, `path`,
 * `marks` and `body` for what was asked, `nested` for a list within a list in an INI file,
 * `unclosed` for a `.env` value a quote left open would take, `yaml` for a YAML file the yaml
 * package refuses, whose own kind the error carries, and `toml` for a TOML file, or an edit of one,
 * the toml package refuses, whose own name the error carries: a path that names nothing in it, or
 * what a TOML reader or the program refuses it for. In a PHP file, at the first byte of what is in the way,
 * `no_path` is a path that names no value, `mismatch` one that steps into a value that is no
 * array, and `key_exists` a key added to an array that has it; `no_path` and `key_exists` in a
 * `.env` and an INI file too; and `php` for a PHP file `Php` refuses, or a value it refuses to
 * write, whose own kind is its `PhpReason`. `json` is a JSON file, or an edit of one, the json package
 * refuses, whose own kind the error carries, and `xml` an XML file, or a value for one, whose own
 * kind is its `XmlReason`; there `no_path` is a root element of another name or an index no element
 * has, `mismatch` an element added beside words, `key` a step that is no name, and `not_scalar`, in
 * JSON too, a value to write over that holds more than one.
 */
export type Reason =
    | 'too_large'
    | 'too_many_lines'
    | 'too_deep'
    | 'line_break'
    | 'key'
    | 'path'
    | 'no_path'
    | 'mismatch'
    | 'not_scalar'
    | 'key_exists'
    | 'marks'
    | 'body'
    | 'nested'
    | 'unclosed'
    | 'yaml'
    | 'toml'
    | 'php'
    | 'json'
    | 'xml';

/** The reasons whose own kinds say what they mean. */
type Named = 'yaml' | 'toml' | 'php' | 'json' | 'xml';

/**
 * What each reason means, with the limit it went past where it has one. A refusal of the YAML, the
 * TOML, the PHP, the JSON or the XML says what its own kind means.
 */
const SAID: Readonly<Record<Exclude<Reason, Named>, (limit: number) => Message>> = {
    too_large: refused.fileTooLong,
    too_many_lines: messages.kindTooManyLines,
    too_deep: messages.kindTooDeep,
    line_break: messages.kindLineBreak,
    key: messages.kindKey,
    path: messages.kindPath,
    no_path: messages.kindNoPath,
    mismatch: messages.kindMismatch,
    not_scalar: messages.kindNotScalar,
    key_exists: messages.kindKeyExists,
    marks: messages.kindMarks,
    body: messages.kindBody,
    nested: messages.kindNested,
    unclosed: messages.kindUnclosed,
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
export class ConfigError extends KindedError<string> {
    override readonly name = 'ConfigError';
    readonly reason: Reason;
    /**
     * Its reason's name, the word a vector expects, the same in every language. A refusal of the
     * YAML is named as the yaml package names it, and one of the TOML or the JSON as its package does.
     */
    declare readonly kind: string;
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
    /** The bound the file passed, for `too_large`, `too_many_lines` and `too_deep`. */
    readonly limit: number | undefined;
    /**
     * How to put it right, for the file's author to read beside the message: a TOML reader's
     * refusal and a program's of a setting carry their reason's. Nothing for any other error. It is
     * a sentence, whose `english` is its text and whose `said` is what another language says it by.
     */
    readonly fix: Sentence | undefined;
    /** What is wrong, without its place. */
    readonly #fault: Message;

    /**
     * @internal `named` is what a refusal of a {@link Named} reason says, which the others hold, and
     * `limit` the bound passed where the place does not hold it.
     */
    constructor(
        reason: Reason,
        place?: Place,
        path?: readonly string[],
        named?: Message,
        limit: number | undefined = place?.limit,
    ) {
        const fault = named ?? SAID[reason as Exclude<Reason, Named>](limit ?? 0);
        const message =
            place === undefined ? fault : joined.atLine(place.line, place.column, fault);
        super(reason, message);
        this.#fault = fault;
        this.reason = reason;
        this.at = place?.at;
        this.line = place?.line;
        this.column = place?.column;
        this.#path = path === undefined ? undefined : [...path];
        this.limit = limit;
        this.fix = undefined;
    }

    /**
     * Whether the file, or what was to be written into it, passed a bound that the caller may
     * raise, rather than being wrong: its bytes, its lines or its depth, or a bound of YAML's own on
     * how many values it holds and how long they say it is.
     */
    isBound(): boolean {
        // No other reason is of a kind of these names.
        return BOUNDS.has(this.reason) || YAML_BOUNDS.has(this.kind);
    }

    /**
     * @internal The refusal of a file of any format past `limit`, its bytes, its lines or its
     * depth, at `place` where the file is the reason, about the setting at `path` where it is about
     * one.
     */
    static bound(
        reason: Bound,
        limit: number,
        place?: Place,
        path?: readonly string[],
    ): ConfigError {
        return new ConfigError(reason, place, path, undefined, limit);
    }

    /**
     * @internal The refusal of the YAML or the JSON `text`, by its package's reason, at its byte and
     * line, in the column of that byte on the lines both have, which `\n`, `\r\n` and a lone `\r` end.
     */
    static read(reason: 'yaml' | 'json', error: YamlError | JsonError, text: string): ConfigError {
        const column = columnOf(utf8(text), error.at, true);
        const place = { at: error.at, line: error.line, column };
        // A YAML text past its bytes or its depth is past a bound every format has, as a JSON text
        // is, which is refused for it before.
        if (error.kind === 'too_large' || error.kind === 'too_deep') {
            const refused = ConfigError.bound(
                error.kind,
                Number((error as YamlError).limit),
                place,
            );
            Object.defineProperty(refused, 'cause', { value: error });
            return refused;
        }
        const refused = new ConfigError(reason, place, undefined, faultOf(error));
        Object.defineProperties(refused, { kind: { value: error.kind }, cause: { value: error } });
        return refused;
    }

    /**
     * @internal The refusal of the edit of the JSON `text` at `path` for `reason`, at the byte `at`,
     * on the lines JSON has.
     */
    static json(
        reason: 'not_scalar',
        text: string,
        at: number,
        path: readonly string[],
    ): ConfigError {
        const bytes = utf8(text);
        const place = { at, line: lineAt(bytes, at), column: columnOf(bytes, at, true) };
        return new ConfigError(reason, place, path);
    }

    /**
     * A refusal of the toml package, a file's or an edit's, as this package's error: its name, its
     * place, the key path of its setting, the bound it passed and its fix as that package says
     * them, and the refusal itself its `cause`. So a caller that edits files of several formats
     * holds one kind of error.
     */
    static fromToml(error: TomlError): ConfigError {
        const { at, line, column } = error;
        // Each is there where the others are.
        const place =
            line === undefined ? undefined : { at: Number(at), line, column: Number(column) };
        if (BOUNDS.has(error.kind)) {
            const bound = error.kind as Bound;
            const refused = ConfigError.bound(bound, Number(error.limit), place, error.path);
            Object.defineProperty(refused, 'cause', { value: error });
            return refused;
        }
        const refused = new ConfigError('toml', place, error.path, faultOf(error));
        Object.defineProperties(refused, {
            kind: { value: error.kind },
            limit: { value: error.limit },
            fix: { value: error.fix },
            cause: { value: error },
        });
        return refused;
    }

    /**
     * A TOML reader's refusal of `text`, read at the byte its `span` starts at, a byte of `text`'s
     * UTF-8, into the line, the column and the key path of the setting there, and its `message` into
     * the `TomlReason` that is its kind, as the toml package's `TomlError.refused` reads one. A
     * refusal with no span has no place in the file, and no path. The message is read for its
     * reason alone and not kept: it may quote the file, and the caller holds it already. The error
     * carries the reason's fix.
     *
     * So a program that reads its settings from TOML says where they are wrong as this package says
     * it of the files it edits, in one error.
     */
    static toml(
        text: string,
        span: { readonly start: number; readonly end: number } | undefined,
        message: string,
    ): ConfigError {
        return ConfigError.fromToml(TomlError.refused(text, span, message));
    }

    /**
     * A program's refusal of the setting at the key path `path` of the TOML `text`, by a check of
     * its own after the reader took it, read at the place the setting is written, as the toml
     * package's `TomlError.setting` places one: its kind `refused_setting`, about that setting, at
     * the first byte that names its whole path, or the deepest table or array on its path the file
     * writes where it leaves the setting out.
     */
    static tomlSetting(text: string, path: readonly string[]): ConfigError {
        return ConfigError.fromToml(TomlError.setting(text, path));
    }

    /**
     * @internal The refusal of a PHP file, or of a value to write into one, for `kind`, at `place`
     * where the file is the reason, about the setting at `path` where it is about one.
     */
    static php(kind: PhpReason, place?: Place, path?: readonly string[]): ConfigError {
        const refused = new ConfigError('php', place, path, PHP_SAID[kind]());
        Object.defineProperty(refused, 'kind', { value: kind });
        return refused;
    }

    /**
     * @internal The refusal of an XML file, or of a value to write into one, for `kind`, at `place`
     * where the file is the reason, about the setting at `path` where it is about one.
     */
    static xml(kind: XmlReason, place?: Place, path?: readonly string[]): ConfigError {
        const refused = new ConfigError('xml', place, path, XML_SAID[kind]());
        Object.defineProperty(refused, 'kind', { value: kind });
        return refused;
    }

    /**
     * The message with the key path of the setting it is about, for a caller that shows it to the
     * file's author: `line 3, column 5, setting server.port: …`, or `setting server.port: …` where no
     * place in the file is the reason. The path is written as `dotted` reads it back, a `.` or a `\`
     * within a step behind a `\`. An error about no one setting says what its own message says.
     */
    withPath(): Message {
        if (this.#path === undefined) {
            return messageOf(this);
        }
        const path = dotted(this.#path);
        return this.line === undefined
            ? messages.setting(path, this.#fault)
            : messages.placedSetting(this.line, Number(this.column), path, this.#fault);
    }

    /**
     * @internal The same error, about the setting whose key path is `path`. It is asked only of a
     * refusal of a path, or of an edit along one, which names no setting of its own or this one: a
     * setting at its place, which names itself, is no such refusal.
     */
    about(path: readonly string[]): this {
        this.#path = [...path];
        return this;
    }
}

/** The bounds of a file of any format, which a caller may raise. */
type Bound = 'too_large' | 'too_many_lines' | 'too_deep';

/** The reasons that are bounds, which the toml package names its own as. */
const BOUNDS: ReadonlySet<string> = new Set<Bound>(['too_large', 'too_many_lines', 'too_deep']);

/** The bounds YAML alone has, on how many values a text holds and how long they say it is. */
const YAML_BOUNDS: ReadonlySet<string> = new Set(['too_many', 'too_long']);

/** What each refusal of a PHP file says, as the Rust crate's `php::Reason` says it. */
const PHP_SAID: Readonly<Record<PhpReason, () => Message>> = {
    php: messages.phpRefused,
    php_no_array: messages.phpNoArray,
    php_expression: messages.phpExpression,
};

/** What is wrong, as the package of a format says it within the place it gives. */
function faultOf(error: Error & Says): Message {
    // A line and a column are said by said's sentence, which names what is wrong `what`.
    const named = error.said.id === 'said.joined.at_line' ? 'what' : 'fault';
    const within = error.said.given.find(({ name }) => name === named)?.argument;
    if (within?.kind !== 'said') {
        return messageOf(error);
    }
    // The message is its place, then `: ` and what is wrong.
    const fault = error.message.slice(error.message.indexOf(': ') + 2);
    return new Message(within.value.id, fault, within.value.given);
}
