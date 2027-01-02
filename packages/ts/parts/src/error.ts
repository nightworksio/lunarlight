// Why a list of rows or of tabs is refused, in the words of the Rust crate.

import { KindedError, type Message, kindsOf, saysOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** What is wrong with a list: it is empty, holds a key twice, or has too many rows. */
export type Kind = 'empty' | 'twice' | 'many';

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    empty: messages.kindEmpty,
    twice: messages.kindTwice,
    many: messages.kindMany,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says, without where. */
export const says: (kind: Kind) => string = saysOf(SAID);

/** A list that is refused. It holds no key: one may be anything, a person's address among them. */
export class PartsError extends KindedError<Kind> {
    override readonly name = 'PartsError';
    /** The place of the second of two keys that are the same, from nought. */
    readonly at: number | undefined;

    /** @internal */
    constructor(kind: Kind, at?: number) {
        const what = SAID[kind]();
        super(kind, at === undefined ? what : messages.placed(what, at));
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
