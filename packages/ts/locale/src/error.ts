const LONGEST = 128;

const SAID = {
    too_long: (): string => `the language tag is longer than ${LONGEST} bytes`,
    not_utf8: (): string => 'the language tag is not UTF-8',
    malformed: (subtag: string): string =>
        `${JSON.stringify(subtag)} cannot be where it is in a language tag`,
    repeated: (subtag: string): string => `${JSON.stringify(subtag)} is in the language tag twice`,
    unregistered: (subtag: string): string =>
        `${JSON.stringify(subtag)} is not in the registry of language subtags`,
    unspellable: (part: string): string =>
        `${JSON.stringify(part)} cannot be said both in a language tag and in that spelling`,
    no_likely_subtags: (language: string): string =>
        `no script or region is known to be likely for ${JSON.stringify(language)}`,
} as const;

/** The kind of a {@link TagError}: the name it has in every language. */
export type Kind = keyof typeof SAID;

/**
 * Why a text is not a language tag, or not one that can be used.
 *
 * It may hold a part of the text, which can be anything: the message quotes it.
 */
export class TagError extends Error {
    override readonly name = 'TagError';
    readonly kind: Kind;
    /**
     * The subtag: the one that cannot be where it is, which is empty where two hyphens meet; the
     * variant or the letter of the extension that is there twice; or the one that is not in the
     * registry. Empty for a tag that is too long. For a `Spelling` that cannot say a part,
     * that part, as the side it was found on writes it: `euro` of `de_DE@euro`. For a language
     * CLDR knows nothing of, that language.
     */
    readonly subtag: string;

    constructor(kind: Kind, subtag = '') {
        super(SAID[kind](subtag));
        this.kind = kind;
        this.subtag = subtag;
    }
}

/** The longest tag that is read, in bytes. The RFC sets no limit, and a tag often comes from a stranger. */
export { LONGEST };

/** Whether `text` is longer than {@link LONGEST} in UTF-8, as the Rust crate counts it. */
export function tooLong(text: string): boolean {
    return new TextEncoder().encode(text).length > LONGEST;
}

const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/**
 * The text of a tag handed over as bytes. The length is checked first, so a stranger's long run of
 * bytes is refused before any of it is decoded.
 *
 * @throws {@link TagError} of kind `too_long` for more than {@link LONGEST} bytes, and `not_utf8`
 *   for bytes that are not UTF-8.
 */
export function textOf(bytes: Uint8Array): string {
    if (bytes.length > LONGEST) {
        throw new TagError('too_long');
    }
    const text = utf8OrNothing(bytes);
    if (text === undefined) {
        throw new TagError('not_utf8');
    }
    return text;
}

/** `bytes` as UTF-8, or nothing where they are not. */
export function utf8OrNothing(bytes: Uint8Array): string | undefined {
    try {
        return utf8.decode(bytes);
    } catch {
        return undefined;
    }
}
