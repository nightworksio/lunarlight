// The elements open while a page is read, with what the rules ask of them kept as each element
// opens and closes, as the `xml` crate's HTML reader keeps them.
//
// A tag asks which element it ends or sets the rules for: the innermost open element of a name,
// unless an element that bounds the search is open inside it, or the innermost that sets the
// insertion mode. Walked back over the elements open, each answer costs the depth, and a page of a
// few hundred elements left open and millions of tags after them costs billions of steps. So each
// element keeps where the innermost element of each kind that bounds a search is open, it included,
// and the innermost open element of each name is kept in a map: every answer is a lookup. Where no
// element is, it is at -1, below every element.

import { largest, lower } from '@nightworksio/lunarlight-shared';

import { type Space, isBoundary, isSpecial } from './names.ts';

/** The insertion mode the elements open put a browser in. */
export type Mode =
    'body' | 'head' | 'table' | 'section' | 'row' | 'cell' | 'caption' | 'columns' | 'select';

/**
 * The mode each HTML element that sets one puts a browser in, while it is the innermost such. The
 * `html` element, which WHATWG lists with `body`, is open only outermost, where the mode is `body`
 * with or without it.
 */
const MODES: ReadonlyMap<string, Mode> = new Map([
    ['select', 'select'],
    ['td', 'cell'],
    ['th', 'cell'],
    ['tr', 'row'],
    ['tbody', 'section'],
    ['thead', 'section'],
    ['tfoot', 'section'],
    ['caption', 'caption'],
    ['colgroup', 'columns'],
    ['table', 'table'],
    ['head', 'head'],
    ['template', 'body'],
    ['body', 'body'],
]);

/** The mode the HTML element `name`, folded, puts a browser in, or nothing where it sets none. */
export const modeOf = (name: string): Mode | undefined => MODES.get(name);

/** Where the innermost element of each kind a search stops at is open, at and below one. */
interface Innermost {
    /** The HTML element that sets the insertion mode. */
    readonly mode: number;
    /** An HTML element. */
    readonly html: number;
    /** An element past which no scope but a table's looks. */
    readonly boundary: number;
    /** An element WHATWG calls special, past which an end tag with no rule of its own looks not. */
    readonly special: number;
    /**
     * A special element other than an `address`, a `div` or a `p`, past which a list item does not
     * look for the one before it.
     */
    readonly item: number;
}

const NONE: Innermost = { mode: -1, html: -1, boundary: -1, special: -1, item: -1 };

/** An element that is open. */
export interface Open {
    /** Its name as written, which an end tag of a name HTML does not treat apart is matched by. */
    readonly written: string;
    /** Its name folded. */
    readonly name: string;
    readonly space: Space;
    /** Whether it is a `MathML` `annotation-xml` whose encoding is HTML, in which HTML is read. */
    readonly point: boolean;
    /**
     * Where the element of its space and name that was innermost before it opened is open, which
     * is the innermost again once it closes.
     */
    readonly below: number;
    /** What the elements open at and below it make innermost. */
    readonly innermost: Innermost;
}

/** The key the innermost element of `space` named `written`, in any case, is kept under. */
const keyOf = (space: Space, written: string): string => `${space} ${lower(written)}`;

/** The elements open, the innermost last. */
export class Elements {
    readonly #open: Open[] = [];
    /** Where the innermost open element of each space and name is. */
    readonly #named = new Map<string, number>();

    /** How many elements are open. */
    get length(): number {
        return this.#open.length;
    }

    /** Opens an element of `space`, written `written` and folded `name`, inside the innermost. */
    push(written: string, name: string, space: Space, point: boolean): void {
        const here = this.#open.length;
        const html = space === 'html';
        const special = isSpecial(name, space);
        const before = this.#innermost();
        const passed = html && (name === 'address' || name === 'div' || name === 'p');
        const innermost: Innermost = {
            mode: html && modeOf(name) !== undefined ? here : before.mode,
            html: html ? here : before.html,
            boundary: isBoundary(name, space) ? here : before.boundary,
            special: special ? here : before.special,
            item: special && !passed ? here : before.item,
        };
        const key = keyOf(space, written);
        const below = this.#named.get(key) ?? -1;
        this.#named.set(key, here);
        this.#open.push({ written, name, space, point, below, innermost });
    }

    /** Closes the innermost element, where one is open. */
    pop(): Open | undefined {
        const open = this.#open.pop();
        if (open !== undefined) {
            const key = keyOf(open.space, open.written);
            if (open.below < 0) {
                this.#named.delete(key);
            } else {
                this.#named.set(key, open.below);
            }
        }
        return open;
    }

    /** The innermost element. */
    last(): Open | undefined {
        return this.#open.at(-1);
    }

    #innermost(): Innermost {
        return this.last()?.innermost ?? NONE;
    }

    /**
     * The mode the elements open put a browser in, which the innermost HTML element that sets one
     * decides, and where that element is open: nothing where none does, and the rules of the body
     * apply.
     */
    mode(): readonly [Mode, number] | undefined {
        const at = this.#innermost().mode;
        const open = this.#open[at];
        const mode = open === undefined ? undefined : modeOf(open.name);
        return mode === undefined ? undefined : [mode, at];
    }

    /** Where the innermost HTML element is open. */
    html(): number {
        return this.#innermost().html;
    }

    /** Where the innermost element past which no scope but a table's looks is open. */
    boundary(): number {
        return this.#innermost().boundary;
    }

    /** Where the innermost special element is open. */
    special(): number {
        return this.#innermost().special;
    }

    /** Where the innermost special element other than an `address`, a `div` or a `p` is open. */
    item(): number {
        return this.#innermost().item;
    }

    /** Where the innermost element of `space` named `written`, in any case, is open. */
    named(space: Space, written: string): number {
        return this.#named.get(keyOf(space, written)) ?? -1;
    }

    /** Where the innermost of the HTML elements `names` is open. */
    anyNamed(names: readonly string[]): number {
        return largest(
            names.map((name) => this.named('html', name)),
            -1,
        );
    }

    /**
     * Where the innermost element of SVG or `MathML` named `written`, in any case, is open, where
     * no HTML element is open inside it: where the innermost HTML element at or below it is the
     * innermost of all.
     */
    foreign(written: string): number {
        const index = Math.max(this.named('svg', written), this.named('math', written));
        // Where neither is open the index is -1, whatever is compared.
        return this.#open[index]?.innermost.html === this.html() ? index : -1;
    }
}
