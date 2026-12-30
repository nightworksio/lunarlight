// A text that is copied for the person, and what is left where it is not.

import { lower } from '@nightworksio/lunarlight-shared';

/**
 * Why a text is not on the clipboard.
 *
 * - `missing`: the page has no clipboard. A browser gives one only to a page that came by `https`
 *   or from the person's own machine.
 * - `refused`: the browser refused it, by the person's setting or a permissions policy of the page
 *   or of the one it is framed in.
 * - `gesture`: nobody had just pressed anything, which a browser may ask for. Pressing again helps.
 * - `unfocused`: the page did not have the focus.
 * - `failed`: the browser tried and could not.
 */
export type Uncopied = 'missing' | 'refused' | 'gesture' | 'unfocused' | 'failed';

/** Every reason. */
export const UNCOPIED: readonly Uncopied[] = [
    'missing',
    'refused',
    'gesture',
    'unfocused',
    'failed',
];

/**
 * What a page was as it asked for a text to be copied: whether it has a clipboard that is written
 * to, whether it had the focus, and whether the person had just pressed something, `undefined` where
 * the browser does not say. It holds nothing of the text.
 */
export interface Copying {
    readonly there: boolean;
    readonly focused: boolean;
    readonly gesture?: boolean | undefined;
}

/**
 * Why the text was not copied, where the browser threw an error named `thrown`, or something with
 * no name.
 *
 * A browser refuses by one name whatever the reason, so the reason is told by what the page was. It
 * is the likeliest and not a certain one: a page with neither the focus nor a gesture may be refused
 * by a setting too, which shows once the person presses again.
 */
export function uncopied(copying: Copying, thrown: string | undefined): Uncopied {
    if (!copying.there) {
        return 'missing';
    }
    if (thrown !== 'NotAllowedError') {
        return 'failed';
    }
    if (!copying.focused) {
        return 'unfocused';
    }
    return copying.gesture === false ? 'gesture' : 'refused';
}

/**
 * How an element is selected, for the person to copy its text by hand.
 *
 * - `field`: by its own `select`, once it has the focus.
 * - `contents`: by what is in it, as a text of the page is.
 * - `nothing`: not at all, since nothing would be copied out of it.
 */
export type ByHand = 'field' | 'contents' | 'nothing';

/** Every way. */
export const BY_HAND: readonly ByHand[] = ['field', 'contents', 'nothing'];

/**
 * The types of an `<input>` whose text is selected whole and copied by hand. A browser copies
 * nothing out of a password's field, and selects nothing in one that is picked from.
 */
const TEXTS: ReadonlySet<string> = new Set(['email', 'number', 'search', 'tel', 'text', 'url']);

/**
 * How the element `tag` is selected, an `<input>` of `type`. The names are compared without the case
 * of ASCII's letters, as HTML's are.
 */
export function byHand(tag: string, type?: string): ByHand {
    switch (lower(tag)) {
        case 'textarea':
            return 'field';
        case 'input':
            return type !== undefined && TEXTS.has(lower(type)) ? 'field' : 'nothing';
        case 'select':
        case 'button':
            return 'nothing';
        default:
            return 'contents';
    }
}
