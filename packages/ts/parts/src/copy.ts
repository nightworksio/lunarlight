// A text put on the clipboard of a page that is handed in, or selected for the person to copy.

import { type Copying, type Uncopied, byHand, uncopied } from './copying.ts';

/** What is asked of a page to copy a text, which a browser's `window` has. */
export interface CopyPage {
    readonly navigator: {
        /** Not there on a page that came by plain `http` from another machine. */
        readonly clipboard?: { writeText(text: string): Promise<void> } | undefined;
        readonly userActivation?: { readonly isActive: boolean } | undefined;
    };
    readonly document: { hasFocus(): boolean };
    getSelection(): { readonly isCollapsed: boolean; selectAllChildren(node: never): void } | null;
}

/** An element whose text is selected, which any `HTMLElement` is. */
export interface CopyField {
    readonly tagName: string;
    readonly type?: string;
    readonly value?: unknown;
    focus(): void;
    select?(): void;
    getRootNode(): unknown;
}

/**
 * What became of a text: it is on the clipboard, or it is not, with why, and whether the text of the
 * field is selected so that the platform's own keys copy it. It holds nothing of the text.
 */
export type Copied =
    | { readonly copied: true }
    | { readonly copied: false; readonly why: Uncopied; readonly selected: boolean };

/** What an error `thrown` by a browser is named, where it has a name. */
export function nameOf(thrown: unknown): string | undefined {
    const name = (thrown as { readonly name?: unknown } | null | undefined)?.name;
    return typeof name === 'string' ? name : undefined;
}

/**
 * Copies `text` to the clipboard of `page`, its `window`, and where that fails selects the text of
 * `field` for the person to copy by hand, as `select` does. It never throws.
 *
 * It asks the browser as it is called, so that it counts as done by the press it is called in: call
 * it in the listener itself. A secret is handed over by its `expose`, as anything that reads it is,
 * and once it is copied every program of the person's machine can read it.
 */
export async function copy(page: CopyPage, text: string, field?: CopyField): Promise<Copied> {
    const { clipboard, userActivation } = page.navigator;
    const copying: Copying = {
        there: typeof clipboard?.writeText === 'function',
        focused: page.document.hasFocus(),
        gesture: userActivation?.isActive,
    };
    let thrown: unknown;
    if (clipboard !== undefined && copying.there) {
        try {
            await clipboard.writeText(text);
            return { copied: true };
        } catch (error) {
            thrown = error;
        }
    }
    return {
        copied: false,
        why: uncopied(copying, nameOf(thrown)),
        selected: field !== undefined && select(page, field),
    };
}

/** Whether `field` has the focus, in the shadow root it is in where it is in one. */
function isActive(field: CopyField): boolean {
    const root = field.getRootNode() as { readonly activeElement?: unknown };
    return root.activeElement === field;
}

/**
 * Selects the text of `field` for the person to copy by hand, and answers whether it is: a field is
 * given the focus and selected whole, and the text of any other element is selected as the page's
 * is.
 *
 * It is not where the element is empty, disabled or hidden, nor in a password's field, which a
 * browser copies nothing out of.
 */
export function select(page: CopyPage, field: CopyField): boolean {
    switch (byHand(field.tagName, field.type)) {
        case 'field':
            field.focus();
            field.select?.();
            return isActive(field) && typeof field.value === 'string' && field.value !== '';
        case 'contents': {
            const selection = page.getSelection();
            selection?.selectAllChildren(field as never);
            return selection?.isCollapsed === false;
        }
        case 'nothing':
            return false;
    }
}
