// Why a shortcut, or a list of them, is refused, by the name each kind has in every language, and
// the words the Rust crate says it in.

/** What is wrong with a shortcut, or with a list of them. */
export type Kind =
    | 'empty'
    | 'long'
    | 'modifier'
    | 'key'
    | 'shifted'
    | 'many'
    | 'scope'
    | 'twice'
    | 'clash'
    | 'system'
    | 'assistive'
    | 'browser'
    | 'character';

const WORDS: Readonly<Record<Kind, string>> = {
    empty: 'it has no keys',
    long: 'its sequence is longer than is waited for',
    modifier: 'it names a modifier there is not, or one twice',
    key: 'it names a key no shortcut is matched by',
    shifted: 'it asks for Shift beside a symbol, which says that itself',
    many: 'the list is longer than is taken',
    scope: 'its scope is not listed once',
    twice: 'what it does is listed already',
    clash: "its keys clash with another's in its scope",
    system: 'the system or the browser keeps its keys for itself',
    assistive: 'a screen reader keeps its keys',
    browser: 'a browser uses its keys, and it does not say it takes them over',
    character: 'it is made of characters alone, and does not say how a person is spared it',
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(WORDS) as Kind[];

/** What `kind` says, without where. */
export function says(kind: Kind): string {
    return WORDS[kind];
}

/** A shortcut that is refused: why, and which of the list it is. */
export class ShortcutError extends Error {
    override readonly name = 'ShortcutError';
    /** What is wrong, the same in every language. */
    readonly kind: Kind;
    /** The place in the list of the shortcut it is about, from nought, where it is about one. */
    readonly at: number | undefined;
    /** The place in the list of the shortcut it clashes with, or that does the same. */
    readonly with: number | undefined;

    /** @internal */
    constructor(kind: Kind, at?: number, other?: number) {
        super(
            (at === undefined ? '' : `shortcut ${at}: `) +
                WORDS[kind] +
                (other === undefined ? '' : `, at ${other}`),
        );
        this.kind = kind;
        this.at = at;
        this.with = other;
    }
}
