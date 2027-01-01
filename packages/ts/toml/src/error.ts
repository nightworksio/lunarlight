// Why a TOML file is not read or not changed, and where.

import {
    KindedError,
    type Message,
    type Said,
    type Sentence,
    joined,
    messageOf,
    refused,
} from '@nightworksio/lunarlight-said';
import { type Placed, dotted, placed, utf8 } from '@nightworksio/lunarlight-shared';

import { MOST_DEPTH } from './document.ts';
import * as messages from './messages.ts';
import {
    missingKey,
    TOML_FIXES,
    tomlPath,
    tomlPlace,
    tomlReason,
    type TomlReason,
} from './place.ts';

/**
 * Why a TOML file is not read or not changed, as the Rust crate's `Kind` names it: `too_large` and
 * `too_many_lines` for a file past its limits; `too_deep` for lists and tables nested more than
 * `MOST_DEPTH` deep, in the file at the bracket or brace one level too deep, or in a value to
 * write at no place; `no_path` for a path that names no value,
 * `mismatch` for one that steps into a value of another kind or sets an item of an array of
 * tables, and `key_exists` for a key added to a table that has it, each at the first byte that
 * names what is in the way; `no_source` and `source_mismatch` for a path of the file a section is
 * spliced from, as `no_path` and `mismatch` are for one of this file, at a byte of that file's
 * text, so that a caller knows which of the two to open; and `refused` for what a TOML reader or
 * the program refuses the file for, whose own name is its `TomlReason`.
 */
export type Kind =
    | 'too_large'
    | 'too_many_lines'
    | 'too_deep'
    | 'no_path'
    | 'mismatch'
    | 'key_exists'
    | 'no_source'
    | 'source_mismatch'
    | 'refused';

/** The name of a refusal, the same in every language: its kind's, or its reason's for `refused`. */
export type Name = Exclude<Kind, 'refused'> | TomlReason;

/** What each kind says, with the limit it went past where it has one. */
const SAID: Readonly<Record<Name, (limit: number) => Message>> = {
    too_large: refused.fileTooLong,
    too_many_lines: messages.kindTooManyLines,
    too_deep: () => messages.kindTooDeep(MOST_DEPTH),
    no_path: () => messages.kindNoPath(),
    mismatch: () => messages.kindMismatch(),
    key_exists: () => messages.kindKeyExists(),
    no_source: () => messages.kindNoSource(),
    source_mismatch: () => messages.kindSourceMismatch(),
    toml: () => messages.reasonToml(),
    refused_setting: () => messages.reasonRefusedSetting(),
    duplicate_key: () => messages.reasonDuplicateKey(),
    unknown_field: () => messages.reasonUnknownField(),
    missing_field: () => messages.reasonMissingField(),
    duplicate_field: () => messages.reasonDuplicateField(),
    invalid_type: () => messages.reasonInvalidType(),
    invalid_value: () => messages.reasonInvalidValue(),
    invalid_length: () => messages.reasonInvalidLength(),
    unknown_variant: () => messages.reasonUnknownVariant(),
};

/** Whether `name` is a reason a TOML reader or the program refuses a file for. */
function reasoned(name: Name): name is TomlReason {
    return Object.hasOwn(TOML_FIXES, name);
}

/**
 * Why a TOML file was not read or not changed, and, where the file is the reason, at which byte of
 * its UTF-8, on which line and in which column; and, where it is about one setting, the key path of
 * that setting. It never quotes the file or what was to be written: a file of settings holds
 * credentials, and an error is the thing most often printed. A file of settings is read by a person
 * who fixes it in an editor, so the line and the column are counted from one as the editor counts
 * them, the column in characters, on lines that end at `\n`. The key path names a setting of the
 * file, so the message does not write it: the caller that shows it to the file's author asks for
 * it, as its steps or, with `withPath`, in the message.
 */
export class TomlError extends KindedError<Name> {
    override readonly name = 'TomlError';
    /** Why, as the Rust crate's `Error::reason` says it. */
    readonly reason: Kind;
    /**
     * Its name, the word a vector expects, the same in every language: its reason's, or, for
     * `refused`, the name of what a TOML reader or the program refuses it for.
     */
    declare readonly kind: Name;
    /** The byte it is at, where the file is the reason. */
    readonly at: number | undefined;
    /** The line that byte is on, from 1. */
    readonly line: number | undefined;
    /**
     * The column that byte is in, from 1, in characters from the start of its line: a byte inside a
     * character is that character's, and a byte past the end of the file is where it ends.
     */
    readonly column: number | undefined;
    /**
     * The key path of the setting the error is about, where it is about one: each step a key of a
     * table, or the index of an item of an array, from `0`.
     *
     * It is held in a private field behind this getter, so that printing the error, inspecting it
     * or writing it as JSON shows no key the file holds, as the Rust crate's `Debug` shows only how
     * many steps it has.
     */
    get path(): readonly string[] | undefined {
        return this.#path;
    }
    readonly #path: readonly string[] | undefined;
    readonly #place: Placed | undefined;
    /** The bound the file passed, for `too_large` and `too_many_lines`, and `MOST_DEPTH` for `too_deep`. */
    readonly limit: number | undefined;
    /** What it says, in no language: its key path is in none of it. */
    declare readonly said: Said;
    /**
     * How to put it right, for the file's author to read beside the message: a TOML reader's
     * refusal and a program's of a setting carry their reason's. Nothing for any other error. It is
     * a sentence, whose `english` is its text and whose `said` is what another language says it by.
     */
    readonly fix: Sentence | undefined;

    /**
     * @internal The refusal named `name`, at `place` where the file is the reason, about the setting
     * at `path` where its steps name one.
     */
    constructor(name: Name, place?: Placed, path: readonly string[] = []) {
        const reader = reasoned(name);
        const fault = SAID[name](place?.limit ?? 0);
        const message =
            place === undefined ? fault : joined.atLine(place.line, place.column, fault);
        super(name, message);
        this.reason = reader ? 'refused' : name;
        this.at = place?.at;
        this.line = place?.line;
        this.column = place?.column;
        this.#path = path.length === 0 ? undefined : [...path];
        this.#place = place;
        this.limit = name === 'too_deep' ? MOST_DEPTH : place?.limit;
        this.fix = reader ? TOML_FIXES[name]() : undefined;
    }

    /**
     * A TOML reader's refusal of `text`, read at the byte its `span` starts at, a byte of `text`'s
     * UTF-8, into the line, the column and the key path of the setting there, and its `message` into
     * the `TomlReason` that names it, as the Rust crate's `Error::refused` reads one.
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
    static refused(
        text: string,
        span: { readonly start: number; readonly end: number } | undefined,
        message: string,
    ): TomlError {
        const steps = span === undefined || span.end === 0 ? [] : tomlPath(text, span.start);
        const key = missingKey(message);
        if (span !== undefined && key !== undefined) {
            steps.push(key);
        }
        const place = span === undefined ? undefined : placed(utf8(text), span.start);
        return new TomlError(tomlReason(message), place, steps);
    }

    /**
     * A program's refusal of the setting at the key path `path` of the TOML `text`, by a check of
     * its own after the reader took it, read at the place the setting is written: named
     * `refused_setting`, about that setting, at the byte of `text`'s UTF-8, the line and the column
     * the Rust crate's `Error::setting` places it at.
     *
     * The steps are those `path` holds, an item of an array its index from `0`, and the place is
     * the first byte that names the whole path, as `refused` reads that byte back into it: a key's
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
    static setting(text: string, path: readonly string[]): TomlError {
        return new TomlError('refused_setting', placed(utf8(text), tomlPlace(text, path)), path);
    }

    /**
     * @internal The refusal of the TOML `text` a file is read from, named `name`, at the byte `at`
     * of its UTF-8, about the setting there as {@link TomlError.refused} names one.
     */
    static read(text: string, at: number, name: TomlReason | 'too_deep'): TomlError {
        return new TomlError(name, placed(utf8(text), at), tomlPath(text, at));
    }

    /**
     * The message with the key path of the setting it is about, for a caller that shows it to the
     * file's author: `line 3, column 5, setting server.port: …`, or `setting server.port: …` where no
     * place in the file is the reason. The path is written as a dotted path is read back, a `.` or a
     * `\` within a step behind a `\`. An error about no one setting says what its own message says.
     */
    withPath(): Message {
        if (this.#path === undefined) {
            return messageOf(this);
        }
        const place = this.#place;
        const fault = SAID[this.kind](place?.limit ?? 0);
        const path = dotted(this.#path);
        return place === undefined
            ? messages.setting(path, fault)
            : messages.placedSetting(place.line, place.column, path, fault);
    }
}
