// What a setting of an environment file says.

/**
 * What a setting of an environment file says, as Compose reads it.
 *
 * A reference the file holds is the operator's, and is kept as it is written: the expansion is
 * Compose's to do. {@link DotenvValue.refers} says whether there is one. A setting is often a
 * credential, so its text is held where no inspection or serialisation shows it.
 */
export class DotenvValue {
    /**
     * Whether Compose expands a reference in it: a `$` outside single quotes, not written `$$` or
     * `\$`, before `{`, a letter or `_`.
     */
    readonly refers: boolean;
    /**
     * Whether the file names the key alone, `KEY` on its line, so that Compose takes its value from
     * the environment it runs in, which this package does not see. Its text is then empty.
     */
    readonly inherits: boolean;
    readonly #text: string;

    /** @internal */
    constructor(text: string, refers: boolean, inherits = false) {
        this.#text = text;
        this.refers = refers;
        this.inherits = inherits;
    }

    /** The value, its quotes and escapes read, `$$` read as one `$`, and every reference as written. */
    get text(): string {
        return this.#text;
    }
}
