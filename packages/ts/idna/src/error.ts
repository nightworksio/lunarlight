// Why UTS #46 refuses a name, by the name each kind has in every language, and the words the Rust
// crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a name is refused: the first rule one of its labels breaks. `disallowed` is a character no
 * label may hold, `punycode` an `xn--` label that writes no label in Punycode, `hyphen` a hyphen
 * where none may be or, where that is not checked, a label that starts with `xn--` once it is read,
 * `mark` a label that begins with a combining mark, `normalization` one not in Normalization Form
 * C, `joiner` a joiner its rule does not take, `bidi` a name written right to left that breaks the
 * Bidi rule, `std3` ASCII that STD3 does not take, `length` a name or label of a length DNS does
 * not take, and `too_long` a label of more than {@link MOST_LABEL_CHARACTERS} characters.
 */
export type Kind =
    | 'disallowed'
    | 'punycode'
    | 'hyphen'
    | 'mark'
    | 'normalization'
    | 'joiner'
    | 'bidi'
    | 'std3'
    | 'length'
    | 'too_long';

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    disallowed: messages.nameDisallowed,
    punycode: messages.namePunycode,
    hyphen: messages.nameHyphen,
    mark: messages.nameMark,
    normalization: messages.nameNormalization,
    joiner: messages.nameJoiner,
    bidi: messages.nameBidi,
    std3: messages.nameStd3,
    length: messages.nameLength,
    too_long: messages.nameTooLong,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Why UTS #46 refuses a name: the kind of refusal and nothing else, so it may be printed wherever
 * the name may not.
 */
export class IdnaError extends Error implements Says {
    override readonly name = 'IdnaError';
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
