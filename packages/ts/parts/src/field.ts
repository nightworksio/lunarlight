// A field with its label, its help and its error.

import { type Attributes, id } from './attribute.ts';

/** A field a person fills in, and the texts that belong to it. */
export interface Field {
    /** The id of its element. */
    readonly id: string;
    /** Whether a text helps to fill it in. */
    readonly helped?: boolean;
    /**
     * Whether what is wrong with it is said. Only once a person has left the field or sent it: before
     * that it is not wrong but not done.
     */
    readonly wrong?: boolean;
    /** Whether it is not to be left empty. */
    readonly required?: boolean;
}

/** The attributes of each element of a field. */
export interface FieldAttributes {
    /** Of the `<input>`, `<textarea>` or `<select>` itself. */
    readonly control: Attributes;
    /** Of its `<label>`. */
    readonly label: Attributes;
    /** Of the element that holds its help. */
    readonly help: Attributes;
    /** Of the element that holds what is wrong. */
    readonly error: Attributes;
}

/**
 * The attributes that tie the elements of `field` together, so that its help and its error are read
 * with it and not only seen beside it (WCAG 2.2, 1.3.1, 3.3.1 and 3.3.2). The error is read before
 * the help, since it is what is new.
 */
export function fieldAttributes(field: Field): FieldAttributes {
    const [help, error] = [id(field.id, 'help'), id(field.id, 'error')];
    const wrong = field.wrong === true;
    const texts = [...(wrong ? [error] : []), ...(field.helped === true ? [help] : [])];
    return {
        control: {
            id: field.id,
            'aria-describedby': texts.length === 0 ? undefined : texts.join(' '),
            'aria-invalid': String(wrong),
            required: field.required === true ? '' : undefined,
        },
        label: { for: field.id },
        help: { id: help },
        error: { id: error },
    };
}
