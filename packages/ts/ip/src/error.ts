// Why a text is not an address or a range, by the name each kind has in every language, and the
// words the Rust crate says it in.

import { KindedError, type Message, kindsOf, saysOf } from '@nightworksio/lunarlight-said';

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
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says. */
export const says: (kind: Kind) => string = saysOf(SAID);

/**
 * Why a text is not an address or a range: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export class IpError extends KindedError<Kind> {
    override readonly name = 'IpError';

    /** @internal */
    constructor(kind: Kind) {
        super(kind, SAID[kind]());
    }
}
