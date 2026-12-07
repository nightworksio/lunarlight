// A number exactly as it was written.
import { Decimal } from './decimal.ts';

/**
 * A number exactly as it was written, so that `1.0` stays `1.0` on its way through JavaScript: a
 * `number` would lose it, and a language may have another form of a word for 1.0 than for 1. It is
 * read as MF2 writes a number, so `-1.5` and `1e6` are numbers, and `01`, `.5` and `+1` are not.
 */
export class MessageNumber {
    readonly #decimal: Decimal;

    private constructor(decimal: Decimal) {
        this.#decimal = decimal;
    }

    /**
     * The number `text` writes.
     *
     * @throws RangeError where it is no number, or has more than 400 digits before or after its point
     */
    static of(text: string): MessageNumber {
        const decimal = Decimal.number(text);
        if (decimal === undefined) {
            throw new RangeError(`${text} is not a number`);
        }
        return new MessageNumber(decimal);
    }

    /** @internal A number the engine holds. */
    static decimal(decimal: Decimal): MessageNumber {
        return new MessageNumber(decimal.copy());
    }

    /** @internal The number, as the engine holds it. */
    own(): Decimal {
        return this.#decimal.copy();
    }

    /** The number, as it is written: `1e3` as `1000`. */
    toString(): string {
        return this.#decimal.toString();
    }

    toJSON(): string {
        return this.toString();
    }
}
