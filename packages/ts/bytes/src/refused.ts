/**
 * A reader's refusal of a text at a byte of it: the kind, by the name it has in every language, the
 * sentence that says why with the byte after it, and the byte, counted from 0 in the text's UTF-8,
 * and never the text, which may hold a credential. Each package's error extends it, with the name
 * of its own class and the kinds it names.
 */
export class RefusedAt<K extends string> extends Error {
    /** The kind's name, the same in every language. */
    readonly kind: K;
    /** The byte of the text the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;

    /** The refusal of the kind `kind`, said by `says`, at the byte `at`. */
    constructor(kind: K, says: string, at: number) {
        super(`${says}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}
