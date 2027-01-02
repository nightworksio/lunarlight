// How much of a file is read.

import { counts } from '@nightworksio/lunarlight-shared';
import { Options as YamlOptions } from '@nightworksio/lunarlight-yaml';

/** A mebibyte, the most bytes a file has by default. */
export const BYTES: number = 1024 * 1024;

/** The most lines a file has by default. */
export const LINES = 100_000;

/**
 * How much of a file of any format is read, a YAML file's bytes and lines too before it is read,
 * and what a YAML file is then read within.
 *
 * A file another program owns is a stranger's text, and a reader keeps a record for each of its
 * lines, so both its bytes of UTF-8 and its lines are bounded, and each bound is checked before the
 * work it bounds is done. A file past either is refused whole, and so is an edit that would make
 * one. By default a mebibyte and a hundred thousand lines, and a YAML file within the yaml
 * package's own defaults.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #lines: number;
    readonly #yaml: YamlOptions;

    /**
     * At most `bytes` bytes of UTF-8 and at most `lines` lines, and a YAML file read within `yaml`.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(
        bytes: number = BYTES,
        lines: number = LINES,
        yaml: YamlOptions = new YamlOptions(),
    ) {
        [this.#bytes, this.#lines] = counts(bytes, lines);
        this.#yaml = yaml;
    }

    /**
     * The same limits, reading at most `bytes` bytes of UTF-8 of a file.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#lines, this.#yaml);
    }

    /**
     * The same limits, reading at most `lines` lines of a file. A file that ends in a line end has
     * as many lines as line ends; one that does not has one more.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lines(lines: number): Limits {
        return new Limits(this.#bytes, lines, this.#yaml);
    }

    /**
     * The same limits, reading a YAML file within `yaml` in place of the yaml package's defaults:
     * its own bounds, which count what its aliases expand to.
     */
    yaml(yaml: YamlOptions): Limits {
        return new Limits(this.#bytes, this.#lines, yaml);
    }

    /** The most bytes of UTF-8 of a file that are read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most lines of a file that are read. */
    mostLines(): number {
        return this.#lines;
    }

    /** What a YAML file is read within. */
    yamlOptions(): YamlOptions {
        return this.#yaml;
    }
}
