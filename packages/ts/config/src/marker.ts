// A file that is wholly the caller's, marked so on its first line with the digest of the rest, as
// the Rust crate's `Marker` marks one.

import { cut, lineEnd, sha256, trimmedWhite, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';

import { ConfigError } from './error.ts';
import { breaks } from './lines.ts';

/**
 * Whose a file is, as its first line says: `ours`, with the rest of the file under the marked line,
 * `changed`, where the first line starts as the caller's does and the rest is not what its digest
 * says, or `unmarked`. The rest of a file of the caller's is held where no inspection shows it.
 */
export class Standing {
    /** `ours`, `changed` or `unmarked`. */
    readonly standing: 'ours' | 'changed' | 'unmarked';
    readonly #rest: string | undefined;

    /** @internal */
    constructor(standing: 'ours' | 'changed' | 'unmarked', rest?: string) {
        this.standing = standing;
        this.#rest = rest;
    }

    /** The rest of a file of the caller's, under the marked line; nothing for any other. */
    get rest(): string | undefined {
        return this.#rest;
    }
}

/**
 * The first line of a file the caller writes whole, which starts with its prefix, such as
 * `# app wrote this; sha256 `, and ends with the SHA-256 of the rest.
 *
 * The digest is computed one way in every language: the marked line is the file's first line, up to
 * and not including the first `\n`, a `\r` before which is part of the line end; the digest is
 * SHA-256 of every byte of UTF-8 after that `\n`, as they are, written as 64 lower-case hexadecimal
 * digits straight after the prefix, with nothing after them on the line.
 */
export class Marker {
    readonly prefix: string;

    /** @throws {ConfigError} `marks` where the prefix says nothing or holds a line end */
    constructor(prefix: string) {
        if (trimmedWhite(prefix) === '' || breaks(prefix)) {
            throw new ConfigError('marks');
        }
        this.prefix = prefix;
    }

    /** `rest` with the marked line before it, ended with the first line end of `rest`, or `\n`. */
    mark(rest: string): string {
        return this.prefix + digest(rest) + lineEnd(rest) + rest;
    }

    /** Whose `text` is. */
    check(text: string): Standing {
        const [line, rest] = cut(text, '\n') ?? [text, undefined];
        const first = line.endsWith('\r') ? line.slice(0, -1) : line;
        if (!first.startsWith(this.prefix)) {
            return new Standing('unmarked');
        }
        // A marked line is ended: one with nothing after it is no mark.
        const ours = rest !== undefined && first.slice(this.prefix.length) === digest(rest);
        return ours ? new Standing('ours', rest) : new Standing('changed');
    }
}

/** The SHA-256 of `rest`'s UTF-8, in lower-case hexadecimal. */
function digest(rest: string): string {
    return hex(sha256(utf8(rest)));
}
