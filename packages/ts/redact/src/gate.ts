// The gate a text passes before anyone is handed it, and the proof that it did.
//
// A redactor removes what it knows, and what it does not know stays. So a text that must not hold a
// secret is checked once more, for the secrets the caller holds, before it is written. The gate
// shares no code with the redactor: a fault in what removes a secret must not also hide it. And it
// reads a text in each of the ways {@link Gate} names, one within another.

import { utf8 } from '@nightworksio/lunarlight-shared';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { isBlank } from './bytes.ts';
import { type Finds, Layers } from './layers.ts';
import type { Redactor } from './redactor.ts';
import { gateOf } from './wasm.ts';

export { MOST_LAYERS } from './layers.ts';

/** The one way to a {@link Checked}, which the gate holds and nothing else is handed. */
const PASSED: unique symbol = Symbol('checked');

/**
 * What looks for known secrets.
 *
 * It reads a text as it is, and as these write one, each of them as many as {@link MOST_LAYERS} deep:
 *
 * - JSON, a URL, a form, and XML and HTML;
 * - Base64 in either alphabet and hexadecimal, broken in lines or not, and the lines indented or not;
 * - quoted-printable, as a mail writes it;
 * - UTF-16 in either order, as PowerShell's `-EncodedCommand` holds it in Base64, where three of its
 *   characters in a row are of Latin.
 *
 * In each it looks for a secret broken over lines too, at a blank of its own or within a word, with or
 * without blanks before and after each break, and an escape may be broken so as well.
 *
 * Another encoding, such as Base32, is not read, and a secret it was not given it does not find: it
 * answers for the secrets it holds. And whether a break is a fold or of what is written is settled
 * once for a whole reading, for a choice at each would cost twice as much for each: where one text
 * needs both, a secret in it may be missed.
 *
 * A secret of fewer than six signs stands across the lines of a text by chance. So in a text of which
 * no more than escapes were read it is looked for with a break at a blank of its own, and within a word
 * only with each break taken alike: that a text passes proves less for such a secret, as it may be
 * there folded.
 *
 * Nothing about it shows a secret: what it holds is in fields of its own, which no inspection and
 * no JSON reaches.
 *
 * Where the wasm module is in use, the module's gate reads a text, and the package's own code reads
 * none. The proof that a text was checked is made here either way.
 */
export class Gate {
    /** What reads a text: the module's gate, or the package's own. */
    readonly #reads: Finds;

    /**
     * A gate for `secrets`. A blank one is left out: it is in every text.
     *
     * @throws A `RuleError` of kind `known` where the module reads a text and the secrets are
     * too many, or too long, for it to look for at once.
     */
    constructor(secrets: readonly Secret[]) {
        const values = secrets.map((secret) => secret.expose()).filter((value) => !isBlank(value));
        this.#reads = gateOf(values) ?? new Layers(values);
    }

    /**
     * Whether `text` holds a secret, however it is written in it.
     *
     * That it holds none proves less for a secret of fewer than six signs, as {@link Gate} says.
     *
     * Its caller bounds the text: the time it takes grows with the length, and a text made for it has
     * up to some nine hundred times its bytes read, where an ordinary one has a few times. That is some
     * seconds for 32 KiB of it where no wasm module reads. Up to sixteen times its length is held
     * meanwhile.
     */
    finds(text: string | Uint8Array): boolean {
        return this.#reads.finds(typeof text === 'string' ? utf8(text) : text);
    }

    /**
     * `text`, as checked: the proof that the gate found no secret in it.
     *
     * @throws {@link Leak} where it holds one, which says nothing of which or where.
     */
    check(text: string): Checked {
        if (this.finds(text)) {
            throw new Leak();
        }
        return new Checked(PASSED, text);
    }

    /**
     * `text` as `redactor` writes it, and then checked: what a caller that writes a text where
     * others read it does.
     *
     * @throws {@link Leak} where the redactor left a secret in it.
     */
    redacted(redactor: Redactor, text: string): Checked {
        return this.check(redactor.text(text));
    }
}

/**
 * A text the {@link Gate} found no secret in.
 *
 * Only a gate makes one, so a type that holds its texts as `Checked` holds nothing that was not
 * checked. Its string and its JSON are the text.
 */
export class Checked {
    /** The text. */
    readonly text: string;

    /** @throws TypeError unless a gate makes it. */
    constructor(passed: typeof PASSED, text: string) {
        if (passed !== PASSED) {
            throw new TypeError('only a gate makes a checked text');
        }
        this.text = text;
    }

    /** The text. */
    toString(): string {
        return this.text;
    }

    /** The text. */
    toJSON(): string {
        return this.text;
    }
}

/**
 * Why a text is not {@link Checked}: the gate found a secret in it.
 *
 * It says neither which nor where, so that passing it on tells nobody what the secret is.
 */
export class Leak extends Error {
    override readonly name = 'Leak';
    /** The name it has in every language. */
    readonly kind = 'leak';

    constructor() {
        super('the text holds a known secret');
    }
}
