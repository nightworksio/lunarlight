// Whether an element takes what is typed.

import { lower } from '@nightworksio/lunarlight-bytes';

/** The types of an `<input>` that take no text: each is pressed, picked from or slid. @internal */
export const NO_TEXT: readonly string[] = [
    'button',
    'checkbox',
    'color',
    'file',
    'hidden',
    'image',
    'radio',
    'range',
    'reset',
    'submit',
];

/**
 * Whether what is typed goes into the element `tag`, an `<input>` of `type`, or one a person may
 * edit, as `editable` says of it. A `<select>` is one too: a letter typed there chooses the option
 * that starts with it. The names are compared without the case of ASCII's letters, as HTML's are.
 */
export function takesText(tag: string, type: string, editable: boolean): boolean {
    const name = lower(tag);
    return (
        editable ||
        name === 'textarea' ||
        name === 'select' ||
        (name === 'input' && !NO_TEXT.includes(lower(type)))
    );
}
