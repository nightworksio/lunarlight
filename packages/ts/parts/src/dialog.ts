// A dialog that keeps the focus and gives it back.

import type { Attributes } from './attribute.ts';
import type { Plan } from './plan.ts';

/**
 * A modal dialog, over the browser's own: a `<dialog>` opened with `showModal`. That element makes
 * the rest of the page inert, closes by Escape and gives the focus back. What is left is what the
 * browser cannot know: what the dialog is called, where the focus starts, and where it goes when
 * what opened the dialog is gone.
 */
export interface Dialog {
    /** The id of its element. */
    readonly id: string;
    /** What it is called: by the element with this id, which everybody sees, or by this text. */
    readonly name: { readonly by: string } | { readonly text: string };
    /** The id of the element that explains it, whose text is said as it opens. */
    readonly help?: string;
    /** Whether it asks about something that cannot wait: an `alertdialog`. */
    readonly urgent?: boolean;
    /**
     * The id of the element the focus starts on. Without it the browser takes the first that can have
     * it, which is not what a person wants where that one deletes something.
     */
    readonly first?: string;
    /** Where the focus goes as it closes, by `settle`: to what opened it first. */
    readonly back: Plan;
}

/**
 * The attributes of the `<dialog>` of `dialog`. Whether it is modal is not among them: `showModal`
 * says that itself.
 */
export function dialogAttributes(dialog: Dialog): Attributes {
    const { id, name, help, urgent } = dialog;
    return {
        id,
        role: urgent === true ? 'alertdialog' : undefined,
        'aria-labelledby': 'by' in name ? name.by : undefined,
        'aria-label': 'text' in name ? name.text : undefined,
        'aria-describedby': help,
    };
}
