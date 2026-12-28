// Why a text is not an address or a range, by the name each reason has in every language, and the
// words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a text is not an address or a range. */
export type Reason = 'empty' | 'too_long' | 'zone' | 'address' | 'prefix' | 'host_bits';

/** What each reason says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    empty: messages.empty,
    too_long: messages.tooLong,
    zone: messages.zone,
    address: messages.address,
    prefix: messages.prefix,
    host_bits: messages.hostBits,
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = (Object.keys(SAID) as Reason[]).map(
    (kind) => [kind, SAID[kind]().english],
);

/** What `reason` says. */
export function says(reason: Reason): string {
    return SAID[reason]().english;
}

/**
 * Why a text is not an address or a range: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export class IpError extends Error implements Says {
    override readonly name = 'IpError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The reason's name, the same in every language. */
    readonly kind: Reason;

    /** @internal */
    constructor(kind: Reason) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}
