// Why a text is not a size, by the name each reason has in every language, and the words the Rust
// crate says it in.

/** Why a text is not a size. */
export type Reason =
    | 'empty'
    | 'too_long'
    | 'number'
    | 'places'
    | 'partial_byte'
    | 'unit'
    | 'ambiguous'
    | 'too_large';

/** What each reason says, in the order the Rust crate declares them. */
const SAYS: Readonly<Record<Reason, string>> = {
    empty: 'the text holds no size',
    too_long: 'the text is longer than any size is written in',
    number: 'the number is not digits with at most one point between them',
    places: 'the number has more than 18 digits after its point',
    partial_byte: 'a count of bytes has no fraction',
    unit: 'the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB',
    ambiguous:
        'the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on',
    too_large: 'the size is more than 9223372036854775807 bytes',
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(SAYS) as [
    Reason,
    string,
][];

/**
 * Why a text is not a size: the kind of fault and nothing else, so it may be printed wherever the
 * text may not.
 */
export class UnitsError extends Error {
    override readonly name = 'UnitsError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * Where a unit there is not is a slip of a symbol, as `MBB` is of `MB`, that symbol. It is one of
     * the units' own symbols, so the error still holds nothing of the text.
     */
    readonly meant: string | undefined;

    /** @internal */
    constructor(kind: Reason, meant?: string) {
        super(meant === undefined ? SAYS[kind] : `${SAYS[kind]}${meantSays(meant)}`);
        this.kind = kind;
        this.meant = meant;
    }
}

/** What follows the words of `unit` where it names the symbol the unit most likely meant. */
export function meantSays(meant: string): string {
    return `; did you mean \`${meant}\`?`;
}
