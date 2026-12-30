// Why a text is not a size, by the name each kind has in every language, and the words the Rust
// crate says it in.

import { KindedError, type Message, kindsOf, saysOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a text is not a size. */
export type Kind =
    | 'empty'
    | 'too_long'
    | 'number'
    | 'places'
    | 'partial_byte'
    | 'unit'
    | 'ambiguous'
    | 'too_large';

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    empty: messages.sizeEmpty,
    too_long: messages.sizeTooLong,
    number: messages.sizeNumber,
    places: messages.sizePlaces,
    partial_byte: messages.sizePartialByte,
    unit: messages.sizeUnit,
    ambiguous: messages.sizeAmbiguous,
    too_large: messages.sizeTooLarge,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says, without the symbol it may have meant. */
export const says: (kind: Kind) => string = saysOf(SAID);

/**
 * Why a text is not a size: the kind of fault and nothing else, so it may be printed wherever the
 * text may not.
 */
export class UnitsError extends KindedError<Kind> {
    override readonly name = 'UnitsError';
    /**
     * Where a unit there is not is a slip of a symbol, as `MBB` is of `MB`, that symbol. It is one of
     * the units' own symbols, so the error still holds nothing of the text.
     */
    readonly meant: string | undefined;

    /** @internal */
    constructor(kind: Kind, meant?: string) {
        const what = SAID[kind]();
        const message = meant === undefined ? what : messages.meant(what, meant);
        super(kind, message);
        this.meant = meant;
    }
}

/** What follows the words of `unit` where it names the symbol the unit most likely meant. */
export function meantSays(meant: string): string {
    const what = messages.sizeUnit();
    return messages.meant(what, meant).english.slice(what.english.length);
}
