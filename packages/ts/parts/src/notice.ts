// A notice that is read aloud where the focus is not.

import type { Attributes } from './attribute.ts';

/**
 * How soon a notice is read, the value of `aria-live`: once what is being read is done, or at once,
 * for what a person has to know before they go on.
 */
export type Urgency = 'polite' | 'assertive';

/** Both. */
export const URGENCIES: readonly Urgency[] = ['polite', 'assertive'];

/**
 * The attributes of the element notices of `urgency` are written in. It is in the page, and empty,
 * from the start: a screen reader reads what changes in one it knows, and not one that comes with its
 * text.
 */
export function region(urgency: Urgency): Attributes {
    return {
        role: urgency === 'polite' ? 'status' : 'alert',
        'aria-live': urgency,
        'aria-atomic': 'true',
    };
}

/**
 * What tells a notice from the same one before it: a space that is not seen or said, but is a
 * change. @internal
 */
export const AGAIN = '\u00a0';

/** The notices of one region, and the last that was written there. */
export class Notices {
    #written = '';

    /**
     * The text to write in the region for `text` to be read. The same notice twice is written another
     * way the second time, or nothing would change and nothing be read: two rows saved are two
     * notices.
     */
    say(text: string): string {
        this.#written = this.#written === text ? text + AGAIN : text;
        return this.#written;
    }
}
