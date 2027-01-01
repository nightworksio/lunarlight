// What a path of steps names in a file, and how one that names nothing is refused.
import { wellFormed } from '@nightworksio/lunarlight-shared';

import { MOST_DEPTH, type Walk } from './document.ts';
import { TomlError } from './error.ts';
import type { TomlValue } from './value.ts';

/**
 * The kinds a path is refused as where it names nothing, and where it steps into a value of
 * another kind.
 */
export type Missed = readonly ['no_path' | 'no_source', 'mismatch' | 'source_mismatch'];

/** Those of a path of this file. */
export const PATH: Missed = ['no_path', 'mismatch'];

/** Those of a path of the file a section is spliced from, whose place is in that file's text. */
export const SOURCE: Missed = ['no_source', 'source_mismatch'];

/**
 * The steps of `path` as the file's UTF-8 holds them: half a character, which a string of
 * JavaScript may hold and no UTF-8 can, as U+FFFD.
 */
export function sound(path: readonly string[]): string[] {
    return path.map((step) => wellFormed(step));
}

/**
 * The node `walk` stops at: the one it found, the table that lacks the key, or the value or array
 * the path cannot go past.
 */
export function reached(walk: Walk): number {
    if ('found' in walk) {
        return walk.found;
    }
    return 'missing' in walk ? walk.missing : walk.blocked;
}

/**
 * Refuses `value`, to be written at `path`, where its lists and tables nest more than `MOST_DEPTH`
 * deep, a list or a table in no other one deep.
 *
 * No file holds such a value where it can be read back: a TOML reader refuses arrays and inline
 * tables nested so, and `Toml.get` answers nothing for tables nested so however they are
 * written. Checking it for a key written twice, writing it and comparing it with the value there
 * take a call for each level, so a value deep enough would use up the stack first. It is refused as
 * the reader refuses what it would make, at no place, as the value is the reason and not the file.
 * @throws {TomlError} `too_deep`
 */
export function shallow(path: readonly string[], value: TomlValue): void {
    if (value.nestedPast(MOST_DEPTH)) {
        throw new TomlError('too_deep', undefined, path);
    }
}
