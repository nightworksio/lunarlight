/** The parts of a URL or a reference, each where the text has it. */
export interface Parts {
    /** Before the first `:`. */
    readonly scheme: string | undefined;
    /** After `//` and up to the path. */
    readonly authority: string | undefined;
    /** Empty where the text has none. */
    readonly path: string;
    /** After `?`, without it. */
    readonly query: string | undefined;
    /** After `#`, without it. */
    readonly fragment: string | undefined;
}
/**
 * `text` parted into its scheme, authority, path, query and fragment. A scheme is the text before
 * a `:` that comes before any `/`, `?` or `#`, and is not empty.
 */
export declare function split(text: string): Parts;
/**
 * `reference` resolved against `base` (RFC 3986, section 5.2), or `undefined` where the base has
 * no scheme and so is no base. Nothing is decoded or put in lower case: the parts are joined as
 * they were written, the dot segments of the path taken out.
 */
export declare function resolve(base: string, reference: string): string | undefined;
