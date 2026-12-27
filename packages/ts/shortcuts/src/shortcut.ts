// One shortcut, and the scope it holds in.

import type { Keys } from './stroke.ts';

/**
 * Where shortcuts hold: a page, a panel, an open dialog. While a scope is open it covers those
 * opened before it: the same keys are its own, and where it stands `alone`, as a modal dialog does,
 * nothing below it holds.
 */
export interface Scope<S> {
    readonly name: S;
    readonly alone: boolean;
}

/**
 * Whether a shortcut holds while a text is typed: where its first stroke carries a modifier that
 * keeps it from writing a character, whatever its keys are, or never. On an Apple keyboard Option
 * keeps an arrow from it, and writes one with a letter. A `modified` one with an arrow, Home, End or
 * a page's key does not hold in a `<select>`, whose own those are.
 */
export type Typing = 'modified' | 'always' | 'never';

/** Every way, the one a shortcut has where it says none first. */
export const TYPINGS: readonly Typing[] = ['modified', 'always', 'never'];

/**
 * How a person is spared a shortcut made of characters alone, which WCAG 2.2 asks of each in 2.1.4,
 * Character Key Shortcuts.
 *
 * - `setting`: the application has a setting that turns it off or gives it other keys, by
 *   `Shortcuts.turn` and `Shortcuts.remap`.
 * - `focus`: its scope is open only while the part of the page it is for has the focus. The lowest
 *   scope is always open, so none in it is.
 */
export type Way = 'setting' | 'focus';

/** Both ways. */
export const WAYS: readonly Way[] = ['setting', 'focus'];

/** A shortcut: its keys, what it does and where it holds. */
export interface Shortcut<A, S> {
    /** What it does, in the application's own type. No two do the same. */
    readonly does: A;
    /** What it does, said to a person in the language of the page, for the help. */
    readonly label: string;
    /** The scope it holds in. */
    readonly scope: S;
    /** Its keys, each way there is to press it. */
    readonly keys: readonly Keys[];
    /** Whether it holds while a text is typed: `modified` where it is left out. */
    readonly typing?: Typing;
    /** Whether it is done again and again while its last key is held down. */
    readonly repeats?: boolean;
    /** Whether it takes its keys over from the browser that uses them, on purpose. */
    readonly takesOver?: boolean;
    /** How a person is spared it, where it is made of characters alone. */
    readonly character?: Way;
}
