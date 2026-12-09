// How much of a file is read.

import type { Options as YamlOptions } from '@nightworksio/lunarlight-yaml';

/** A mebibyte, the most bytes a file has by default. */
export const BYTES: number = 1024 * 1024;

/** The most lines a file has by default. */
export const LINES = 100_000;

/**
 * How much of a `.env` or an INI file is read, and what a YAML file is read within.
 *
 * A file another program owns is a stranger's text, and a reader keeps a record for each of its
 * lines, so both its bytes of UTF-8 and its lines are bounded, and each bound is checked before the
 * work it bounds is done. A file past either is refused whole, and so is an edit that would make
 * one. By default a mebibyte and a hundred thousand lines, and a YAML file within the yaml
 * package's own defaults.
 */
export interface Limits {
    readonly bytes?: number;
    readonly lines?: number;
    readonly yaml?: YamlOptions;
}
