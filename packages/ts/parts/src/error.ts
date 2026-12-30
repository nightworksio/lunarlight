// Why a list of rows or of tabs is refused, in the words of the Rust crate.

/** What is wrong with a list: it is empty, holds a key twice, or has too many rows. */
export type Kind = 'empty' | 'twice' | 'many';

const WORDS: Readonly<Record<Kind, string>> = {
    empty: 'the list has nothing in it',
    twice: 'a key is in the list twice',
    many: 'the list has more rows than are held',
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(WORDS) as Kind[];

/** What `kind` says, without where. */
export function says(kind: Kind): string {
    return WORDS[kind];
}

/** A list that is refused. It holds no key: one may be anything, a person's address among them. */
export class PartsError extends Error {
    override readonly name = 'PartsError';
    /** What is wrong, the same in every language. */
    readonly kind: Kind;
    /** The place of the second of two keys that are the same, from nought. */
    readonly at: number | undefined;

    /** @internal */
    constructor(kind: Kind, at?: number) {
        super(WORDS[kind] + (at === undefined ? '' : `, at ${at}`));
        this.kind = kind;
        this.at = at;
    }
}

/** The place of each of `keys`, refused where one is there twice. @internal */
export function placesOf(keys: readonly string[]): ReadonlyMap<string, number> {
    const places = new Map<string, number>();
    keys.forEach((key, at) => {
        if (places.has(key)) {
            throw new PartsError('twice', at);
        }
        places.set(key, at);
    });
    return places;
}
