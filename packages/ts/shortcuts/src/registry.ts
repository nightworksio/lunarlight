// The list of an application's shortcuts, and what a press does by it.

import { type Kind, ShortcutError } from './error.ts';
import { type Keeper, keeper } from './kept.ts';
import { PLATFORMS, type Platform } from './platform.ts';
import { HELD, type Press, isChoosing, isComposing, isPress } from './press.ts';
import type { Scope, Shortcut } from './shortcut.ts';
import type { Keys } from './stroke.ts';
import { type Written, written } from './written.ts';

/** The most shortcuts of a list: each is held against every other as it is listed. */
export const MOST_SHORTCUTS = 1_000;

/**
 * What a press comes to. The browser is kept from acting on any but one that is `passed`.
 *
 * - `passed`: it is nobody's here.
 * - `kept`: it is a shortcut's, and the key is only still down, so there is nothing to do.
 * - `begun`: it begins a sequence, or goes on with one.
 * - `act`: this is to be done.
 */
export type Answer<A> =
    | { readonly name: 'passed' }
    | { readonly name: 'kept' }
    | { readonly name: 'begun' }
    | { readonly name: 'act'; readonly does: A };

/** One shortcut of the list, for a page that shows them. */
export interface Help<A, S> {
    readonly does: A;
    readonly label: string;
    readonly scope: S;
    readonly on: boolean;
    readonly keys: readonly Written[];
}

/** A shortcut with the keys it has at this moment. */
interface Listed<A, S> {
    readonly shortcut: Shortcut<A, S>;
    readonly keys: readonly Keys[];
    readonly on: boolean;
}

/** What presses are to a scope: all the keys of a shortcut, the start of some, or nothing. */
type Found<A, S> = Listed<A, S> | 'start' | undefined;

/**
 * An application's shortcuts: the whole list, the scopes that are open, and the sequence a person is
 * in the middle of.
 */
export class Shortcuts<A, S> {
    readonly #platform: Platform;
    readonly #pauseMs: number;
    readonly #scopes: readonly Scope<S>[];
    #listed: readonly Listed<A, S>[] = [];
    /** The open scopes, the lowest first. The first of the list is always there. */
    #open: readonly Scope<S>[];
    #begun: readonly Press[] = [];
    #lastMs = 0;
    /** Whether what the last press was to do was declined, for as long as its key is down. */
    #declined = false;

    /**
     * The list of `shortcuts`, each in one of `scopes`, for a person on `platform`. The first scope
     * is the lowest and is always open. The next stroke of a sequence is waited for `pauseMs`
     * milliseconds. The list is held to its rules on every platform.
     *
     * @throws {ShortcutError} where a shortcut may not be as it is, by the first such in the list:
     * `empty`, `scope`, `twice`, `system`, `assistive`, `browser`, `character` or `clash`; `scope`
     * where a scope is listed twice; and `many` where there are more than {@link MOST_SHORTCUTS}.
     */
    constructor(
        platform: Platform,
        pauseMs: number,
        scopes: readonly Scope<S>[],
        shortcuts: readonly Shortcut<A, S>[],
    ) {
        if (shortcuts.length > MOST_SHORTCUTS) {
            throw new ShortcutError('many');
        }
        if (new Set(scopes.map((scope) => scope.name)).size !== scopes.length) {
            throw new ShortcutError('scope');
        }
        this.#platform = platform;
        this.#pauseMs = pauseMs;
        this.#scopes = scopes;
        this.#open = scopes.slice(0, 1);
        shortcuts.forEach((shortcut, at) => {
            if (!scopes.some((scope) => scope.name === shortcut.scope)) {
                throw new ShortcutError('scope', at);
            }
            const same = this.#place(shortcut.does);
            if (same !== -1) {
                throw new ShortcutError('twice', at, same);
            }
            const listed = { shortcut, keys: shortcut.keys, on: true };
            this.#check(at, listed, shortcut.takesOver === true);
            this.#listed = [...this.#listed, listed];
        });
    }

    /** The place of the shortcut that does `does`, or -1. */
    #place(does: A): number {
        return this.#listed.findIndex((listed) => listed.shortcut.does === does);
    }

    /**
     * Refuses `one`, listed at `at`, where it may not have its keys beside the others that are
     * listed. `said` is whether taking a browser's keys was said to be meant.
     */
    #check(at: number, one: Listed<A, S>, said: boolean): void {
        if (one.keys.length === 0) {
            throw new ShortcutError('empty', at);
        }
        const refused = one.keys
            .flatMap((keys) => keys.strokes)
            .flatMap((stroke) => PLATFORMS.map((platform) => keeper(stroke, platform)))
            .find((kept): kept is Keeper & Kind =>
                kept === 'browser' ? !said : kept !== undefined,
            );
        if (refused !== undefined) {
            throw new ShortcutError(refused, at);
        }
        const { character, scope } = one.shortcut;
        const spared =
            character === 'setting' || (character === 'focus' && scope !== this.#scopes[0]?.name);
        if (!spared && one.keys.some((keys) => keys.isCharacter())) {
            throw new ShortcutError('character', at);
        }
        const clash = this.#listed.findIndex(
            (other, place) =>
                place !== at &&
                other.shortcut.scope === scope &&
                other.keys.some((theirs) => one.keys.some((ours) => ours.clashes(theirs))),
        );
        if (clash !== -1) {
            throw new ShortcutError('clash', at, clash);
        }
    }

    /** Puts `changed` in the place of what is listed at `at`, and forgets a sequence begun. */
    #put(at: number, changed: Listed<A, S>): void {
        this.#listed = this.#listed.with(at, changed);
        this.#begun = [];
    }

    /** Has `open` be the scopes that are open, and forgets a sequence begun where one `moved`. */
    #cover(open: readonly Scope<S>[], moved: boolean): boolean {
        this.#open = open;
        this.#begun = moved ? [] : this.#begun;
        return moved;
    }

    /**
     * Opens the scope `name` over those that are open, for one part of the page. Each part that
     * holds it calls this once and {@link close} once, and it is open until the last of them lets
     * go. Two parts need not know of each other so. The lowest scope is open whatever is done.
     *
     * Answers whether the scope came to cover another, which forgets a sequence that was begun below
     * it. It does not where it was the last opened already, and it does where a dialog was opened
     * over it since.
     */
    open(name: S): boolean {
        const scope = this.#scopes.slice(1).find((one) => one.name === name);
        return (
            scope !== undefined && this.#cover([...this.#open, scope], this.#open.at(-1) !== scope)
        );
    }

    /**
     * Lets go of the scope `name` for one part that opened it. What was opened last is let go of
     * first, so a part of a dialog that held a scope of the page behind it leaves that scope where
     * the page had it.
     *
     * Answers whether the scope closed, there or altogether, which forgets a sequence that was
     * begun. It does not where another part holds it there still, or where nobody had opened it.
     */
    close(name: S): boolean {
        const at = this.#open.findLastIndex((scope) => scope.name === name);
        return (
            at > 0 &&
            this.#cover(this.#open.toSpliced(at, 1), this.#open[at - 1] !== this.#open[at])
        );
    }

    /** Turns the shortcut that does `does` on or off. Answers whether it is listed. */
    turn(does: A, on: boolean): boolean {
        const at = this.#place(does);
        const listed = this.#listed[at];
        if (listed === undefined) {
            return false;
        }
        this.#put(at, { ...listed, on });
        return true;
    }

    /**
     * Gives the shortcut that does `does` the keys a person chose, which may be a browser's: it is
     * theirs to say. Answers whether it is listed.
     *
     * @throws {ShortcutError} as the constructor refuses them, and the shortcut keeps the keys it
     * had: `empty` where there are none, since a shortcut is turned off by {@link turn}.
     */
    remap(does: A, keys: readonly Keys[]): boolean {
        const at = this.#place(does);
        const listed = this.#listed[at];
        if (listed === undefined) {
            return false;
        }
        const changed = { ...listed, keys };
        this.#check(at, changed, true);
        this.#put(at, changed);
        return true;
    }

    /**
     * Gives the shortcut that does `does` the keys it was listed with. Answers whether it is listed.
     *
     * @throws {ShortcutError} as {@link remap}: another may have been given those keys.
     */
    restore(does: A): boolean {
        const listed = this.#listed[this.#place(does)];
        return listed !== undefined && this.remap(does, listed.shortcut.keys);
    }

    /**
     * The keys the shortcut that does `does` has, for an application that keeps what a person chose,
     * each by its text.
     */
    keys(does: A): readonly Keys[] | undefined {
        return this.#listed[this.#place(does)]?.keys;
    }

    /** The whole list as `platform` writes it, in its order, each word by `words`. */
    help(platform: Platform, words: (name: string) => string): readonly Help<A, S>[] {
        return this.#listed.map(({ shortcut, keys, on }) => ({
            does: shortcut.does,
            label: shortcut.label,
            scope: shortcut.scope,
            on,
            keys: keys.map((one) => written(one, platform, words)),
        }));
    }

    /**
     * What `press`, at `nowMs` milliseconds by any clock that does not turn back, comes to.
     *
     * A press an input method has is passed on, and ends a sequence. One that does not go on with the
     * sequence begun ends it, and is then a press of its own. A key that is still down never begins
     * a sequence or goes on with one.
     */
    press(press: Press, nowMs: number): Answer<A> {
        if (isComposing(press)) {
            this.#begun = [];
            return { name: 'passed' };
        }
        if (HELD.includes(press.key)) {
            return { name: 'passed' };
        }
        const repeated = press.repeated === true;
        this.#declined &&= repeated;
        if (repeated && this.#begun.length > 0) {
            return { name: 'kept' };
        }
        const before = nowMs - this.#lastMs > this.#pauseMs ? [] : this.#begun;
        this.#lastMs = nowMs;
        let presses = [...before, press];
        let found = this.#find(presses);
        if (found === undefined) {
            presses = [press];
            found = this.#find(presses);
        }
        this.#begun = found === 'start' && !repeated ? presses : [];
        return this.#answer(found, repeated);
    }

    /** What a press that is `found` comes to, where its key was down already or was not. */
    #answer(found: Found<A, S>, repeated: boolean): Answer<A> {
        if (found === undefined) {
            return { name: 'passed' };
        }
        if (found === 'start') {
            return { name: repeated ? 'kept' : 'begun' };
        }
        const { does, repeats } = found.shortcut;
        if (!repeated || repeats === true) {
            return { name: 'act', does };
        }
        return { name: this.#declined ? 'passed' : 'kept' };
    }

    /**
     * Says that what the last press was to do is not done at this moment, where {@link press} answered
     * `act` and the application left the key to the browser. The browser has it for as long as it is
     * held down, and not the first press alone.
     */
    decline(): void {
        this.#declined = true;
    }

    /**
     * What `presses` are, by the open scopes from the highest down: the first in which they are
     * anything decides, and one that stands alone lets nothing below it.
     */
    #find(presses: readonly Press[]): Found<A, S> {
        for (const scope of this.#open.toReversed()) {
            const found = this.#findIn(scope, presses);
            if (found !== undefined || scope.alone) {
                return found;
            }
        }
        return undefined;
    }

    /** What `presses` are to the shortcuts of `scope` that are on. */
    #findIn(scope: Scope<S>, presses: readonly Press[]): Found<A, S> {
        const fitting = this.#listed
            .filter(({ shortcut, on }) => on && shortcut.scope === scope.name)
            .flatMap((listed) =>
                listed.keys
                    .filter((keys) => this.#fits(keys, listed.shortcut, presses))
                    .map((keys) => ({ listed, whole: keys.strokes.length === presses.length })),
            );
        const whole = fitting.find((one) => one.whole);
        return whole?.listed ?? (fitting.length > 0 ? 'start' : undefined);
    }

    /**
     * Whether `presses` are `keys` or their start, and `shortcut` holds where the first was pressed.
     * What a `<select>` has a use for is its own, but for a shortcut that always holds. A sequence that was begun in a field is gone on with there, whatever its later strokes write.
     */
    #fits(keys: Keys, shortcut: Shortcut<A, S>, presses: readonly Press[]): boolean {
        const typing = shortcut.typing ?? 'modified';
        const [first] = presses;
        const holds =
            first?.typing === undefined ||
            typing === 'always' ||
            (typing === 'modified' &&
                !isChoosing(first) &&
                keys.strokes[0]?.isModified(this.#platform) === true);
        return (
            holds &&
            presses.every((press, at) => {
                const stroke = keys.strokes[at];
                return stroke !== undefined && isPress(press, stroke, this.#platform);
            })
        );
    }
}
