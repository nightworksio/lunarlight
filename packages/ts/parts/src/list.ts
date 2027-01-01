// A list walked by keys, of a few rows or of many thousands.

import { type Attributes, id } from './attribute.ts';
import { PartsError, placesOf } from './error.ts';
import { Heights, LEVELS } from './heights.ts';
import { type Edge, type Pressed, type Step, held as pressedOf, stepOf, towards } from './step.ts';
import { type Walk, joined, within } from './walks.ts';
import type { Direction } from './writing.ts';

/** The most rows of a list: 1,048,576. */
export const MOST_ROWS: number = 2 ** LEVELS;

/** The most rows that are drawn at once, however low each is said to be. */
export const MOST_DRAWN = 500;

/**
 * The greatest height of a row, in the caller's unit: a greater one is taken as this, so that no sum
 * of heights passes what a number holds exactly.
 */
export const MOST_HEIGHT: number = 2 ** 24;

/**
 * What a list is to a person who does not see it: chosen from, acted by, or read.
 *
 * In a list of `links` each row holds a link or a button, which is what is walked. The row has the
 * role and what is in it keeps its own, so that a screen reader says that it is a link. `List.link`
 * answers the attributes of that element.
 */
export type Role = 'listbox' | 'menu' | 'list' | 'links';

/** What ARIA names a list and each of its rows. */
export interface RoleNames {
    readonly list: string;
    readonly row: string;
}

/** Each role of a list, with what ARIA names it and its rows. */
export const ROLES: ReadonlyMap<Role, RoleNames> = new Map<Role, RoleNames>([
    ['listbox', { list: 'listbox', row: 'option' }],
    ['menu', { list: 'menu', row: 'menuitem' }],
    ['list', { list: 'list', row: 'listitem' }],
    ['links', { list: 'list', row: 'listitem' }],
]);

/**
 * Where the browser's focus is while a list is walked.
 *
 * - `roving`: on the row itself, which alone can be reached by Tab. It is the way for a list of its
 *   own, since the browser scrolls to the row and every screen reader follows the focus.
 * - `pointed`: on another element, which names the row by `aria-activedescendant`: for a list beside
 *   a text field that is typed in all the while, as one that filters it.
 */
export type Focus = 'roving' | 'pointed';

/** Both ways. */
export const FOCUSES: readonly Focus[] = ['roving', 'pointed'];

/** What is seen of a list, along its own line and in the unit of its heights. */
export interface View {
    /** How far the list is scrolled. */
    readonly top: number;
    /** How much of it is seen. */
    readonly height: number;
    /** How far past each end of that rows are drawn. */
    readonly beyond?: number;
}

/** The rows to draw, and the room to leave for the rest. */
export interface Drawn {
    /** The first row to draw, by its place. */
    readonly first: number;
    /** The place just past the last. */
    readonly end: number;
    /** The height of the rows before the first. */
    readonly before: number;
    /** The height of the rows from `end` on. */
    readonly after: number;
    /**
     * The row that Tab reaches, or that is pointed at, where it is not among them. It is drawn all
     * the same, at its own `top`: a row that has the focus and is taken out of the page drops the
     * focus to the top of it, and `aria-activedescendant` that names no element says nothing.
     */
    readonly kept: number | undefined;
}

/** The row that is gone to. */
export interface Move {
    readonly key: string;
    /** The `id` of its element. */
    readonly id: string;
    /** Whether the browser's focus goes to that element. */
    readonly focus: boolean;
}

/**
 * What a step through a list came to: the row it goes `to`, or the end it leads `past`, where nothing
 * is active that was not. A page may move the focus on from there, as from the first row to the field
 * above it. A list with no rows is past its end at once.
 */
export type Walked =
    | { readonly to: Move; readonly past?: undefined }
    | { readonly to?: undefined; readonly past: Edge };

/** What came of rows that changed. */
export interface Changed {
    /** How far the list is to be scrolled for what was seen to stay where it was. */
    readonly top: number;
    /** The row that is active in the place of one that is gone. */
    readonly moved: Move | undefined;
    /**
     * Whether the active row is gone and none is left to take its place, so that the focus goes where
     * the caller's plan says.
     */
    readonly emptied: boolean;
}

/**
 * Where a person was in a list, to come back to in one that is made anew, as after the page was left
 * and returned to. It is a plain value that JSON writes and reads, and small enough to keep beside an
 * entry of a browser's history: it names the rows that were in view and no other but the active one.
 */
export interface Mark {
    /** The key of the active row, where one was. It need not have been in view. */
    readonly active?: string | undefined;
    /** The place that row had, and nought where none was active. */
    readonly at: number;
    /** The place of the first row that was in view. */
    readonly first: number;
    /** How far that row was scrolled past the top of the view. */
    readonly into: number;
    /**
     * Each row that was in view, in their order. By their heights they stand as they stood before
     * any is measured again, and near the end of a list there is room below them for that.
     */
    readonly rows: readonly { readonly key: string; readonly height: number }[];
}

/** How a list is, beside its rows. */
export interface ListOptions {
    /** How high a row is taken to be until it is measured. */
    readonly guess: number;
    /** Where the browser's focus is: `roving` where it is left out. */
    readonly focus?: Focus;
    /** The direction the rows are side by side in; one below the other where it is left out. */
    readonly across?: Direction;
    /** Whether several rows may be chosen at a time: one where it is left out. */
    readonly several?: boolean;
}

/**
 * The height `height` as it is held: one at least, so that a row that is not laid out yet does not
 * bring every row after it into view.
 */
function held(height: number): number {
    return Math.min(Math.max(Math.round(height), 1), MOST_HEIGHT);
}

/** The place of each of `keys`, refused where they are no list. */
function rowsOf(keys: readonly string[]): ReadonlyMap<string, number> {
    if (keys.length > MOST_ROWS) {
        throw new PartsError('many');
    }
    return placesOf(keys);
}

/** A row by its place, and whether it is the one that was looked for. */
interface Heir {
    readonly at: number;
    readonly itself: boolean;
}

/**
 * Who takes the place of the row at `at` of `keys` among the rows `places`, and whether it is that
 * row itself: it, or the next after it that is there, or else the nearest before it.
 */
function heirOf(
    keys: readonly string[],
    at: number,
    places: ReadonlyMap<string, number>,
): Heir | undefined {
    const after = keys.findIndex((key, from) => from >= at && places.has(key));
    // With none from `at` on, the last there is is the nearest before it.
    const from = after < 0 ? keys.findLastIndex((key) => places.has(key)) : after;
    const key = keys[from];
    const to = key === undefined ? undefined : places.get(key);
    return to === undefined ? undefined : { at: to, itself: from === at };
}

/**
 * A list of rows, each known by a key of its own.
 *
 * It holds which row is active, which is chosen, and how high each is, all by the row's key: rows may
 * be filtered, put in another order, added and taken away, and what was active stays so.
 *
 * Asking which rows to draw, taking a step and measuring a row cost the same in a list of a hundred
 * thousand as in one of ten, a walk with Shift over all of them too. Only the constructor,
 * {@link change} and {@link chosen} pass over all the rows, and {@link toggle} over those that were
 * walked with Shift since it last did.
 *
 * A key that is chosen is held until it is let go of, whether its row is in the list or not, and
 * {@link choose} lets go of every other.
 */
export class List {
    readonly #id: string;
    readonly #role: Role;
    readonly #guess: number;
    readonly #focus: Focus;
    readonly #across: Direction | undefined;
    readonly #several: boolean;
    #keys: readonly string[];
    #places: ReadonlyMap<string, number>;
    #heights: Heights;
    #active: number | undefined;
    /** The rows that are chosen, beside those that were walked over. */
    readonly #chosen = new Set<string>();
    /**
     * The rows that were walked over with Shift and stay chosen, beside those the person is walking
     * over, by their places, which hold until the rows change.
     */
    #walks: readonly Walk[] = [];
    /**
     * The place of the row that choosing began at and of the one come to, while Shift walks on: the
     * rows from the one to the other are chosen too.
     */
    #walk: { readonly began: number; readonly to: number } | undefined;

    /**
     * The list whose element has the id `id`, of the rows `keys`.
     *
     * @throws {PartsError} `twice` where two rows have one key, and `many` where there are more than
     * {@link MOST_ROWS}.
     */
    constructor(id: string, role: Role, keys: readonly string[], options: ListOptions) {
        this.#places = rowsOf(keys);
        this.#id = id;
        this.#role = role;
        this.#keys = [...keys];
        this.#guess = held(options.guess);
        this.#focus = options.focus ?? 'roving';
        this.#across = options.across;
        this.#several = options.several === true;
        this.#heights = new Heights(keys.map(() => this.#guess));
    }

    /** Its rows' keys, in their order. */
    get keys(): readonly string[] {
        return this.#keys;
    }

    /** The key of the active row, where one is. */
    get active(): string | undefined {
        return this.#active === undefined ? undefined : this.#keys[this.#active];
    }

    /** The height of all the rows. */
    get height(): number {
        return this.#heights.total();
    }

    /** The place of the row `key`, from nought. */
    place(key: string): number | undefined {
        return this.#places.get(key);
    }

    /** How far down the list the row `key` starts. */
    top(key: string): number | undefined {
        const at = this.place(key);
        return at === undefined ? undefined : this.#heights.before(at);
    }

    /**
     * The row Tab reaches: the active one, and else the first, so that a list that has rows can
     * always be gone into. A list that is pointed into has none.
     */
    #stop(): number | undefined {
        return this.#focus === 'pointed' || this.#keys.length === 0
            ? undefined
            : (this.#active ?? 0);
    }

    /** Chooses the row `key` and no other, or none. A filter may have taken it out for now. */
    choose(key: string | undefined): void {
        this.#walk = undefined;
        this.#walks = [];
        this.#chosen.clear();
        if (key !== undefined) {
            this.#chosen.add(key);
        }
    }

    /**
     * Chooses the row `key`, or lets go of it where it is chosen, as the space bar does on it. The
     * others stay as they are where several may be chosen, and are let go of where one may.
     */
    toggle(key: string): void {
        const chosen = this.isChosen(key);
        this.#keep();
        if (!this.#several) {
            this.#chosen.clear();
        }
        if (chosen) {
            this.#chosen.delete(key);
        } else {
            this.#chosen.add(key);
        }
    }

    /** Whether the row `key` is chosen, be it in the list or filtered out. */
    isChosen(key: string): boolean {
        return this.#among(this.#walked(), key);
    }

    /** Whether the row `key` is chosen, where `walks` is what was walked over. */
    #among(walks: readonly Walk[], key: string): boolean {
        const at = this.place(key) ?? -1;
        return this.#chosen.has(key) || walks.some((walk) => within(walk, at));
    }

    /**
     * The rows that are chosen, in the order of the list. One that a filter took out is not among
     * them, so that what is done with all of them is done with none that a person does not find
     * there.
     */
    chosen(): readonly string[] {
        const walks = this.#walked();
        return this.#keys.filter((key) => this.#among(walks, key));
    }

    /** The rows that were walked over with Shift, those the person is walking over among them. */
    #walked(): readonly Walk[] {
        if (this.#walk === undefined) {
            return this.#walks;
        }
        const { began, to } = this.#walk;
        const walk = { from: Math.min(began, to), end: Math.max(began, to) + 1 };
        return joined(this.#walks, walk);
    }

    /**
     * Keeps the rows that Shift walked over chosen, whatever is active from here on. They are held
     * by their places, so that it takes as long whatever was walked over.
     */
    #settle(): void {
        this.#walks = this.#walked();
        this.#walk = undefined;
    }

    /**
     * Keeps the rows that Shift walked over chosen by their keys, which hold where the places do
     * not: as the rows change, and as one of them is let go of.
     */
    #keep(): void {
        for (const { from, end } of this.#walked()) {
            for (const key of this.#keys.slice(from, end)) {
                this.#chosen.add(key);
            }
        }
        this.#walks = [];
        this.#walk = undefined;
    }

    /**
     * Says how high the row `key` is, as it was measured. Answers whether that changed anything, so
     * that the rows are drawn again.
     */
    measure(key: string, height: number): boolean {
        const at = this.place(key);
        if (at === undefined || this.#heights.of(at) === held(height)) {
            return false;
        }
        this.#heights.set(at, held(height));
        return true;
    }

    /**
     * The rows to draw for `view`: those in it and `beyond` it, and the one Tab reaches or that is
     * pointed at. There are at most {@link MOST_DRAWN}, and that one: those in the view come before
     * those beyond it, and where there are more in it, those at its top.
     */
    draw(view: View): Drawn {
        const beyond = view.beyond ?? 0;
        const bottom = view.top + view.height;
        const seen = this.#heights.at(view.top);
        const until = this.#heights.at(bottom + beyond) + 1;
        // What the view leaves of the most is shared by its two sides, and one that needs less than
        // half leaves the rest to the other.
        const left = Math.max(MOST_DRAWN - (this.#heights.at(bottom) + 1 - seen), 0);
        const least = Math.min(until - MOST_DRAWN, seen - Math.floor(left / 2));
        const first = Math.max(this.#heights.at(view.top - beyond), least);
        const end = Math.min(until, first + MOST_DRAWN, this.#keys.length);
        const stop = this.#stop() ?? this.#active;
        const within = stop !== undefined && stop >= first && stop < end;
        return {
            first,
            end,
            before: this.#heights.before(first),
            after: this.height - this.#heights.before(end),
            kept: within ? undefined : stop,
        };
    }

    /**
     * Makes the row at `at` the active one. The rows that were chosen on the way to another stay so,
     * and choosing begins anew.
     */
    #activate(at: number): Move | undefined {
        if (this.#keys[at] !== undefined && this.#active !== at) {
            this.#settle();
        }
        return this.#arrive(at);
    }

    /** Makes the row at `at` the active one, whatever is being chosen. */
    #arrive(at: number): Move | undefined {
        const key = this.#keys[at];
        if (key === undefined) {
            return undefined;
        }
        this.#active = at;
        return { key, id: id(this.#id, key), focus: this.#focus === 'roving' };
    }

    /**
     * Makes the row `key` the active one, as when a person presses on it or the focus came to it.
     * Nothing where there is no such row.
     */
    go(key: string): Move | undefined {
        const at = this.place(key);
        return at === undefined ? undefined : this.#activate(at);
    }

    /** What `step` came to, where it went to `to` or nowhere. */
    #came(step: Step, to: Move | undefined): Walked {
        return to === undefined ? { past: towards(step) } : { to };
    }

    /**
     * Takes `step` from the active row, where `page` is how much of the list is seen. It goes at least
     * one row by a page, and says so where it leads past an end. From a list in which none is active
     * it goes to the last row by `last`, and to the first by any other.
     *
     * It is what a key does, and what an application asks for after an action: one that saves a row
     * and goes on takes `next`.
     */
    step(step: Step, page: number): Walked {
        return this.#came(step, this.#activate(this.#leads(step, page)));
    }

    /**
     * Takes `step` as {@link step} does and chooses the rows it walks over, as Shift with an arrow
     * does: those from the row that was active as Shift was first held to the one come to. A step back
     * lets go of what the last one chose, and what was chosen before stays.
     *
     * Choosing begins anew once the list is walked without it. Where one row may be chosen, it is the
     * one come to.
     */
    stepChoosing(step: Step, page: number): Walked {
        const at = this.#leads(step, page);
        const began = this.#walk?.began ?? this.#active ?? at;
        const to = this.#arrive(at);
        if (to !== undefined && this.#several) {
            this.#walk = { began, to: at };
        } else if (to !== undefined) {
            this.choose(to.key);
        }
        return this.#came(step, to);
    }

    /**
     * Takes `step` from the row `key`, which need not be in the list: one that was open, and that a
     * filter took out as it was changed. `order` is the keys of all the rows in their order, those a
     * filter took out among them.
     *
     * From one that is not in the list the step goes to the nearest row on its way that is, by a page
     * too, and passes none over. Only then is `order` gone through. From one that `order` has not
     * either it is taken from the active row.
     */
    stepFrom(key: string, order: readonly string[], step: Step, page: number): Walked {
        const toAnEnd = step === 'first' || step === 'last';
        const from = this.go(key) === undefined && !toAnEnd ? order.indexOf(key) : -1;
        if (from < 0) {
            return this.step(step, page);
        }
        const there = (one: string): boolean => this.#places.has(one);
        const nearest =
            towards(step) === 'start'
                ? order.slice(0, from).findLast(there)
                : order.slice(from).find(there);
        return this.#came(step, nearest === undefined ? undefined : this.go(nearest));
    }

    /** The place `step` leads to, which is none of the list's where it leads past an end. */
    #leads(step: Step, page: number): number {
        const last = this.#keys.length - 1;
        if (step === 'last') {
            return last;
        }
        const at = this.#active;
        if (step === 'first' || at === undefined) {
            return 0;
        }
        const top = this.#heights.before(at);
        switch (step) {
            case 'previous':
                return at - 1;
            case 'next':
                return at + 1;
            case 'page_back':
                return Math.min(this.#heights.at(top - page), at - 1);
            case 'page_on':
                return Math.max(this.#heights.at(top + page), at + 1);
        }
    }

    /**
     * Answers what was `pressed`, where it is a key that walks this list. With Shift it chooses the
     * rows it walks over, as {@link stepChoosing} does, and is none of the list's where several may
     * not be chosen.
     */
    press(pressed: Pressed, page: number): Walked | undefined {
        const { key, shift } = pressedOf(pressed);
        const across = this.#across;
        const step =
            across === undefined
                ? stepOf(key, 'vertical', 'ltr')
                : stepOf(key, 'horizontal', across);
        if (step === undefined || (shift && !this.#several)) {
            return undefined;
        }
        return shift ? this.stepChoosing(step, page) : this.step(step, page);
    }

    /**
     * How far the list is to be scrolled for the active row to be seen whole, where it is not. One
     * higher than the view is seen from its top.
     */
    reveal(view: View): number | undefined {
        const at = this.#active;
        if (at === undefined) {
            return undefined;
        }
        const top = this.#heights.before(at);
        const least = top + this.#heights.of(at) - view.height;
        const to = Math.min(Math.max(view.top, least), top);
        return to === view.top ? undefined : to;
    }

    /**
     * Gives the list the rows `keys`, while it is scrolled to `top`.
     *
     * Each row that stays keeps its height, and the active one stays so. One that is gone hands it to
     * its neighbour: the next row after it that stays, or else the nearest before it, or else the
     * first row there is. What was at the top of the view stays there by the same rule.
     *
     * @throws {PartsError} as the constructor, and the list stays as it was.
     */
    change(keys: readonly string[], top: number): Changed {
        const places = rowsOf(keys);
        const heights = new Heights(
            keys.map((key) => {
                const at = this.place(key);
                return at === undefined ? this.#guess : this.#heights.of(at);
            }),
        );
        this.#keep();
        const seen = this.#heights.at(top);
        const stays = heirOf(this.#keys, seen, places);
        const into = stays?.itself === true ? top - this.#heights.before(seen) : 0;
        const active = this.#active;
        const heir = active === undefined ? undefined : heirOf(this.#keys, active, places);

        this.#keys = [...keys];
        this.#places = places;
        this.#heights = heights;
        this.#active = undefined;
        const moved = active === undefined ? undefined : this.#activate(heir?.at ?? 0);
        return {
            top: stays === undefined ? 0 : heights.before(stays.at) + into,
            moved: heir?.itself === true ? undefined : moved,
            emptied: active !== undefined && moved === undefined,
        };
    }

    /** Where the person is, while `view` is what is seen of the list. */
    mark(view: View): Mark {
        const first = this.#heights.at(view.top);
        const last = this.#heights.at(view.top + Math.max(view.height - 1, 0));
        return {
            active: this.active,
            at: this.#active ?? 0,
            first,
            into: Math.max(view.top - this.#heights.before(first), 0),
            rows: this.#keys
                .slice(first, Math.min(last + 1, first + MOST_DRAWN))
                .map((key, row) => ({ key, height: this.#heights.of(first + row) })),
        };
    }

    /**
     * Comes back to `mark` in this list, of which `height` is seen: the row that was active is so
     * again, and where it was in view it stands where it stood in it. Where it was not, the first row
     * that was in view does. The answer's `top` is where the list is to be scrolled to before it is
     * drawn, and no row needs to be measured first.
     *
     * Where the row is gone, or filtered out, the next after it that was in view takes its place, or
     * else the nearest before it, as in {@link change}; and where none of those is there, the row
     * that is now where it was in the list, or the last. In a view too low for the place it stood at,
     * the row is at the end of it.
     *
     * The rows are to be in the list by then: one that has none yet answers that it is `emptied`, and
     * the mark is to be given again once it has.
     */
    resume(mark: Mark, height: number): Changed {
        for (const row of mark.rows) {
            this.measure(row.key, row.height);
        }
        this.#settle();
        this.#active = undefined;
        const active = mark.active;
        const last = this.#keys.length - 1;
        if (last < 0) {
            return { top: 0, moved: undefined, emptied: active !== undefined };
        }
        const keys = mark.rows.map((row) => row.key);
        const within = active === undefined ? -1 : keys.indexOf(active);
        const held = Math.max(within, 0);
        const heir = heirOf(keys, held, this.#places) ?? {
            at: Math.min(mark.first + held, last),
            itself: false,
        };
        const top = this.#stands(mark, held, heir, height);
        if (active === undefined) {
            return { top, moved: undefined, emptied: false };
        }
        const own = this.place(active);
        const elsewhere = { at: own ?? Math.min(mark.at, last), itself: own !== undefined };
        const to = within < 0 ? elsewhere : heir;
        const moved = this.#activate(to.at);
        return { top, moved: to.itself ? undefined : moved, emptied: false };
    }

    /**
     * How far the list is scrolled for `heir` to stand where the row `held` of `mark` stood, in a
     * view that is `height` high. Another row in its place is seen from its own top.
     */
    #stands(mark: Mark, held: number, heir: Heir, height: number): number {
        const above = mark.rows.slice(0, held).reduce((sum, row) => sum + row.height, 0);
        // How far down the view the row stood; below nought, how far past its top.
        const stood = above - mark.into;
        const down = heir.itself ? stood : Math.max(stood, 0);
        const end = Math.max(height - this.#heights.of(heir.at), 0);
        const top = this.#heights.before(heir.at) - (stood >= height ? end : down);
        return Math.max(Math.min(top, this.height - height), 0);
    }

    /** The attributes of the list's own element. A plain list has no line in ARIA. */
    attributes(): Attributes {
        const axis = this.#across === undefined ? 'vertical' : 'horizontal';
        const plain = this.#role === 'list' || this.#role === 'links';
        const list = {
            id: this.#id,
            role: ROLES.get(this.#role)?.list,
            'aria-orientation': plain ? undefined : axis,
        };
        return this.#role === 'listbox'
            ? { ...list, 'aria-multiselectable': this.#several ? 'true' : undefined }
            : list;
    }

    /**
     * The attributes of the element that keeps the browser's focus while the list is `pointed` into,
     * a text field beside it or the list's own.
     */
    holder(): Attributes {
        const active = this.active;
        return {
            'aria-controls': this.#id,
            'aria-activedescendant': active === undefined ? undefined : id(this.#id, active),
        };
    }

    /**
     * The attributes of the element of the row `key`. Its place and how many there are are among
     * them, since a screen reader counts the rows that are drawn and no others. In a list of `links`
     * what is gone to is the link within, and has its attributes from {@link link}.
     */
    row(key: string): Attributes | undefined {
        const at = this.place(key);
        if (at === undefined) {
            return undefined;
        }
        const row = {
            role: ROLES.get(this.#role)?.row,
            'aria-posinset': String(at + 1),
            'aria-setsize': String(this.#keys.length),
        };
        if (this.#role === 'links') {
            return row;
        }
        const reached = { ...row, ...this.#reached(at, key) };
        return this.#role === 'listbox'
            ? { ...reached, 'aria-selected': String(this.isChosen(key)) }
            : reached;
    }

    /**
     * The attributes of the link or the button within the row `key`, in a list of `links`. It has no
     * role among them, so that it stays what it is.
     */
    link(key: string): Attributes | undefined {
        const at = this.place(key);
        return at === undefined || this.#role !== 'links' ? undefined : this.#reached(at, key);
    }

    /** The attributes by which the element of the row `key`, at `at`, is gone to. */
    #reached(at: number, key: string): Attributes {
        const stop = this.#stop() === at ? '0' : '-1';
        return {
            id: id(this.#id, key),
            tabindex: this.#focus === 'roving' ? stop : undefined,
        };
    }
}
