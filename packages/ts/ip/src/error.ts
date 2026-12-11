// Why a text is not an address or a range, by the name each reason has in every language, and the
// words the Rust crate says it in.

/** Why a text is not an address or a range. */
export type Reason = 'empty' | 'too_long' | 'zone' | 'address' | 'prefix' | 'host_bits';

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = [
    ['empty', 'the text is empty'],
    ['too_long', 'the text is longer than any address or range is written in'],
    ['zone', 'the address names a zone, which means nothing off this machine'],
    ['address', 'the text is not an IPv4 or IPv6 address as one is written'],
    [
        'prefix',
        "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one",
    ],
    ['host_bits', 'the range has a bit set past its prefix'],
];

/** What each reason says, by its name: every reason is one of {@link KINDS}. */
const WORDS = Object.fromEntries(KINDS) as Readonly<Record<Reason, string>>;

/** What `reason` says. */
export function says(reason: Reason): string {
    return WORDS[reason];
}

/**
 * Why a text is not an address or a range: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export class IpError extends Error {
    override readonly name = 'IpError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;

    /** @internal */
    constructor(kind: Reason) {
        super(says(kind));
        this.kind = kind;
    }
}
