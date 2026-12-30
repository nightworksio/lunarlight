// What an element takes of what is typed.

import { lower } from '@nightworksio/lunarlight-shared';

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
 * The keys a `<select>` is opened and gone through by. A browser gives them a use with a modifier too:
 * Alt with the arrow down opens it. @internal
 */
export const CHOOSING: readonly string[] = [
    'ArrowDown',
    'ArrowLeft',
    'ArrowRight',
    'ArrowUp',
    'End',
    'Home',
    'PageDown',
    'PageUp',
];

/**
 * An element that takes what is typed: one a text is written in, or a `<select>`, where a letter
 * chooses the option that starts with it and the arrows go through them, with a modifier too.
 */
export type Input = 'text' | 'select';

/** Both kinds. */
export const INPUTS: readonly Input[] = ['text', 'select'];

/**
 * What the element `tag` is, an `<input>` of `type`, or one a person may edit, as `editable` says of
 * it. Nothing where nothing is typed in it. The names are compared without the case of ASCII's
 * letters, as HTML's are.
 */
export function inputOf(tag: string, type: string, editable: boolean): Input | undefined {
    const name = lower(tag);
    if (name === 'select') {
        return 'select';
    }
    const text =
        editable || name === 'textarea' || (name === 'input' && !NO_TEXT.includes(lower(type)));
    return text ? 'text' : undefined;
}
