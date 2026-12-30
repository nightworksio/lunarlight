// gettext's `Plural-Forms`.
import { debugQuoted, MOST_U64, utf8 } from '@nightworksio/lunarlight-shared';
import { Tag } from '@nightworksio/lunarlight-locale';

import { EVALUATED_DEPTH, MOST_FORMS, MOST_FORMS_BYTES, MOST_NODES, MOST_OPEN } from './bounds.ts';
import { Unevaluable } from './error.ts';
import { type FormMapping, Forms, u64 } from './forms.ts';

/**
 * gettext's `Plural-Forms`, the field of a PO file's header that says how many forms a message
 * has, and the C expression that says which of them goes with a count: read within bounds,
 * evaluated for a count as gettext does, and held against CLDR's categories.
 *
 * A count and the value of an expression are 64-bit unsigned numbers, as C's `unsigned long` is
 * where it has 64 bits: a `bigint`. `+`, `-` and `*` wrap around, so `n - 1` of 0 is the largest
 * one.
 */
export class PluralForms {
    /** The longest value that is read, in bytes. */
    static readonly MOST_BYTES: number = MOST_FORMS_BYTES;
    /** The most nodes an expression may have: each `n`, number and operator is one, and a parenthesis none. */
    static readonly MOST_NODES: number = MOST_NODES;
    /**
     * The most parentheses, `!` and `?` that may be open at once while an expression is read. A `(`
     * is open until its `)`, a `!` until its operand is read, and a `?` until its last branch is.
     */
    static readonly MOST_DEPTH: number = MOST_OPEN;
    /** The most forms there may be: one for each category of CLDR. */
    static readonly MOST_FORMS: number = MOST_FORMS;
    /** How deep a node may be and still be evaluated, the root being 1 deep: gettext's own limit. */
    static readonly EVALUATED_DEPTH: number = EVALUATED_DEPTH;

    readonly #forms: Forms;

    private constructor(forms: Forms) {
        this.#forms = forms;
    }

    /**
     * The value of a `Plural-Forms` field, such as `nplurals=2; plural=(n != 1);`.
     *
     * It has the fields `nplurals` and `plural`, in either order, each with a `;` after it, which
     * may be left out after the last. A field's name is followed by `=` at once: gettext would find
     * neither in `nplurals = 2`. Space and tab may stand anywhere else. `nplurals` is a decimal
     * number from 1 to {@link PluralForms.MOST_FORMS}.
     *
     * @throws {@link Unreadable} with the first thing that is wrong and its place
     */
    static parse(value: string): PluralForms {
        return new PluralForms(Forms.parse(utf8(value)));
    }

    /**
     * The `Plural-Forms` of a PO header, the `msgstr` of the entry with an empty `msgid` with its
     * escapes undone, one `Name: value` field to a line, its name matched without regard to case;
     * and nothing where it has none, in which case gettext takes `nplurals=2; plural=n != 1;`.
     *
     * @throws {@link Unreadable} where the field cannot be read or is there twice, with its place in the header
     */
    static fromHeader(header: string): PluralForms | undefined {
        const forms = Forms.fromHeader(utf8(header));
        return forms === undefined ? undefined : new PluralForms(forms);
    }

    /**
     * The count `count` is: a whole number from 0 to 18446744073709551615, or the text of one in
     * decimal digits alone.
     *
     * @throws RangeError where it is none
     */
    static count(count: bigint | string): bigint {
        let read: bigint | undefined;
        if (typeof count === 'bigint') {
            read = count >= 0n && count <= MOST_U64 ? count : undefined;
        } else {
            read = /^\d+$/.test(count) ? u64(count) : undefined;
        }
        if (read === undefined) {
            throw new RangeError(
                `${debugQuoted(String(count))} is no count: a count is a whole number from 0 to 18446744073709551615, in decimal`,
            );
        }
        return read;
    }

    /** How many forms a message has: its `msgstr[0]` to `msgstr[n - 1]`. */
    get nplurals(): number {
        return this.#forms.nplurals;
    }

    /**
     * The value of the expression for `count`. `||`, `&&` and a choice evaluate only what they
     * need, as in C.
     *
     * @throws RangeError where `count` is no count
     * @throws {@link Unevaluable} for a division or a remainder by zero, and a node more than
     *   {@link PluralForms.EVALUATED_DEPTH} deep, where they are reached
     */
    evaluate(count: bigint | string): bigint {
        const value = this.#forms.evaluate(PluralForms.count(count));
        if (typeof value === 'string') {
            throw new Unevaluable(value);
        }
        return value;
    }

    /**
     * The form gettext takes for `count`: the value of the expression, or the first form where it
     * has none or the value is not below {@link PluralForms.nplurals}.
     *
     * @throws RangeError where `count` is no count
     */
    form(count: bigint | string): number {
        return this.#forms.form(PluralForms.count(count));
    }

    /**
     * How the forms go with the cardinal categories CLDR gives `locale`: `forms`, the categories of
     * each form; `names`, the category that names each form, or `null`; `findings`, where the
     * header and CLDR disagree, each with its `kind` and what it is about; and `agrees`, whether
     * there is none.
     *
     * The findings are `unevaluable`, with the first count and why, `out_of_range`, with the first
     * count and its value, `unused_form` with the form, `shared_form` with the form and its
     * categories, and `split_category` with the category and its forms, in that order.
     *
     * @throws TagError where `locale` is no language tag
     */
    categories(locale: string): FormMapping {
        return this.#forms.categories(Tag.parse(locale));
    }

    /** The field as it is written back: `nplurals=N; plural=EXPR;`, with the parentheses C needs and no others. */
    toString(): string {
        return this.#forms.toString();
    }
}
