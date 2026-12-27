// Tabs, of which one shows its panel.

import { type Attributes, id } from './attribute.ts';
import { PartsError, placesOf } from './error.ts';
import { type Axis, type Pressed, held, stepOf } from './step.ts';
import type { Direction } from './writing.ts';

/**
 * When the panel of a tab is shown: as the focus comes to its tab, for panels that are there at once,
 * or as Enter or Space is pressed on it, for a panel that takes time to come.
 */
export type Activation = 'automatic' | 'manual';

/** Both ways. */
export const ACTIVATIONS: readonly Activation[] = ['automatic', 'manual'];

/** What a key, or a press on a tab, came to. */
export interface Turn {
    /** The id of the tab the focus goes to. */
    readonly focus: string;
    /** The key of the tab whose panel shows. */
    readonly shown: string;
}

/**
 * The `id` of the panel of the tab whose own is `tab`. No key makes a `_` that a letter past `f`
 * follows, so it is never that of another tab.
 */
function panelOf(tab: string): string {
    return `${tab}_panel`;
}

/** Tabs in a row or a column, each known by a key, and their panels. */
export class Tabs {
    readonly #id: string;
    readonly #keys: readonly string[];
    readonly #activation: Activation;
    readonly #axis: Axis;
    readonly #direction: Direction;
    #shown: string;
    #active: string;

    /**
     * The tabs `keys`, whose list has the id `id`, along `axis` and shown in `direction`, with the
     * panel of the first shown.
     *
     * @throws {PartsError} `empty` where there are none, and `twice` where two have one key.
     */
    constructor(
        id: string,
        keys: readonly string[],
        activation: Activation,
        axis: Axis,
        direction: Direction,
    ) {
        const [first] = keys;
        if (first === undefined) {
            throw new PartsError('empty');
        }
        placesOf(keys);
        this.#id = id;
        this.#keys = [...keys];
        this.#activation = activation;
        this.#axis = axis;
        this.#direction = direction;
        this.#shown = first;
        this.#active = first;
    }

    /** The key of the tab whose panel shows. */
    get shown(): string {
        return this.#shown;
    }

    #turn(): Turn {
        return { focus: id(this.#id, this.#active), shown: this.#shown };
    }

    /**
     * Goes to the tab `key` and shows its panel, as when a person presses on it. Nothing where there
     * is no such tab.
     */
    go(key: string): Turn | undefined {
        if (!this.#keys.includes(key)) {
            return undefined;
        }
        this.#active = key;
        this.#shown = key;
        return this.#turn();
    }

    /**
     * Answers what was `pressed`, where it is a key tabs know. The arrows go from the last tab to the
     * first and back, Home and End to either end, and Enter and Space show the panel of the tab they
     * are pressed on. None is theirs with Shift.
     */
    press(pressed: Pressed): Turn | undefined {
        const { key, shift } = held(pressed);
        if (shift) {
            return undefined;
        }
        if (key === 'Enter' || key === ' ') {
            return this.go(this.#active);
        }
        const at = this.#keys.indexOf(this.#active);
        const places = { previous: at - 1, next: (at + 1) % this.#keys.length, first: 0, last: -1 };
        const step = stepOf(key, this.#axis, this.#direction);
        if (step === undefined || step === 'page_back' || step === 'page_on') {
            return undefined;
        }
        this.#active = String(this.#keys.at(places[step]));
        return this.#activation === 'automatic' ? this.go(this.#active) : this.#turn();
    }

    /**
     * Tells that the focus left the tabs, so that Tab comes back to the one whose panel shows and not
     * to one that was only passed by.
     */
    left(): void {
        this.#active = this.#shown;
    }

    /** The attributes of the element that holds the tabs. */
    attributes(): Attributes {
        return { id: this.#id, role: 'tablist', 'aria-orientation': this.#axis };
    }

    /** The attributes of the tab `key`, a `<button>`. */
    tab(key: string): Attributes | undefined {
        if (!this.#keys.includes(key)) {
            return undefined;
        }
        const own = id(this.#id, key);
        return {
            id: own,
            role: 'tab',
            'aria-selected': String(key === this.#shown),
            'aria-controls': panelOf(own),
            tabindex: key === this.#active ? '0' : '-1',
        };
    }

    /**
     * The attributes of the panel of the tab `key`. `reached` is whether the first thing in it can
     * have the focus: where it cannot, Tab stops at the panel itself.
     */
    panel(key: string, reached: boolean): Attributes | undefined {
        if (!this.#keys.includes(key)) {
            return undefined;
        }
        const tab = id(this.#id, key);
        return {
            id: panelOf(tab),
            role: 'tabpanel',
            'aria-labelledby': tab,
            tabindex: reached ? undefined : '0',
            hidden: key === this.#shown ? undefined : '',
        };
    }
}
