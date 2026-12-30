// A value of a PHP file's array, as the Rust crate's `php::Value` is.

import { pairs } from '@nightworksio/lunarlight-shared';

/** The kinds of a {@link PhpValue}, by the names every language gives them. */
export type PhpKind = 'text' | 'array' | 'expression';

/**
 * A value of a PHP file's array: a string that says a text, an array of them, or any other
 * expression, which is kept as the file writes it and never written.
 *
 * A key of an array is `undefined` where PHP gives it one: read, where that key is not known before
 * the file runs, as after a spread; written, the element is written with no key. An array whose
 * keys are `0`, `1` and so on in order is written with none, as a list. A setting may be a
 * credential, so what it holds is kept where no inspection or serialisation shows it.
 */
export class PhpValue {
    /** `text`, `array` or `expression`. */
    readonly kind: PhpKind;
    /** What a text says; nothing for any other value. */
    readonly #text: string | undefined;
    readonly #entries: readonly (readonly [string | undefined, PhpValue])[];

    private constructor(
        kind: PhpKind,
        text: string | undefined,
        entries: readonly (readonly [string | undefined, PhpValue])[],
    ) {
        this.kind = kind;
        this.#text = text;
        this.#entries = entries;
    }

    /** A string, in single or in double quotes, that says `text`. */
    static text(text: string): PhpValue {
        return new PhpValue('text', text, []);
    }

    /** An array, each element with its key, in the order PHP holds them. */
    static array(entries: readonly (readonly [string | undefined, PhpValue])[]): PhpValue {
        return new PhpValue(
            'array',
            undefined,
            entries.map(([key, value]) => [key, value] as const),
        );
    }

    /** Any other expression, kept as the file writes it. */
    static expression(): PhpValue {
        return new PhpValue('expression', undefined, []);
    }

    /** What a text says; nothing for any other value. */
    said(): string | undefined {
        return this.#text;
    }

    /** An array's elements, each with its key; none for any other value. */
    entries(): [string | undefined, PhpValue][] {
        return pairs(this.#entries);
    }

    /** Whether the two say the same: of one kind, with the same text or the same elements. */
    equals(other: PhpValue): boolean {
        return JSON.stringify(this.#shape()) === JSON.stringify(other.#shape());
    }

    /** What the value holds, as nested lists, for {@link PhpValue.equals} to compare. */
    #shape(): unknown {
        return [
            this.kind,
            this.#text,
            // JSON writes a key that is not known as `null`, which no key that is a string is.
            this.#entries.map(([key, value]) => [key, value.#shape()]),
        ];
    }
}
