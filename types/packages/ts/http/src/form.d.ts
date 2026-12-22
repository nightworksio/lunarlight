import { Secret } from '../../secret/src/index.ts';
/** The most bytes of a form that are read by default, as it is written: a mebibyte. */
export declare const FORM_BYTES: number;
/** The most fields of a form that are read by default: a thousand, as servers commonly bound one. */
export declare const FORM_FIELDS = 1000;
/**
 * How much of a form is read: its bytes as written, and its fields, each part between two `&` that
 * is not empty. Each is checked before the work it bounds: the bytes before anything is decoded,
 * and the fields before any is, so a form of many empty fields costs no more than its bound.
 *
 * `new FormLimits()` gives a mebibyte and a thousand fields, and each method that sets a bound
 * answers new limits.
 */
export declare class FormLimits {
    #private;
    /**
     * At most `bytes` bytes of a form as it is written, and at most `fields` fields.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(bytes?: number, fields?: number);
    /**
     * The same limits, reading at most `bytes` bytes of a form as it is written.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): FormLimits;
    /**
     * The same limits, reading at most `fields` fields.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    fields(fields: number): FormLimits;
    /** The most bytes of a form that are read, as it is written. */
    mostBytes(): number;
    /** The most fields of a form that are read. */
    mostFields(): number;
}
/** Why a form, or one of its values, is not read, by its name in every language. */
export type FormKind = 'too_long' | 'too_many' | 'repeated';
/** Why a form, or one of its values, is not read. It names no field and no value. */
export declare class FormError extends Error {
    readonly name = "FormError";
    /** The kind's name, the same in every language. */
    readonly kind: FormKind;
    /** @internal */
    constructor(kind: FormKind);
}
/**
 * The fields of a form, each a name and a value held as a {@link Secret}, in the order they were
 * written. What it holds is in a field of its own, which no inspection and no JSON reaches.
 */
export declare class Form {
    #private;
    /** @internal */
    constructor(held?: readonly (readonly [string, Secret])[]);
    /**
     * The fields `written` holds, a form's body or a query, read as the WHATWG URL standard reads
     * `application/x-www-form-urlencoded` within `limits`.
     *
     * @throws {FormError} `too_long` where it is longer than {@link FormLimits.mostBytes}, before
     *   anything is read, and `too_many` where it holds more fields than
     *   {@link FormLimits.mostFields}, before any is decoded
     */
    static read(written: string | Uint8Array, limits?: FormLimits): Form;
    /** Each field, its name and its value, in the order they were written. */
    fields(): (readonly [string, Secret])[];
    /** The value of each field named `name`, as it is written, in the order they were written. */
    all(name: string): Secret[];
    /**
     * The value of the field named `name`, or nothing where no field is.
     *
     * @throws {FormError} `repeated` where more than one field is named `name`: which is meant
     *   cannot be told
     */
    get(name: string): Secret | undefined;
    /**
     * The first name, in the order written, that more than one field is named, or nothing where
     * each is named once: for a caller that refuses a form any field of which is given twice.
     */
    repeated(): string | undefined;
}
