// A form's fields: `application/x-www-form-urlencoded`, the body a form posts and the query a link
// writes as one, read as the WHATWG URL standard reads it, within bounds, each value held as a
// secret, as the Rust crate's `form` module reads it.
//
// The text is cut at each `&` and a field at its first `=`, a `+` is a space, each `%` and two
// hexadecimal digits is the byte they name and any other `%` is itself, and what is then no UTF-8
// is U+FFFD. A field without `=` has an empty value, and nothing between two `&` is no field. A
// field named twice is kept twice, in order, as a header sent twice is; where one value is asked
// for, a name given twice is refused, as which is meant cannot be told.

import { counts, utf8 } from '@nightworksio/lunarlight-shared';
import { Secret } from '@nightworksio/lunarlight-secret';

import { formFields } from './percent.ts';

/** The most bytes of a form that are read by default, as it is written: a mebibyte. */
export const FORM_BYTES: number = 1024 * 1024;

/** The most fields of a form that are read by default: a thousand, as servers commonly bound one. */
export const FORM_FIELDS = 1000;

/**
 * How much of a form is read: its bytes as written, and its fields, each part between two `&` that
 * is not empty. Each is checked before the work it bounds: the bytes before anything is decoded,
 * and the fields before any is, so a form of many empty fields costs no more than its bound.
 *
 * `new FormLimits()` gives a mebibyte and a thousand fields, and each method that sets a bound
 * answers new limits.
 */
export class FormLimits {
    readonly #bytes: number;
    readonly #fields: number;

    /**
     * At most `bytes` bytes of a form as it is written, and at most `fields` fields.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(bytes: number = FORM_BYTES, fields: number = FORM_FIELDS) {
        [this.#bytes, this.#fields] = counts(bytes, fields);
    }

    /**
     * The same limits, reading at most `bytes` bytes of a form as it is written.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): FormLimits {
        return new FormLimits(bytes, this.#fields);
    }

    /**
     * The same limits, reading at most `fields` fields.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    fields(fields: number): FormLimits {
        return new FormLimits(this.#bytes, fields);
    }

    /** The most bytes of a form that are read, as it is written. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most fields of a form that are read. */
    mostFields(): number {
        return this.#fields;
    }
}

/** Why a form, or one of its values, is not read, by its name in every language. */
export type FormKind = 'too_long' | 'too_many' | 'repeated';

const SAYS: Readonly<Record<FormKind, string>> = {
    too_long: 'the form is longer than is read',
    too_many: 'the form holds more fields than are read',
    repeated: 'more than one field has the name asked for, so which is meant cannot be told',
};

/** Why a form, or one of its values, is not read. It names no field and no value. */
export class FormError extends Error {
    override readonly name = 'FormError';
    /** The kind's name, the same in every language. */
    readonly kind: FormKind;

    /** @internal */
    constructor(kind: FormKind) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * The fields of a form, each a name and a value held as a {@link Secret}, in the order they were
 * written. What it holds is in a field of its own, which no inspection and no JSON reaches.
 */
export class Form {
    readonly #held: readonly (readonly [string, Secret])[];

    /** @internal */
    constructor(held: readonly (readonly [string, Secret])[] = []) {
        this.#held = held;
    }

    /**
     * The fields `written` holds, a form's body or a query, read as the WHATWG URL standard reads
     * `application/x-www-form-urlencoded` within `limits`.
     *
     * @throws {FormError} `too_long` where it is longer than {@link FormLimits.mostBytes}, before
     *   anything is read, and `too_many` where it holds more fields than
     *   {@link FormLimits.mostFields}, before any is decoded
     */
    static read(written: string | Uint8Array, limits: FormLimits = new FormLimits()): Form {
        const bytes = typeof written === 'string' ? utf8(written) : written;
        if (bytes.length > limits.mostBytes()) {
            throw new FormError('too_long');
        }
        let fields = 0;
        let start = 0;
        for (let at = 0; at <= bytes.length; at += 1) {
            if (at === bytes.length || bytes[at] === 0x26) {
                if (at > start) {
                    fields += 1;
                    if (fields > limits.mostFields()) {
                        throw new FormError('too_many');
                    }
                }
                start = at + 1;
            }
        }
        return new Form(
            formFields(bytes).map(([name, value]) => [name, Secret.of(value)] as const),
        );
    }

    /** Each field, its name and its value, in the order they were written. */
    fields(): (readonly [string, Secret])[] {
        return [...this.#held];
    }

    /** The value of each field named `name`, as it is written, in the order they were written. */
    all(name: string): Secret[] {
        return this.#held.filter(([given]) => given === name).map(([, value]) => value);
    }

    /**
     * The value of the field named `name`, or nothing where no field is.
     *
     * @throws {FormError} `repeated` where more than one field is named `name`: which is meant
     *   cannot be told
     */
    get(name: string): Secret | undefined {
        const values = this.all(name);
        if (values.length > 1) {
            throw new FormError('repeated');
        }
        return values[0];
    }

    /**
     * The first name, in the order written, that more than one field is named, or nothing where
     * each is named once: for a caller that refuses a form any field of which is given twice.
     */
    repeated(): string | undefined {
        return this.#held.find(([name], at) =>
            this.#held.slice(at + 1).some(([other]) => other === name),
        )?.[0];
    }
}
