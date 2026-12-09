// Why a file is not read or not changed, and where.

import type { YamlError } from '@nightworksio/lunarlight-yaml';

/**
 * Why a file is not read or not changed, by the name it has in every language: `too_large` and
 * `too_many_lines` for a file past its limits, `line_break`, `key`, `path`, `marks` and `body` for
 * what was asked, `nested` for a list within a list in an INI file, `unclosed` for a `.env` value a
 * quote left open would take, and `yaml` for a YAML file the yaml package refuses, whose own kind
 * the error carries.
 */
export type Reason =
    | 'too_large'
    | 'too_many_lines'
    | 'line_break'
    | 'key'
    | 'path'
    | 'marks'
    | 'body'
    | 'nested'
    | 'unclosed'
    | 'yaml';

/** What each reason means, with the limit it went past where it has one. */
const SAYS: Readonly<Record<Reason, (limit: number | undefined) => string>> = {
    too_large: (limit) => `the file is longer than ${limit} bytes`,
    too_many_lines: (limit) => `the file has more than ${limit} lines`,
    line_break: () => 'what is written into one line holds a line end',
    key: () => 'the format cannot write the key or the section',
    path: () => 'the format cannot name the path',
    marks: () => 'the marks could be read as each other or as nothing',
    body: () => "the region's body holds a line that starts as a mark",
    nested: () => 'a list within a list has no place in an INI file',
    unclosed: () => 'a quote nothing closes would take the value written',
    yaml: () => 'the YAML is refused',
};

/**
 * Why a file was not read or not changed, and, where the file is the reason, at which byte of its
 * UTF-8 and on which line. It never quotes the file or what was to be written: a file of settings
 * holds credentials, and an error is the thing most often printed.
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
    /** The bound the file passed, for `too_large` and `too_many_lines`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(reason: Reason, place?: Place) {
        const says = SAYS[reason](place?.limit);
        super(place === undefined ? says : `line ${place.line}: ${says}`);
        this.reason = reason;
        this.kind = reason;
        this.at = place?.at;
        this.line = place?.line;
        this.limit = place?.limit;
    }

    /** @internal The refusal of the YAML, by the yaml package's reason, at its byte and line. */
    static yaml(error: YamlError): ConfigError {
        const refused = new ConfigError('yaml');
        Object.defineProperties(refused, {
            kind: { value: error.kind },
            at: { value: error.at },
            line: { value: error.line },
            message: { value: error.message },
            cause: { value: error },
        });
        return refused;
    }
}

/** @internal Where in a file an error is: its byte of UTF-8, its line, and the bound passed. */
export interface Place {
    readonly at: number;
    readonly line: number;
    readonly limit?: number;
}

/**
 * @internal The place of byte `at` of `text`'s UTF-8: its line is one more than the `\n`s before
 * it.
 */
export function placed(text: Uint8Array, at: number, limit?: number): Place {
    let line = 1;
    for (const byte of text.subarray(0, at)) {
        line += byte === 0x0a ? 1 : 0;
    }
    return limit === undefined ? { at, line } : { at, line, limit };
}
