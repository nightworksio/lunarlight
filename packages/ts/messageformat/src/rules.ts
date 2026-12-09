// The plural rules of a locale.
import { Tag } from '@nightworksio/lunarlight-locale';

import { Decimal } from './decimal.ts';
import { given } from './function.ts';
import type { MessageNumber } from './number.ts';
import { type Category, Plural, type Samples } from './plural.ts';

/**
 * The plural rules of a locale, CLDR's: cardinal (`1 file`) or ordinal (`1st`). A language CLDR
 * has no rules for has `other` alone.
 */
export class PluralRules {
    readonly #rules: Plural;

    private constructor(rules: Plural) {
        this.#rules = rules;
    }

    /**
     * The rules by which `locale` counts.
     *
     * @throws TagError where `locale` is no language tag
     */
    static cardinal(locale: string): PluralRules {
        return new PluralRules(Plural.cardinal(Tag.parse(locale)));
    }

    /**
     * The rules by which `locale` orders.
     *
     * @throws TagError where `locale` is no language tag
     */
    static ordinal(locale: string): PluralRules {
        return new PluralRules(Plural.ordinal(Tag.parse(locale)));
    }

    /**
     * The category of `number`, such as `one` or `other`. A string is read as MF2 writes a number,
     * so `1.0` is not `1`.
     *
     * @throws RangeError where `number` is none
     */
    category(number: number | bigint | string | MessageNumber): Category {
        const value = given(number);
        const read = typeof value === 'string' ? Decimal.number(value) : value;
        if (read === undefined) {
            throw new RangeError(`${String(value)} is not a number`);
        }
        if (!(read instanceof Decimal)) {
            throw new TypeError('a number was expected');
        }
        return this.#rules.category(read);
    }

    /**
     * Its categories, each with the first number it is for, in the order of CLDR: zero, one, two,
     * few, many and other. One that is for fractions alone has a fraction there.
     */
    categories(): [Category, string][] {
        return this.#rules.categories();
    }

    /**
     * Its categories, each with CLDR's samples of the numbers it is for, in the order of CLDR, so
     * that an editor can show them beside the field of each: `one` in Russian is for 1, 21, 31 and
     * more, and `few` for 2 to 4, 22 to 24 and more. Each kind has at most 8, in CLDR's order; one
     * CLDR writes with an exponent, as `1c6`, is left out, since a number of a message has none.
     */
    samples(): [Category, Samples][] {
        return this.#rules.samples();
    }
}
