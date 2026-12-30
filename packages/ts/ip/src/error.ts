// Why a text is not an address or a range, by the name each kind has in every language, and the
// words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a text is not an address or a range. */
export type Kind = 'empty' | 'too_long' | 'zone' | 'address' | 'prefix' | 'host_bits';

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    empty: messages.empty,
    too_long: messages.tooLong,
    zone: messages.zone,
    address: messages.address,
    prefix: messages.prefix,
    host_bits: messages.hostBits,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Why a text is not an address or a range: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export class IpError extends Error implements Says {
    override readonly name = 'IpError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language. */
    readonly kind: Kind;

    /** @internal */
    constructor(kind: Kind) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}
